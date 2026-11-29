//! V2 (Fase 0) — latência ida e volta e calibração por par de dispositivos.
//!
//! Toca um chirp curto pela saída escolhida, captura pela entrada escolhida, detecta o
//! início do impulso por correlação e calcula a latência. A calibração de um par é a
//! média de N medições; a validação mede de novo e aprova se todos os resíduos
//! (medição − calibração) ficam em até 20 ms (RNF-AUD-06, critério C3 do ADR-0006).
//!
//! Protótipo descartável: não é código de produto.

mod calibracao;
mod deteccao;

use anyhow::{anyhow, bail, Context, Result};
use calibracao::{Calibracao, Perfil};
use clap::{Parser, Subcommand};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamInstant};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Parser)]
#[command(
    name = "v2-latency",
    about = "V2: teste de impulso e calibração de latência (C3)"
)]
struct Cli {
    /// Pasta dos resultados (CSV, resumo e calibracao.json)
    #[arg(long, global = true, default_value = "out")]
    pasta: PathBuf,
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Lista dispositivos de saída e de entrada com seus índices
    Listar,
    /// Mede N vezes e salva a média como calibração do par (RF-AUD-05)
    Calibrar(Opcoes),
    /// Mede N vezes, aplica a calibração salva e aprova se todos os resíduos ≤ 20 ms
    Medir(Opcoes),
}

#[derive(clap::Args, Clone)]
struct Opcoes {
    /// Índice da saída (veja `listar`); omitido = padrão do sistema
    #[arg(long)]
    saida: Option<usize>,
    /// Índice da entrada (veja `listar`); omitido = padrão do sistema
    #[arg(long)]
    entrada: Option<usize>,
    /// Número de repetições (padrão: 10 para calibrar, 20 para medir)
    #[arg(short = 'n', long)]
    repeticoes: Option<usize>,
    /// Amplitude do chirp (0 a 1)
    #[arg(long, default_value_t = 0.5)]
    volume: f32,
    /// Grava a captura de cada repetição em WAV (diagnóstico)
    #[arg(long)]
    gravar_wav: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    fs::create_dir_all(&cli.pasta)?;
    let host = cpal::default_host();
    println!("Host de áudio: {}", host.id().name());
    match cli.comando {
        Comando::Listar => listar(&host),
        Comando::Calibrar(o) => calibrar(&host, &o, &cli.pasta),
        Comando::Medir(o) => medir(&host, &o, &cli.pasta),
    }
}

fn nome(d: &cpal::Device) -> String {
    d.description()
        .map(|x| x.name().to_string())
        .unwrap_or_else(|_| d.to_string())
}

fn descrever(c: Result<cpal::SupportedStreamConfig, cpal::Error>) -> String {
    c.map(|c| {
        format!(
            "{} Hz, {} canais, {:?}",
            c.sample_rate(),
            c.channels(),
            c.sample_format()
        )
    })
    .unwrap_or_else(|e| format!("sem configuração ({e})"))
}

fn listar(host: &cpal::Host) -> Result<()> {
    let padrao_s = host.default_output_device().map(|d| nome(&d));
    let padrao_e = host.default_input_device().map(|d| nome(&d));
    println!("\nSaídas:");
    for (i, d) in host.output_devices()?.enumerate() {
        let n = nome(&d);
        let marca = if Some(&n) == padrao_s.as_ref() {
            " (padrão)"
        } else {
            ""
        };
        println!(
            "  [{i}] {n}{marca} — {}",
            descrever(d.default_output_config())
        );
    }
    println!("\nEntradas:");
    for (i, d) in host.input_devices()?.enumerate() {
        let n = nome(&d);
        let marca = if Some(&n) == padrao_e.as_ref() {
            " (padrão)"
        } else {
            ""
        };
        println!(
            "  [{i}] {n}{marca} — {}",
            descrever(d.default_input_config())
        );
    }
    Ok(())
}

fn escolher(host: &cpal::Host, o: &Opcoes) -> Result<(cpal::Device, cpal::Device)> {
    let saida = match o.saida {
        Some(i) => host
            .output_devices()?
            .nth(i)
            .ok_or_else(|| anyhow!("saída [{i}] não existe"))?,
        None => host
            .default_output_device()
            .ok_or_else(|| anyhow!("sem saída padrão"))?,
    };
    let entrada = match o.entrada {
        Some(i) => host
            .input_devices()?
            .nth(i)
            .ok_or_else(|| anyhow!("entrada [{i}] não existe"))?,
        None => host
            .default_input_device()
            .ok_or_else(|| anyhow!("sem entrada padrão"))?,
    };
    Ok((saida, entrada))
}

/// Uma medição de ida e volta.
#[derive(Debug, Clone)]
struct Medicao {
    /// Pelos carimbos de tempo do cpal (no WASAPI: QueryPerformanceCounter, com a
    /// latência do pipeline informada pelo driver). Método principal.
    latencia_cpal_ms: f64,
    /// Pelo relógio do sistema no instante de cada callback (comparação).
    latencia_sistema_ms: f64,
    razao: f32,
    taxa_saida: u32,
    taxa_entrada: u32,
    buffer_saida: usize,
    buffer_entrada: usize,
}

#[derive(Clone, Copy)]
struct RegistroCb {
    primeiro: u64,
    quadros: usize,
    carimbo: Duration,
    sistema: Instant,
}

#[derive(Default)]
struct Captura {
    amostras: Vec<f32>,
    registros: Vec<RegistroCb>,
}

struct EstadoSaida {
    chirp: Vec<f32>,
    inicio_impulso: u64,
    quadros: u64,
    registros: Vec<RegistroCb>,
}

fn desde_zero(i: StreamInstant) -> Duration {
    i.saturating_duration_since(StreamInstant::ZERO)
}

fn erro_fluxo(e: cpal::Error) {
    eprintln!("[erro do fluxo] {:?}: {}", e.kind(), e);
}

fn abrir_saida(d: &cpal::Device, estado: Arc<Mutex<EstadoSaida>>) -> Result<cpal::Stream> {
    let sup = d.default_output_config()?;
    let cfg = sup.config();
    macro_rules! abrir {
        ($t:ty) => {
            build_saida::<$t>(d, cfg, estado)?
        };
    }
    Ok(match sup.sample_format() {
        SampleFormat::F32 => abrir!(f32),
        SampleFormat::F64 => abrir!(f64),
        SampleFormat::I16 => abrir!(i16),
        SampleFormat::I32 => abrir!(i32),
        SampleFormat::U16 => abrir!(u16),
        SampleFormat::I8 => abrir!(i8),
        SampleFormat::U8 => abrir!(u8),
        f => bail!("formato de saída não suportado no protótipo: {f:?}"),
    })
}

fn build_saida<T: SizedSample + FromSample<f32>>(
    d: &cpal::Device,
    cfg: cpal::StreamConfig,
    estado: Arc<Mutex<EstadoSaida>>,
) -> Result<cpal::Stream> {
    let canais = cfg.channels as usize;
    let s = d.build_output_stream::<T, _, _>(
        cfg,
        move |dados: &mut [T], info| {
            let agora = Instant::now();
            let mut e = estado.lock().unwrap();
            let primeiro = e.quadros;
            let n = dados.len() / canais;
            let ini = e.inicio_impulso;
            let fim = ini + e.chirp.len() as u64;
            for (i, quadro) in dados.chunks_mut(canais).enumerate() {
                let f = primeiro + i as u64;
                let v = if f >= ini && f < fim {
                    e.chirp[(f - ini) as usize]
                } else {
                    0.0
                };
                for x in quadro.iter_mut() {
                    *x = T::from_sample(v);
                }
            }
            e.quadros += n as u64;
            e.registros.push(RegistroCb {
                primeiro,
                quadros: n,
                carimbo: desde_zero(info.timestamp().playback),
                sistema: agora,
            });
        },
        erro_fluxo,
        None,
    )?;
    Ok(s)
}

fn abrir_entrada(d: &cpal::Device, cap: Arc<Mutex<Captura>>) -> Result<(cpal::Stream, u32)> {
    let sup = d.default_input_config()?;
    let cfg = sup.config();
    let taxa = cfg.sample_rate;
    macro_rules! abrir {
        ($t:ty) => {
            build_entrada::<$t>(d, cfg, cap)?
        };
    }
    let s = match sup.sample_format() {
        SampleFormat::F32 => abrir!(f32),
        SampleFormat::F64 => abrir!(f64),
        SampleFormat::I16 => abrir!(i16),
        SampleFormat::I32 => abrir!(i32),
        SampleFormat::U16 => abrir!(u16),
        SampleFormat::I8 => abrir!(i8),
        SampleFormat::U8 => abrir!(u8),
        f => bail!("formato de entrada não suportado no protótipo: {f:?}"),
    };
    Ok((s, taxa))
}

fn build_entrada<T: SizedSample>(
    d: &cpal::Device,
    cfg: cpal::StreamConfig,
    cap: Arc<Mutex<Captura>>,
) -> Result<cpal::Stream>
where
    f32: FromSample<T>,
{
    let canais = cfg.channels as usize;
    // Limite de 4 s de captura (um dispositivo sem relógio real, como o "null" do ALSA,
    // entrega amostras sem parar).
    let limite = cfg.sample_rate as usize * 4;
    let s = d.build_input_stream::<T, _, _>(
        cfg,
        move |dados: &[T], info| {
            let agora = Instant::now();
            let mut c = cap.lock().unwrap();
            if c.amostras.len() >= limite {
                return;
            }
            let primeiro = c.amostras.len() as u64;
            let n = dados.len() / canais;
            // canal 0 (microfones costumam ser mono ou repetir o sinal nos canais)
            c.amostras
                .extend(dados.chunks(canais).map(|q| q[0].to_sample::<f32>()));
            c.registros.push(RegistroCb {
                primeiro,
                quadros: n,
                carimbo: desde_zero(info.timestamp().capture),
                sistema: agora,
            });
        },
        erro_fluxo,
        None,
    )?;
    Ok(s)
}

/// Registro do callback que contém o quadro `f`.
fn registro_de(regs: &[RegistroCb], f: u64) -> Option<&RegistroCb> {
    regs.iter()
        .find(|r| f >= r.primeiro && f < r.primeiro + r.quadros as u64)
}

fn medir_uma(
    saida: &cpal::Device,
    entrada: &cpal::Device,
    volume: f32,
    wav: Option<&Path>,
) -> Result<Medicao> {
    let cap = Arc::new(Mutex::new(Captura::default()));
    cap.lock().unwrap().amostras.reserve(48_000 * 4);
    let (fluxo_e, taxa_e) = abrir_entrada(entrada, cap.clone()).context("abrir entrada")?;
    fluxo_e.play()?;
    std::thread::sleep(Duration::from_millis(300));

    let taxa_s = saida.default_output_config()?.sample_rate();
    let estado = Arc::new(Mutex::new(EstadoSaida {
        chirp: deteccao::chirp(taxa_s, volume),
        inicio_impulso: (taxa_s as u64 * 6) / 10, // 600 ms após o início da saída
        quadros: 0,
        registros: Vec::new(),
    }));
    let fluxo_s = abrir_saida(saida, estado.clone()).context("abrir saída")?;
    fluxo_s.play()?;
    std::thread::sleep(Duration::from_millis(1_800));
    drop(fluxo_s);
    std::thread::sleep(Duration::from_millis(50));
    drop(fluxo_e);

    let c = cap.lock().unwrap();
    let e = estado.lock().unwrap();
    if let Some(p) = wav {
        salvar_wav(p, &c.amostras, taxa_e)?;
    }
    let modelo = deteccao::chirp(taxa_e, 1.0);
    let d = deteccao::detectar(&c.amostras, &modelo).ok_or_else(|| {
        anyhow!(
            "impulso não detectado (aumente o volume, aproxime o microfone ou use cabo de retorno)"
        )
    })?;

    let imp = e.inicio_impulso;
    let rs = registro_de(&e.registros, imp).ok_or_else(|| anyhow!("impulso não foi tocado"))?;
    let re = registro_de(&c.registros, d.indice as u64)
        .ok_or_else(|| anyhow!("registro de captura ausente"))?;

    let off_s = (imp - rs.primeiro) as f64 / taxa_s as f64;
    let off_e = (d.indice as u64 - re.primeiro) as f64 / taxa_e as f64;

    // Método cpal: instante previsto de reprodução vs instante de captura.
    let t_imp = rs.carimbo.as_secs_f64() + off_s;
    let t_cap = re.carimbo.as_secs_f64() + off_e;
    // Método sistema: callback de saída (escrita) vs callback de entrada (entrega).
    let base = rs.sistema.min(re.sistema);
    let t_imp_sis = rs.sistema.duration_since(base).as_secs_f64() + off_s;
    let fim_buffer = re.quadros as f64 / taxa_e as f64;
    let t_cap_sis = re.sistema.duration_since(base).as_secs_f64() - (fim_buffer - off_e);

    Ok(Medicao {
        latencia_cpal_ms: (t_cap - t_imp) * 1000.0,
        latencia_sistema_ms: (t_cap_sis - t_imp_sis) * 1000.0,
        razao: d.razao,
        taxa_saida: taxa_s,
        taxa_entrada: taxa_e,
        buffer_saida: rs.quadros,
        buffer_entrada: re.quadros,
    })
}

/// WAV float 32 mono mínimo (sem dependências), só para diagnóstico.
fn salvar_wav(p: &Path, amostras: &[f32], taxa: u32) -> Result<()> {
    let dados: Vec<u8> = amostras.iter().flat_map(|x| x.to_le_bytes()).collect();
    let mut b = Vec::with_capacity(44 + dados.len());
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + dados.len() as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&taxa.to_le_bytes());
    b.extend_from_slice(&(taxa * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(dados.len() as u32).to_le_bytes());
    b.extend_from_slice(&dados);
    fs::write(p, b)?;
    Ok(())
}

struct Serie {
    saida: String,
    entrada: String,
    medicoes: Vec<Medicao>,
    falhas: usize,
}

fn medir_varias(
    host: &cpal::Host,
    o: &Opcoes,
    n: usize,
    pasta: &Path,
    rotulo: &str,
) -> Result<Serie> {
    let (saida, entrada) = escolher(host, o)?;
    let (ns, ne) = (nome(&saida), nome(&entrada));
    println!("\nPar: saída \"{ns}\" -> entrada \"{ne}\"");
    println!("Repetições: {n} (cada uma reabre os fluxos, como um take novo)\n");
    let mut ok = Vec::new();
    let mut falhas = 0;
    for i in 1..=n {
        let wav = o
            .gravar_wav
            .then(|| pasta.join(format!("v2-{rotulo}-captura-{i:02}.wav")));
        match medir_uma(&saida, &entrada, o.volume, wav.as_deref()) {
            Ok(m) => {
                println!(
                    "  {i:>2}: {:8.2} ms (cpal)  {:8.2} ms (sistema)  confiança {:5.1}  buffers {}/{}",
                    m.latencia_cpal_ms,
                    m.latencia_sistema_ms,
                    m.razao,
                    m.buffer_saida,
                    m.buffer_entrada
                );
                ok.push(m);
            }
            Err(e) => {
                println!("  {i:>2}: FALHOU — {e:#}");
                falhas += 1;
            }
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Ok(Serie {
        saida: ns,
        entrada: ne,
        medicoes: ok,
        falhas,
    })
}

fn agora() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn carimbo_arquivo() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

fn ler_perfil(pasta: &Path) -> Result<Perfil> {
    let p = pasta.join("calibracao.json");
    if !p.exists() {
        return Ok(Perfil::default());
    }
    Ok(Perfil::de_json(&fs::read_to_string(p)?)?)
}

fn calibrar(host: &cpal::Host, o: &Opcoes, pasta: &Path) -> Result<()> {
    let n = o.repeticoes.unwrap_or(10);
    let s = medir_varias(host, o, n, pasta, "calibracao")?;
    let ms = &s.medicoes;
    let cpal_ms: Vec<f64> = ms.iter().map(|m| m.latencia_cpal_ms).collect();
    let sis_ms: Vec<f64> = ms.iter().map(|m| m.latencia_sistema_ms).collect();
    let r = calibracao::resumir(&cpal_ms).ok_or_else(|| anyhow!("nenhuma medição válida"))?;
    let rs = calibracao::resumir(&sis_ms).expect("mesmo tamanho");
    let mut perfil = ler_perfil(pasta)?;
    perfil.salvar_par(
        &s.saida,
        &s.entrada,
        Calibracao {
            latencia_ms: r.media,
            latencia_relogio_sistema_ms: rs.media,
            desvio_padrao_ms: r.desvio_padrao,
            repeticoes: r.n,
            taxa_saida_hz: ms[0].taxa_saida,
            taxa_entrada_hz: ms[0].taxa_entrada,
            data: agora(),
        },
    );
    fs::write(pasta.join("calibracao.json"), perfil.para_json())?;
    escrever_csv(pasta, "calibracao", ms, None)?;
    let mut t = String::new();
    writeln!(t, "=== V2 — calibração {} ===", agora())?;
    writeln!(t, "Par: \"{}\" -> \"{}\"", s.saida, s.entrada)?;
    writeln!(t, "Válidas: {}/{} (falhas: {})", r.n, n, s.falhas)?;
    writeln!(
        t,
        "Latência (cpal):    média {:.2} ms, desvio {:.2} ms, mín {:.2}, máx {:.2}",
        r.media, r.desvio_padrao, r.minimo, r.maximo
    )?;
    writeln!(
        t,
        "Latência (sistema): média {:.2} ms, desvio {:.2} ms, mín {:.2}, máx {:.2}",
        rs.media, rs.desvio_padrao, rs.minimo, rs.maximo
    )?;
    writeln!(
        t,
        "Calibração salva em {}",
        pasta.join("calibracao.json").display()
    )?;
    concluir(pasta, &t)
}

fn medir(host: &cpal::Host, o: &Opcoes, pasta: &Path) -> Result<()> {
    let n = o.repeticoes.unwrap_or(20);
    let perfil = ler_perfil(pasta)?;
    let (saida, entrada) = escolher(host, o)?;
    let cal = perfil
        .par(&nome(&saida), &nome(&entrada))
        .cloned()
        .ok_or_else(|| {
            anyhow!("par sem calibração: rode `calibrar` com os mesmos --saida e --entrada")
        })?;
    let s = medir_varias(host, o, n, pasta, "medicao")?;
    let ms = &s.medicoes;
    let res = calibracao::residuos(
        &ms.iter().map(|m| m.latencia_cpal_ms).collect::<Vec<_>>(),
        cal.latencia_ms,
    );
    let res_sis = calibracao::residuos(
        &ms.iter().map(|m| m.latencia_sistema_ms).collect::<Vec<_>>(),
        cal.latencia_relogio_sistema_ms,
    );
    escrever_csv(pasta, "medicao", ms, Some((&res, &res_sis)))?;
    let r = calibracao::resumir(&res).ok_or_else(|| anyhow!("nenhuma medição válida"))?;
    let rsis = calibracao::resumir(&res_sis).expect("mesmo tamanho");
    let aprovado = calibracao::aprovado(&res) && s.falhas == 0;
    let mut t = String::new();
    writeln!(t, "=== V2 — medição {} ===", agora())?;
    writeln!(t, "Par: \"{}\" -> \"{}\"", s.saida, s.entrada)?;
    writeln!(
        t,
        "Taxas: saída {} Hz, entrada {} Hz",
        ms[0].taxa_saida, ms[0].taxa_entrada
    )?;
    writeln!(
        t,
        "Calibração usada: {:.2} ms ({})",
        cal.latencia_ms, cal.data
    )?;
    writeln!(
        t,
        "Válidas: {}/{} (falhas de detecção: {})",
        r.n, n, s.falhas
    )?;
    writeln!(
        t,
        "Resíduo (cpal):    média {:+.2} ms, desvio {:.2} ms, máx |r| {:.2} ms",
        r.media, r.desvio_padrao, r.maximo_abs
    )?;
    writeln!(
        t,
        "Resíduo (sistema): média {:+.2} ms, desvio {:.2} ms, máx |r| {:.2} ms  (comparação)",
        rsis.media, rsis.desvio_padrao, rsis.maximo_abs
    )?;
    writeln!(
        t,
        "C3 / RNF-AUD-06 (todo resíduo ≤ {} ms, sem falhas): {}",
        calibracao::LIMITE_MS,
        if aprovado { "APROVADO" } else { "REPROVADO" }
    )?;
    concluir(pasta, &t)
}

fn escrever_csv(
    pasta: &Path,
    rotulo: &str,
    ms: &[Medicao],
    residuos: Option<(&[f64], &[f64])>,
) -> Result<()> {
    let mut s = String::from(
        "repeticao,latencia_cpal_ms,latencia_sistema_ms,confianca,taxa_saida_hz,taxa_entrada_hz,buffer_saida,buffer_entrada,residuo_cpal_ms,residuo_sistema_ms\n",
    );
    for (i, m) in ms.iter().enumerate() {
        let (r1, r2) = residuos
            .map(|(a, b)| (format!("{:.3}", a[i]), format!("{:.3}", b[i])))
            .unwrap_or_default();
        writeln!(
            s,
            "{},{:.3},{:.3},{:.1},{},{},{},{},{},{}",
            i + 1,
            m.latencia_cpal_ms,
            m.latencia_sistema_ms,
            m.razao,
            m.taxa_saida,
            m.taxa_entrada,
            m.buffer_saida,
            m.buffer_entrada,
            r1,
            r2
        )?;
    }
    let p = pasta.join(format!("v2-{rotulo}-{}.csv", carimbo_arquivo()));
    fs::write(&p, s)?;
    println!("\nCSV: {}", p.display());
    Ok(())
}

fn concluir(pasta: &Path, texto: &str) -> Result<()> {
    println!("\n{texto}");
    let p = pasta.join("v2-resumo.txt");
    let anterior = fs::read_to_string(&p).unwrap_or_default();
    fs::write(&p, format!("{anterior}{texto}\n"))?;
    println!("Resumo acrescentado em {}", p.display());
    Ok(())
}
