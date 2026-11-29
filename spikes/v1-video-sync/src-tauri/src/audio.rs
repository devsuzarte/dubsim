//! Motor de áudio mínimo do protótipo: toca o me.wav pelo cpal e é o relógio mestre.
//! Opcionalmente abre a entrada padrão e grava em WAV (simula a gravação, RNF-WIN-13).

use crate::relogio::{self, Ancora};
use anyhow::{anyhow, bail, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::path::Path;
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Estado compartilhado entre a interface e o callback de áudio.
pub struct Estado {
    /// Áudio da cena intercalado (estéreo) na taxa da fonte.
    pub fonte: Vec<f32>,
    pub canais_fonte: usize,
    pub taxa_fonte: u32,
    /// Posição atual (amostras da fonte, fracionária).
    pub cursor: f64,
    pub tocando: bool,
    pub ancora: Option<Ancora>,
    pub latencia_saida_ms: f64,
    pub falhas_buffer: u64,
    pub erros_fluxo: Vec<String>,
    pub ultimo_callback_ns: u64,
    pub buffer_quadros: usize,
}

impl Estado {
    pub fn posicao_ms(&self, agora_ns: u64) -> f64 {
        relogio::posicao_ms(
            self.ancora,
            relogio::amostras_para_ms(self.cursor, self.taxa_fonte),
            self.tocando,
            agora_ns,
        )
    }
    pub fn duracao_ms(&self) -> f64 {
        relogio::amostras_para_ms(
            (self.fonte.len() / self.canais_fonte) as f64,
            self.taxa_fonte,
        )
    }
}

pub type Compartilhado = Arc<Mutex<Estado>>;

/// Instante de referência do processo para converter `Instant` em ns.
pub fn ns_desde(inicio: Instant, t: Instant) -> u64 {
    t.saturating_duration_since(inicio).as_nanos() as u64
}

pub fn ler_me(p: &Path) -> Result<(Vec<f32>, usize, u32)> {
    let mut r = hound::WavReader::open(p).map_err(|e| anyhow!("abrir {}: {e}", p.display()))?;
    let s = r.spec();
    let v: Vec<f32> = match s.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let esc = (1i64 << (s.bits_per_sample - 1)) as f32;
            r.samples::<i32>()
                .map(|x| x.map(|v| v as f32 / esc))
                .collect::<Result<_, _>>()?
        }
    };
    Ok((v, s.channels as usize, s.sample_rate))
}

pub struct InfoSaida {
    pub nome: String,
    pub taxa: u32,
    pub canais: u16,
    pub formato: String,
}

pub fn abrir_saida(estado: Compartilhado, inicio: Instant) -> Result<(cpal::Stream, InfoSaida)> {
    let host = cpal::default_host();
    let d = host
        .default_output_device()
        .ok_or_else(|| anyhow!("sem dispositivo de saída"))?;
    let sup = d.default_output_config()?;
    let cfg = sup.config();
    let info = InfoSaida {
        nome: d
            .description()
            .map(|x| x.name().to_string())
            .unwrap_or_else(|_| d.to_string()),
        taxa: cfg.sample_rate,
        canais: cfg.channels,
        formato: format!("{:?}", sup.sample_format()),
    };
    macro_rules! abrir {
        ($t:ty) => {
            saida::<$t>(&d, cfg, estado, inicio)?
        };
    }
    let s = match sup.sample_format() {
        SampleFormat::F32 => abrir!(f32),
        SampleFormat::F64 => abrir!(f64),
        SampleFormat::I16 => abrir!(i16),
        SampleFormat::I32 => abrir!(i32),
        SampleFormat::U16 => abrir!(u16),
        f => bail!("formato de saída não suportado no protótipo: {f:?}"),
    };
    s.play()?;
    Ok((s, info))
}

fn saida<T: SizedSample + FromSample<f32>>(
    d: &cpal::Device,
    cfg: cpal::StreamConfig,
    estado: Compartilhado,
    inicio: Instant,
) -> Result<cpal::Stream> {
    let canais = cfg.channels as usize;
    let taxa_disp = cfg.sample_rate;
    let estado_erro = estado.clone();
    let s = d.build_output_stream::<T, _, _>(
        cfg,
        move |dados: &mut [T], info| {
            let agora = Instant::now();
            let agora_ns = ns_desde(inicio, agora);
            let ts = info.timestamp();
            let atraso = ts
                .playback
                .checked_duration_since(ts.callback)
                .unwrap_or_default();
            let mut e = estado.lock().unwrap();
            let quadros = dados.len() / canais;
            if e.ultimo_callback_ns > 0
                && e.tocando
                && relogio::falha_de_buffer(
                    agora_ns - e.ultimo_callback_ns,
                    e.buffer_quadros.max(quadros),
                    taxa_disp,
                )
            {
                e.falhas_buffer += 1;
            }
            e.ultimo_callback_ns = agora_ns;
            e.buffer_quadros = quadros;
            e.latencia_saida_ms = atraso.as_secs_f64() * 1000.0;
            if !e.tocando {
                for x in dados.iter_mut() {
                    *x = T::from_sample(0.0f32);
                }
                e.ancora = None;
                return;
            }
            // A primeira amostra deste buffer soa em agora + atraso.
            e.ancora = Some(Ancora {
                pos_ms: relogio::amostras_para_ms(e.cursor, e.taxa_fonte),
                instante_ns: agora_ns + atraso.as_nanos() as u64,
            });
            let passo = e.taxa_fonte as f64 / taxa_disp as f64;
            let cf = e.canais_fonte;
            let total = e.fonte.len() / cf;
            for quadro in dados.chunks_mut(canais) {
                let i = e.cursor.floor() as usize;
                let fr = (e.cursor - i as f64) as f32;
                for (c, x) in quadro.iter_mut().enumerate() {
                    let cc = c.min(cf - 1);
                    let v = if i + 1 < total {
                        let a = e.fonte[i * cf + cc];
                        let b = e.fonte[(i + 1) * cf + cc];
                        a + (b - a) * fr
                    } else {
                        0.0
                    };
                    *x = T::from_sample(v);
                }
                if i < total {
                    e.cursor += passo;
                }
            }
            if e.cursor as usize >= total {
                e.tocando = false;
            }
        },
        move |err| {
            estado_erro
                .lock()
                .unwrap()
                .erros_fluxo
                .push(format!("{:?}: {err}", err.kind()));
        },
        None,
    )?;
    Ok(s)
}

/// Gravação de teste (entrada padrão -> WAV), para medir a reprodução com gravação ativa.
pub struct Gravacao {
    _fluxo: cpal::Stream,
    pub perdidos: Arc<Mutex<u64>>,
    pub nome: String,
}

pub fn iniciar_gravacao(arquivo: &Path) -> Result<Gravacao> {
    let host = cpal::default_host();
    let d = host
        .default_input_device()
        .ok_or_else(|| anyhow!("sem dispositivo de entrada"))?;
    let sup = d.default_input_config()?;
    let cfg = sup.config();
    let spec = hound::WavSpec {
        channels: cfg.channels,
        sample_rate: cfg.sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(arquivo, spec)?;
    let (tx, rx) = sync_channel::<Vec<f32>>(256);
    std::thread::spawn(move || {
        for bloco in rx {
            for s in bloco {
                if w.write_sample(s).is_err() {
                    return;
                }
            }
        }
        let _ = w.finalize();
    });
    let perdidos = Arc::new(Mutex::new(0u64));
    macro_rules! abrir {
        ($t:ty) => {
            entrada::<$t>(&d, cfg, tx, perdidos.clone())?
        };
    }
    let s = match sup.sample_format() {
        SampleFormat::F32 => abrir!(f32),
        SampleFormat::F64 => abrir!(f64),
        SampleFormat::I16 => abrir!(i16),
        SampleFormat::I32 => abrir!(i32),
        SampleFormat::U16 => abrir!(u16),
        f => bail!("formato de entrada não suportado no protótipo: {f:?}"),
    };
    s.play()?;
    Ok(Gravacao {
        _fluxo: s,
        perdidos,
        nome: d
            .description()
            .map(|x| x.name().to_string())
            .unwrap_or_else(|_| d.to_string()),
    })
}

fn entrada<T: SizedSample>(
    d: &cpal::Device,
    cfg: cpal::StreamConfig,
    tx: SyncSender<Vec<f32>>,
    perdidos: Arc<Mutex<u64>>,
) -> Result<cpal::Stream>
where
    f32: FromSample<T>,
{
    let s = d.build_input_stream::<T, _, _>(
        cfg,
        move |dados: &[T], _| {
            let bloco: Vec<f32> = dados.iter().map(|x| x.to_sample::<f32>()).collect();
            if let Err(TrySendError::Full(_)) = tx.try_send(bloco) {
                *perdidos.lock().unwrap() += 1;
            }
        },
        |err| eprintln!("[gravação] {:?}: {err}", err.kind()),
        None,
    )?;
    Ok(s)
}
