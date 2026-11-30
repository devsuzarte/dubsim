//! Núcleo da gravação de um participante (RF-DUB-08, RF-AUD-05, RF-LOC-03), sem hardware.
//!
//! O backend `cpal` entrega blocos **mono** (média dos canais do microfone) na taxa do
//! dispositivo, com o instante de captura da primeira amostra. Este núcleo:
//! - mede o nível (RMS e pico em dBFS) em janelas de 1/15 s (~15 eventos por segundo);
//! - quando gravando, descarta as amostras capturadas antes do instante em que a gravação
//!   começou, reamostra para 48 kHz ([`crate::reamostragem::Reamostrador`]) e grava no
//!   [`WavRecorder`] (mono, PCM 24 bits, durável).
//!
//! `timeline_start_ms` = posição do relógio quando a gravação começou − latência configurada
//! (RF-AUD-05). Se der negativo, o começo do arquivo que cairia antes de 0 é descartado e o
//! take começa em 0.

use std::path::{Path, PathBuf};

use dubsim_domain::Ms;

use crate::engine::RecordedTake;
use crate::reamostragem::Reamostrador;
use crate::wav::WavRecorder;
use crate::{AudioError, TAXA_PROJETO};

/// Piso do medidor, em dBFS.
pub const PISO_DB: f32 = -90.0;
/// Medições por segundo.
pub const MEDICOES_POR_SEGUNDO: u32 = 15;

fn para_db(x: f32) -> f32 {
    if x <= 0.0 {
        return PISO_DB;
    }
    (20.0 * x.log10()).clamp(PISO_DB, 0.0)
}

/// Medidor de nível RMS e pico em janelas fixas.
#[derive(Debug, Clone)]
pub struct Medidor {
    janela: usize,
    soma2: f64,
    pico: f32,
    n: usize,
}

impl Medidor {
    pub fn novo(taxa: u32) -> Self {
        Self {
            janela: (taxa / MEDICOES_POR_SEGUNDO).max(1) as usize,
            soma2: 0.0,
            pico: 0.0,
            n: 0,
        }
    }

    /// Mede o bloco; devolve `(rms_db, pico_db)` da última janela completada nele.
    pub fn medir(&mut self, x: &[f32]) -> Option<(f32, f32)> {
        let mut ultimo = None;
        for &v in x {
            self.soma2 += (v as f64) * (v as f64);
            self.pico = self.pico.max(v.abs());
            self.n += 1;
            if self.n >= self.janela {
                let rms = (self.soma2 / self.n as f64).sqrt() as f32;
                ultimo = Some((para_db(rms), para_db(self.pico)));
                self.soma2 = 0.0;
                self.pico = 0.0;
                self.n = 0;
            }
        }
        ultimo
    }
}

struct Ativa {
    rec: WavRecorder,
    path: PathBuf,
    inicio_ns: u64,
    timeline_start_ms: Ms,
    /// Quadros a 48 kHz ainda a descartar (início antes de 0 na timeline).
    descartar: u64,
    reamostrador: Reamostrador,
    tmp: Vec<f32>,
    erro: Option<String>,
    erro_avisado: bool,
}

/// Gravação e medição de um participante.
pub struct NucleoGravacao {
    taxa_entrada: u32,
    medidor: Medidor,
    ativa: Option<Ativa>,
}

impl NucleoGravacao {
    pub fn novo(taxa_entrada: u32) -> Self {
        Self {
            taxa_entrada,
            medidor: Medidor::novo(taxa_entrada),
            ativa: None,
        }
    }

    pub fn taxa_entrada(&self) -> u32 {
        self.taxa_entrada
    }

    /// O dispositivo mudou de taxa (por exemplo, reaberto depois de reconectado).
    pub fn definir_taxa(&mut self, taxa: u32) {
        if taxa == self.taxa_entrada || taxa == 0 {
            return;
        }
        self.taxa_entrada = taxa;
        self.medidor = Medidor::novo(taxa);
        if let Some(a) = self.ativa.as_mut() {
            a.reamostrador = Reamostrador::novo(taxa, TAXA_PROJETO);
        }
    }

    pub fn gravando(&self) -> bool {
        self.ativa.is_some()
    }

    /// Começa a gravar em `path`. `inicio_ns` é o instante (relógio do motor) a partir do
    /// qual as amostras capturadas entram no arquivo; `posicao_ms` é a posição do relógio
    /// mestre nesse instante.
    pub fn iniciar(
        &mut self,
        path: &Path,
        inicio_ns: u64,
        posicao_ms: f64,
        latencia_ms: i64,
    ) -> Result<(), AudioError> {
        if self.ativa.is_some() {
            return Err(AudioError::Dispositivo("gravação já em andamento".into()));
        }
        let rec = WavRecorder::create(path, TAXA_PROJETO, 1)?;
        let inicio = posicao_ms - latencia_ms as f64;
        let (timeline_start_ms, descartar) = if inicio < 0.0 {
            (0, (-inicio * TAXA_PROJETO as f64 / 1000.0).round() as u64)
        } else {
            (inicio.round() as Ms, 0)
        };
        self.ativa = Some(Ativa {
            rec,
            path: path.to_path_buf(),
            inicio_ns,
            timeline_start_ms,
            descartar,
            reamostrador: Reamostrador::novo(self.taxa_entrada, TAXA_PROJETO),
            tmp: Vec::new(),
            erro: None,
            erro_avisado: false,
        });
        Ok(())
    }

    /// Recebe um bloco mono capturado em `captura_ns` (primeira amostra). Devolve o nível
    /// quando uma janela do medidor fecha.
    pub fn bloco(&mut self, mono: &[f32], captura_ns: u64) -> Option<(f32, f32)> {
        let nivel = self.medidor.medir(mono);
        let taxa = self.taxa_entrada;
        if let Some(a) = self.ativa.as_mut() {
            let pular = if captura_ns < a.inicio_ns {
                (((a.inicio_ns - captura_ns) as f64 * taxa as f64 / 1e9).round() as usize)
                    .min(mono.len())
            } else {
                0
            };
            a.tmp.clear();
            a.reamostrador.processar(&mono[pular..], &mut a.tmp);
            let d = (a.descartar as usize).min(a.tmp.len());
            a.descartar -= d as u64;
            if a.erro.is_none() {
                if let Err(e) = a.rec.write(&a.tmp[d..]) {
                    a.erro = Some(format!(
                        "falha ao gravar o take em {}: {e}",
                        a.path.display()
                    ));
                }
            }
        }
        nivel
    }

    /// Erro de escrita ainda não avisado (para virar `EngineEvent::Error` uma vez).
    pub fn tomar_erro(&mut self) -> Option<String> {
        let a = self.ativa.as_mut()?;
        if a.erro_avisado {
            return None;
        }
        let e = a.erro.clone()?;
        a.erro_avisado = true;
        Some(e)
    }

    /// Termina a gravação: cabeçalho final, `sync_all` e dados do take.
    pub fn parar(&mut self) -> Result<RecordedTake, AudioError> {
        let a = self
            .ativa
            .take()
            .ok_or_else(|| AudioError::Dispositivo("não há gravação em andamento".into()))?;
        let duration_ms = a.rec.finish()?;
        if let Some(e) = a.erro {
            return Err(AudioError::Dispositivo(e));
        }
        Ok(RecordedTake {
            path: a.path,
            timeline_start_ms: a.timeline_start_ms,
            duration_ms,
            sample_rate: TAXA_PROJETO,
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::wav::read_wav;

    #[test]
    fn rf_aud_03_medidor_rms_e_pico_15_por_segundo() {
        let mut m = Medidor::novo(48_000);
        let x: Vec<f32> = (0..48_000).map(|i| 0.5 * (i as f32 * 0.05).sin()).collect();
        let mut n = 0;
        let mut ultimo = None;
        for b in x.chunks(480) {
            if let Some(v) = m.medir(b) {
                n += 1;
                ultimo = Some(v);
            }
        }
        assert_eq!(n, 15);
        let (rms, pico) = ultimo.unwrap();
        // senoide de amplitude 0,5: pico −6 dB, RMS −9 dB
        assert!((pico + 6.02).abs() < 0.1, "{pico}");
        assert!((rms + 9.03).abs() < 0.2, "{rms}");
        assert_eq!(m.medir(&[0.0; 3200]), Some((PISO_DB, PISO_DB)));
    }

    #[test]
    fn rf_aud_05_take_desconta_latencia_e_corta_amostras_antes_do_inicio() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.wav");
        let mut g = NucleoGravacao::novo(48_000);
        // gravação começa no instante 1 s, quando o relógio estava em 5000 ms; latência 40 ms
        g.iniciar(&p, 1_000_000_000, 5_000.0, 40).unwrap();
        // bloco capturado 10 ms antes do início: as 480 primeiras amostras ficam fora
        let bloco: Vec<f32> = (0..960).map(|i| if i < 480 { 0.9 } else { 0.1 }).collect();
        g.bloco(&bloco, 990_000_000);
        g.bloco(&[0.1; 48_000], 1_010_000_000);
        let t = g.parar().unwrap();
        assert_eq!(t.timeline_start_ms, 4_960);
        assert_eq!(t.sample_rate, 48_000);
        let a = read_wav(&p).unwrap();
        assert_eq!(a.frames(), 480 + 48_000);
        assert!(a.samples.iter().all(|&x| (x - 0.1).abs() < 1e-6));
        assert_eq!(t.duration_ms, 1_010);
    }

    #[test]
    fn rf_aud_05_inicio_antes_de_zero_descarta_o_comeco() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.wav");
        let mut g = NucleoGravacao::novo(48_000);
        g.iniciar(&p, 0, 10.0, 30).unwrap(); // começaria em −20 ms
        g.bloco(&[0.2; 4_800], 0);
        let t = g.parar().unwrap();
        assert_eq!(t.timeline_start_ms, 0);
        assert_eq!(read_wav(&p).unwrap().frames(), 4_800 - 960);
    }

    #[test]
    fn rf_dub_08_microfone_44k1_vira_take_48k() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.wav");
        let mut g = NucleoGravacao::novo(44_100);
        g.iniciar(&p, 0, 0.0, 0).unwrap();
        for _ in 0..100 {
            g.bloco(&[0.25; 441], 0);
        }
        let t = g.parar().unwrap();
        let a = read_wav(&p).unwrap();
        assert_eq!(a.sample_rate, 48_000);
        // 1 s a 44,1 kHz → ~48 000 quadros (o fluxo não extrapola a última amostra)
        assert!((47_990..=48_000).contains(&a.frames()), "{}", a.frames());
        assert!((990..=1000).contains(&t.duration_ms));
        assert!(g.parar().is_err());
    }
}
