//! V3 (Fase 0) — dispositivos conectados e removidos a quente.
//!
//! `monitorar`: lista entradas e saídas a cada 500 ms e imprime, com horário, o que foi
//! conectado ou removido; Enter marca o instante em que você conecta ou remove algo e o
//! programa mede quanto tempo o sistema levou para mostrar a mudança (C4: ≤ 5 s).
//!
//! `fluxo`: mantém um fluxo de entrada aberto gravando em WAV; ao remover o dispositivo,
//! mostra o erro recebido, salva o take incompleto e deixa escolher outra entrada sem
//! reiniciar (RF-AUD-04).
//!
//! Protótipo descartável: não é código de produto.

mod lista;
mod wav;

use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use lista::{Direcao, Listagem, Mudanca};
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wav::GravadorWav;

/// Limite do critério C4 (RF-AUD-04).
const LIMITE_C4_S: f64 = 5.0;

#[derive(Parser)]
#[command(
    name = "v3-hotplug",
    about = "V3: dispositivos a quente (C4, RF-AUD-04)"
)]
struct Cli {
    /// Pasta dos resultados
    #[arg(long, global = true, default_value = "out")]
    pasta: PathBuf,
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Lista dispositivos a cada intervalo e mostra o que mudou
    Monitorar {
        /// Intervalo entre listagens, em ms
        #[arg(long, default_value_t = 500)]
        intervalo_ms: u64,
        /// Recria o host do cpal a cada listagem (teste alternativo)
        #[arg(long)]
        novo_host: bool,
    },
    /// Mantém um fluxo de entrada aberto e mostra o que acontece ao remover o dispositivo
    Fluxo {
        /// Índice da entrada (veja a lista impressa); omitido = entrada padrão do sistema
        #[arg(long)]
        entrada: Option<usize>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    fs::create_dir_all(&cli.pasta)?;
    let teclado = ler_teclado();
    match cli.comando {
        Comando::Monitorar {
            intervalo_ms,
            novo_host,
        } => monitorar(&cli.pasta, intervalo_ms, novo_host, teclado),
        Comando::Fluxo { entrada } => fluxo(&cli.pasta, entrada, teclado),
    }
}

fn hora() -> String {
    chrono::Local::now().format("%H:%M:%S%.3f").to_string()
}

fn carimbo_arquivo() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

/// Linhas digitadas, lidas numa thread separada.
fn ler_teclado() -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for linha in stdin.lock().lines() {
            let Ok(l) = linha else { break };
            if tx.send(l.trim().to_string()).is_err() {
                break;
            }
        }
    });
    rx
}

fn nome(d: &cpal::Device) -> String {
    d.description()
        .map(|x| x.name().to_string())
        .unwrap_or_else(|_| d.to_string())
}

fn id(d: &cpal::Device) -> String {
    d.id().map(|i| i.to_string()).unwrap_or_else(|_| nome(d))
}

fn listagem(host: &cpal::Host) -> Result<Listagem> {
    let mut l = Listagem::new();
    for d in host.input_devices()? {
        l.insert((Direcao::Entrada, id(&d)), nome(&d));
    }
    for d in host.output_devices()? {
        l.insert((Direcao::Saida, id(&d)), nome(&d));
    }
    Ok(l)
}

struct Csv(File);

impl Csv {
    fn criar(p: &Path, cabecalho: &str) -> Result<Self> {
        let mut f = File::create(p)?;
        writeln!(f, "{cabecalho}")?;
        Ok(Self(f))
    }
    fn linha(&mut self, l: &str) -> Result<()> {
        writeln!(self.0, "{l}")?;
        self.0.flush()?;
        Ok(())
    }
}

fn csv_campo(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

fn acrescentar_resumo(pasta: &Path, texto: &str) -> Result<()> {
    let p = pasta.join("v3-resumo.txt");
    let mut f = OpenOptions::new().create(true).append(true).open(&p)?;
    writeln!(f, "{texto}")?;
    println!("\n{texto}\nResumo acrescentado em {}", p.display());
    Ok(())
}

// ---------------------------------------------------------------- monitorar

fn monitorar(
    pasta: &Path,
    intervalo_ms: u64,
    novo_host: bool,
    teclado: Receiver<String>,
) -> Result<()> {
    let mut host = cpal::default_host();
    println!("Host de áudio: {}", host.id().name());
    let mut anterior = listagem(&host)?;
    println!("\n[{}] Dispositivos agora:", hora());
    for ((dir, _), n) in &anterior {
        println!("    {:7} {n}", dir.rotulo());
    }
    let p_csv = pasta.join(format!("v3-monitor-{}.csv", carimbo_arquivo()));
    let mut csv = Csv::criar(
        &p_csv,
        "horario,evento,direcao,nome,id,segundos_desde_marca,listagem_ms",
    )?;
    println!(
        "\nListando a cada {intervalo_ms} ms. Pressione Enter NO INSTANTE em que conectar ou remover \
         um dispositivo; digite q e Enter para terminar.\n"
    );

    let mut marca: Option<(Instant, String, u32)> = None;
    let mut n_marca = 0u32;
    let mut medidas: Vec<(String, f64)> = Vec::new();
    let mut max_listagem = Duration::ZERO;
    let intervalo = Duration::from_millis(intervalo_ms);
    let mut proximo = Instant::now() + intervalo;

    loop {
        loop {
            match teclado.try_recv() {
                Ok(l) if l.eq_ignore_ascii_case("q") => {
                    return fim_monitor(pasta, &p_csv, &medidas, max_listagem, intervalo_ms);
                }
                Ok(_) => {
                    n_marca += 1;
                    let h = hora();
                    println!("[{h}] MARCA {n_marca}: aguardando a mudança aparecer...");
                    csv.linha(&format!("{h},marca,,,,{n_marca},"))?;
                    marca = Some((Instant::now(), h, n_marca));
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }

        let agora = Instant::now();
        if agora < proximo {
            std::thread::sleep(proximo - agora);
        }
        proximo += intervalo;

        if novo_host {
            host = cpal::default_host();
        }
        let t0 = Instant::now();
        let atual = match listagem(&host) {
            Ok(l) => l,
            Err(e) => {
                println!("[{}] erro ao listar: {e}", hora());
                continue;
            }
        };
        let dur = t0.elapsed();
        max_listagem = max_listagem.max(dur);
        if dur > Duration::from_millis(200) {
            println!("[{}] (a listagem demorou {} ms)", hora(), dur.as_millis());
        }

        for m in lista::diferenca(&anterior, &atual) {
            let h = hora();
            let desde = marca.as_ref().map(|(t, _, _)| t.elapsed().as_secs_f64());
            let (evento, dir, n, i) = match &m {
                Mudanca::Conectado { direcao, id, nome } => ("conectado", *direcao, nome, id),
                Mudanca::Removido { direcao, id, nome } => ("removido", *direcao, nome, id),
            };
            let extra = match desde {
                Some(s) => {
                    let ok = if s <= LIMITE_C4_S {
                        "OK"
                    } else {
                        "ACIMA DO LIMITE"
                    };
                    format!("  ({s:.2} s depois da marca; C4 ≤ {LIMITE_C4_S} s: {ok})")
                }
                None => String::new(),
            };
            println!(
                "[{h}] {} {}: {n}{extra}",
                evento.to_uppercase(),
                dir.rotulo()
            );
            csv.linha(&format!(
                "{h},{evento},{},{},{},{},{}",
                dir.rotulo(),
                csv_campo(n),
                csv_campo(i),
                desde.map(|s| format!("{s:.3}")).unwrap_or_default(),
                dur.as_millis()
            ))?;
            if let Some(s) = desde {
                medidas.push((format!("{evento} {} \"{n}\"", dir.rotulo()), s));
            }
        }
        if anterior != atual {
            marca = None; // a marca vale para a primeira listagem que mudou
        }
        anterior = atual;
    }
}

fn fim_monitor(
    pasta: &Path,
    p_csv: &Path,
    medidas: &[(String, f64)],
    max_listagem: Duration,
    intervalo_ms: u64,
) -> Result<()> {
    let mut t = String::new();
    writeln!(
        t,
        "=== V3 — monitorar {} ===",
        chrono::Local::now().format("%Y-%m-%dT%H:%M:%S")
    )?;
    writeln!(
        t,
        "Intervalo de listagem: {intervalo_ms} ms; listagem mais lenta: {} ms",
        max_listagem.as_millis()
    )?;
    for (desc, s) in medidas {
        writeln!(t, "  {desc}: {s:.2} s após a marca")?;
    }
    let conectados: Vec<f64> = medidas
        .iter()
        .filter(|(d, _)| d.starts_with("conectado"))
        .map(|(_, s)| *s)
        .collect();
    if conectados.is_empty() {
        writeln!(t, "C4: sem conexões medidas (use Enter ao conectar)")?;
    } else {
        let max = conectados.iter().cloned().fold(0.0, f64::max);
        writeln!(
            t,
            "C4 (dispositivo novo listado em ≤ {LIMITE_C4_S} s): pior caso {max:.2} s → {}",
            if max <= LIMITE_C4_S {
                "APROVADO"
            } else {
                "REPROVADO"
            }
        )?;
    }
    writeln!(t, "CSV: {}", p_csv.display())?;
    acrescentar_resumo(pasta, &t)
}

// ---------------------------------------------------------------- fluxo

struct Compartilhado {
    amostras: Vec<f32>,
    ultimo_callback: Option<Instant>,
    callbacks: u64,
    pico: f32,
}

struct Aberto {
    _fluxo: cpal::Stream,
    nome: String,
    estado: Arc<Mutex<Compartilhado>>,
    erros: Receiver<(Instant, String, cpal::Error)>,
    gravador: GravadorWav,
    arquivo: PathBuf,
}

fn abrir(dispositivo: &cpal::Device, pasta: &Path, n_take: u32) -> Result<Aberto> {
    let sup = dispositivo.default_input_config()?;
    let cfg = sup.config();
    let estado = Arc::new(Mutex::new(Compartilhado {
        amostras: Vec::new(),
        ultimo_callback: None,
        callbacks: 0,
        pico: 0.0,
    }));
    let (tx, rx) = mpsc::channel();
    macro_rules! abrir {
        ($t:ty) => {
            construir::<$t>(dispositivo, cfg, estado.clone(), tx)?
        };
    }
    let fluxo = match sup.sample_format() {
        SampleFormat::F32 => abrir!(f32),
        SampleFormat::F64 => abrir!(f64),
        SampleFormat::I16 => abrir!(i16),
        SampleFormat::I32 => abrir!(i32),
        SampleFormat::U16 => abrir!(u16),
        SampleFormat::I8 => abrir!(i8),
        SampleFormat::U8 => abrir!(u8),
        f => return Err(anyhow!("formato não suportado no protótipo: {f:?}")),
    };
    fluxo.play()?;
    let arquivo = pasta.join(format!("v3-take-{}-{n_take:02}.wav", carimbo_arquivo()));
    let gravador = GravadorWav::criar(&arquivo, cfg.sample_rate, cfg.channels)?;
    Ok(Aberto {
        _fluxo: fluxo,
        nome: nome(dispositivo),
        estado,
        erros: rx,
        gravador,
        arquivo,
    })
}

fn construir<T: SizedSample>(
    d: &cpal::Device,
    cfg: cpal::StreamConfig,
    estado: Arc<Mutex<Compartilhado>>,
    tx: mpsc::Sender<(Instant, String, cpal::Error)>,
) -> Result<cpal::Stream>
where
    f32: FromSample<T>,
{
    let s = d.build_input_stream::<T, _, _>(
        cfg,
        move |dados: &[T], _| {
            let mut e = estado.lock().unwrap();
            for x in dados {
                let v = x.to_sample::<f32>();
                e.pico = e.pico.max(v.abs());
                e.amostras.push(v);
            }
            e.callbacks += 1;
            e.ultimo_callback = Some(Instant::now());
        },
        move |err| {
            let _ = tx.send((Instant::now(), hora(), err));
        },
        None,
    )?;
    Ok(s)
}

fn listar_entradas(host: &cpal::Host) -> Result<Vec<cpal::Device>> {
    let v: Vec<cpal::Device> = host.input_devices()?.collect();
    println!("\nEntradas disponíveis:");
    for (i, d) in v.iter().enumerate() {
        println!("  [{i}] {}", nome(d));
    }
    Ok(v)
}

fn fluxo(pasta: &Path, entrada: Option<usize>, teclado: Receiver<String>) -> Result<()> {
    let host = cpal::default_host();
    println!("Host de áudio: {}", host.id().name());
    let entradas = listar_entradas(&host)?;
    let (disp, modo) = match entrada {
        Some(i) => (
            entradas
                .get(i)
                .cloned()
                .ok_or_else(|| anyhow!("entrada [{i}] não existe"))?,
            "escolhida pelo índice",
        ),
        None => (
            host.default_input_device()
                .ok_or_else(|| anyhow!("sem entrada padrão"))?,
            "padrão do sistema",
        ),
    };
    let p_csv = pasta.join(format!("v3-fluxo-{}.csv", carimbo_arquivo()));
    let mut csv = Csv::criar(&p_csv, "horario,evento,detalhe,segundos_desde_marca")?;
    let mut n_take = 1;
    let mut atual = Some(abrir(&disp, pasta, n_take).context("abrir a entrada")?);
    let mut resumo = String::new();
    writeln!(
        resumo,
        "=== V3 — fluxo {} ===",
        chrono::Local::now().format("%Y-%m-%dT%H:%M:%S")
    )?;
    writeln!(resumo, "Entrada inicial: \"{}\" ({modo})", nome(&disp))?;
    println!(
        "\n[{}] Gravando de \"{}\" ({modo}).\nPressione Enter NO INSTANTE em que remover o \
         dispositivo; digite q e Enter para terminar.\n",
        hora(),
        nome(&disp)
    );
    csv.linha(&format!("{},aberto,{},", hora(), csv_campo(&nome(&disp))))?;

    let mut marca: Option<Instant> = None;
    let mut ultimo_status = Instant::now();
    let mut erro_em: Option<Instant> = None;
    let mut parado_avisado = false;
    let mut aguardando_escolha: Option<Vec<cpal::Device>> = None;

    loop {
        std::thread::sleep(Duration::from_millis(100));

        // teclado
        loop {
            match teclado.try_recv() {
                Ok(l) if l.eq_ignore_ascii_case("q") => {
                    if let Some(a) = atual.take() {
                        let s = a.gravador.finalizar()?;
                        writeln!(resumo, "Take final: {} ({s:.1} s)", a.arquivo.display())?;
                    }
                    writeln!(resumo, "CSV: {}", p_csv.display())?;
                    return acrescentar_resumo(pasta, &resumo);
                }
                Ok(l) if aguardando_escolha.is_some() && !l.is_empty() => {
                    let lista = aguardando_escolha.as_ref().unwrap();
                    match l.parse::<usize>().ok().and_then(|i| lista.get(i)) {
                        Some(d) => {
                            n_take += 1;
                            match abrir(d, pasta, n_take) {
                                Ok(a) => {
                                    println!(
                                        "[{}] Gravando de \"{}\" sem reiniciar o programa.",
                                        hora(),
                                        a.nome
                                    );
                                    csv.linha(&format!(
                                        "{},reaberto,{},",
                                        hora(),
                                        csv_campo(&a.nome)
                                    ))?;
                                    writeln!(resumo, "Reaberto sem reiniciar em: \"{}\"", a.nome)?;
                                    atual = Some(a);
                                    aguardando_escolha = None;
                                    erro_em = None;
                                    parado_avisado = false;
                                }
                                Err(e) => println!("Não abriu: {e:#}. Escolha outro índice."),
                            }
                        }
                        None => println!("Índice inválido."),
                    }
                }
                Ok(_) => {
                    marca = Some(Instant::now());
                    let h = hora();
                    println!("[{h}] MARCA: aguardando o erro do fluxo...");
                    csv.linha(&format!("{h},marca,,"))?;
                }
                Err(_) => break,
            }
        }

        let Some(a) = atual.as_mut() else { continue };

        // grava o que chegou
        let (novas, ultimo_cb, pico) = {
            let mut e = a.estado.lock().unwrap();
            let v = std::mem::take(&mut e.amostras);
            let p = e.pico;
            e.pico = 0.0;
            (v, e.ultimo_callback, p)
        };
        a.gravador.escrever(&novas)?;
        if !novas.is_empty() && erro_em.is_some_and(|t| t.elapsed() > Duration::from_millis(300)) {
            println!(
                "[{}] Callbacks continuam depois do erro: o Windows redirecionou o fluxo para outro dispositivo.",
                hora()
            );
            csv.linha(&format!("{},continua_apos_erro,,", hora()))?;
            writeln!(resumo, "Fluxo continuou depois do erro (redirecionado)")?;
            erro_em = None;
        }

        // erros do fluxo
        while let Ok((quando, h, err)) = a.erros.try_recv() {
            let desde = marca.map(|m| quando.duration_since(m).as_secs_f64());
            let extra = desde
                .map(|s| format!(" ({s:.2} s depois da marca)"))
                .unwrap_or_default();
            println!("[{h}] ERRO DO FLUXO: {:?} — {err}{extra}", err.kind());
            csv.linha(&format!(
                "{h},erro,{},{}",
                csv_campo(&format!("{:?}: {err}", err.kind())),
                desde.map(|s| format!("{s:.3}")).unwrap_or_default()
            ))?;
            writeln!(resumo, "Erro recebido: {:?} — {err}{extra}", err.kind())?;
            erro_em = Some(quando);
            marca = None;
        }

        // vigia: fluxo parado sem erro
        if let Some(t) = ultimo_cb {
            if t.elapsed() > Duration::from_secs(1) && !parado_avisado {
                println!(
                    "[{}] O fluxo não entrega áudio há {:.1} s.",
                    hora(),
                    t.elapsed().as_secs_f64()
                );
                csv.linha(&format!("{},parado,,", hora()))?;
                parado_avisado = true;
            }
        }

        // depois do erro ou da parada: salva o take incompleto e oferece outra entrada
        let encerrar = (erro_em.is_some_and(|t| t.elapsed() > Duration::from_secs(1))
            && novas.is_empty())
            || (parado_avisado && erro_em.is_none() && aguardando_escolha.is_none());
        if encerrar && aguardando_escolha.is_none() {
            let a = atual.take().expect("fluxo aberto");
            let s = a.gravador.finalizar()?;
            println!(
                "[{}] Take incompleto salvo: {} ({s:.1} s de áudio preservados).",
                hora(),
                a.arquivo.display()
            );
            csv.linha(&format!(
                "{},take_salvo,{},",
                hora(),
                csv_campo(&a.arquivo.display().to_string())
            ))?;
            writeln!(
                resumo,
                "Take incompleto salvo: {} ({s:.1} s)",
                a.arquivo.display()
            )?;
            let lista = listar_entradas(&cpal::default_host())?;
            println!("Digite o índice de outra entrada e Enter (ou q para terminar).");
            aguardando_escolha = Some(lista);
            continue;
        }

        if ultimo_status.elapsed() >= Duration::from_secs(1) {
            ultimo_status = Instant::now();
            let db = if pico > 0.0 {
                20.0 * pico.log10()
            } else {
                -120.0
            };
            println!(
                "[{}] gravando \"{}\": {:.1} s, pico {db:.0} dBFS",
                hora(),
                a.nome,
                a.gravador.segundos()
            );
        }
    }
}
