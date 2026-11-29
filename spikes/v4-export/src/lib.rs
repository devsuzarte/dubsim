//! V4 (Fase 0) — mixagem do M&E com os takes e exportação MP4 pelo FFmpeg externo.
//!
//! O vídeo da cena é copiado sem recodificar (`-c:v copy`) e só o áudio mixado é
//! codificado em AAC pelo codificador nativo do FFmpeg (ADR-0011 §6, RF-PRJ-06).
//! Protótipo descartável: não é código de produto.

use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// ------------------------------------------------------------------ cena e takes

/// Partes de `scene.json` usadas aqui (formato de `dubsim-domain::Script` + extras de teste).
#[derive(Debug, Clone, Deserialize)]
pub struct Cena {
    pub scene: String,
    pub duration_ms: u64,
    #[serde(default)]
    pub video: Option<InfoVideo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InfoVideo {
    pub fps: u32,
}

impl Cena {
    pub fn fps(&self) -> u32 {
        self.video.as_ref().map(|v| v.fps).unwrap_or(30)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Take {
    pub arquivo: String,
    pub inicio_ms: u64,
    #[serde(default)]
    pub ganho_db: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ListaTakes {
    pub takes: Vec<Take>,
}

// ------------------------------------------------------------------ áudio

/// Áudio intercalado em f32.
#[derive(Debug, Clone, PartialEq)]
pub struct Audio {
    pub taxa: u32,
    pub canais: u16,
    pub amostras: Vec<f32>,
}

impl Audio {
    pub fn quadros(&self) -> usize {
        self.amostras.len() / self.canais as usize
    }
}

pub fn ler_wav(p: &Path) -> Result<Audio> {
    let mut r = hound::WavReader::open(p).with_context(|| format!("abrir {}", p.display()))?;
    let spec = r.spec();
    let amostras: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let escala = (1i64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>()
                .map(|s| s.map(|v| v as f32 / escala))
                .collect::<Result<_, _>>()?
        }
    };
    Ok(Audio {
        taxa: spec.sample_rate,
        canais: spec.channels,
        amostras,
    })
}

pub fn escrever_wav_f32(p: &Path, a: &Audio) -> Result<()> {
    let spec = hound::WavSpec {
        channels: a.canais,
        sample_rate: a.taxa,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(p, spec)?;
    for s in &a.amostras {
        w.write_sample(*s)?;
    }
    w.finalize()?;
    Ok(())
}

/// Valor do quadro `q`, canal `c` de `a`, convertido para `canais_destino`
/// (mono é repetido; estéreo para mono faz a média).
fn amostra(a: &Audio, q: usize, c: usize, canais_destino: usize) -> f32 {
    let n = a.canais as usize;
    let base = q * n;
    if n == canais_destino {
        a.amostras[base + c]
    } else if n == 1 {
        a.amostras[base]
    } else if canais_destino == 1 {
        a.amostras[base..base + n].iter().sum::<f32>() / n as f32
    } else {
        a.amostras[base + c.min(n - 1)]
    }
}

/// Reamostragem linear (suficiente para o protótipo; o produto usará um reamostrador de qualidade).
pub fn reamostrar(a: &Audio, taxa: u32) -> Audio {
    if a.taxa == taxa || a.quadros() == 0 {
        return a.clone();
    }
    let n = a.canais as usize;
    let quadros = ((a.quadros() as u64 * taxa as u64) / a.taxa as u64) as usize;
    let mut out = Vec::with_capacity(quadros * n);
    for q in 0..quadros {
        let pos = q as f64 * a.taxa as f64 / taxa as f64;
        let i = pos.floor() as usize;
        let f = (pos - i as f64) as f32;
        let j = (i + 1).min(a.quadros() - 1);
        for c in 0..n {
            let x0 = a.amostras[i * n + c];
            let x1 = a.amostras[j * n + c];
            out.push(x0 + (x1 - x0) * f);
        }
    }
    Audio {
        taxa,
        canais: a.canais,
        amostras: out,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResultadoMix {
    pub audio: Audio,
    /// Amostras que passaram de ±1,0 e foram limitadas.
    pub limitadas: usize,
}

/// Mixa o M&E com os takes nas posições dadas. A duração final é exatamente
/// `duracao_ms` (o M&E é cortado ou completado com silêncio).
pub fn mixar(me: &Audio, takes: &[(Audio, u64, f32)], duracao_ms: u64) -> ResultadoMix {
    let taxa = me.taxa;
    let canais = me.canais as usize;
    let quadros = (duracao_ms * taxa as u64 / 1000) as usize;
    let mut out = vec![0.0f32; quadros * canais];
    for q in 0..quadros.min(me.quadros()) {
        for c in 0..canais {
            out[q * canais + c] = me.amostras[q * canais + c];
        }
    }
    for (take, inicio_ms, ganho_db) in takes {
        let t = reamostrar(take, taxa);
        let ganho = 10f32.powf(ganho_db / 20.0);
        let ini = (*inicio_ms * taxa as u64 / 1000) as usize;
        for q in 0..t.quadros() {
            let dest = ini + q;
            if dest >= quadros {
                break;
            }
            for c in 0..canais {
                out[dest * canais + c] += ganho * amostra(&t, q, c, canais);
            }
        }
    }
    let mut limitadas = 0;
    for s in out.iter_mut() {
        if s.abs() > 1.0 {
            limitadas += 1;
            *s = s.clamp(-1.0, 1.0);
        }
    }
    ResultadoMix {
        audio: Audio {
            taxa,
            canais: me.canais,
            amostras: out,
        },
        limitadas,
    }
}

// ------------------------------------------------------------------ ffmpeg

/// Nome que o FFmpeg deve ter como sidecar do Tauri no Windows x64
/// (`bundle.externalBin = ["binaries/ffmpeg"]` + sufixo do target triple).
pub const NOME_SIDECAR_WINDOWS: &str = "ffmpeg-x86_64-pc-windows-msvc.exe";

#[derive(Debug, Clone, PartialEq)]
pub struct InfoBuild {
    pub primeira_linha: String,
    pub configuracao: String,
    pub gpl: bool,
    pub nonfree: bool,
    pub tem_aac: bool,
}

impl InfoBuild {
    pub fn licenca(&self) -> &'static str {
        if self.nonfree {
            "nonfree (NÃO redistribuível)"
        } else if self.gpl {
            "GPL (não serve para o produto; só para testes locais)"
        } else {
            "LGPL (sem --enable-gpl e sem --enable-nonfree)"
        }
    }
}

/// Interpreta a saída de `ffmpeg -version` e de `ffmpeg -encoders`.
pub fn interpretar_build(versao: &str, encoders: &str) -> InfoBuild {
    let primeira_linha = versao.lines().next().unwrap_or("").trim().to_string();
    let configuracao = versao
        .lines()
        .find(|l| l.trim_start().starts_with("configuration:"))
        .unwrap_or("")
        .trim()
        .to_string();
    let tem_aac = encoders.lines().any(|l| {
        let mut p = l.split_whitespace();
        p.next().is_some_and(|f| f.starts_with('A')) && p.next() == Some("aac")
    });
    InfoBuild {
        gpl: configuracao.contains("--enable-gpl"),
        nonfree: configuracao.contains("--enable-nonfree"),
        tem_aac,
        primeira_linha,
        configuracao,
    }
}

pub fn info_build(ffmpeg: &Path) -> Result<InfoBuild> {
    let v = Command::new(ffmpeg)
        .args(["-hide_banner", "-version"])
        .output()
        .with_context(|| format!("executar {}", ffmpeg.display()))?;
    let e = Command::new(ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .output()?;
    // `-hide_banner -version` ainda imprime a versão
    let mut versao = String::from_utf8_lossy(&v.stdout).to_string();
    if versao.trim().is_empty() {
        let v2 = Command::new(ffmpeg).arg("-version").output()?;
        versao = String::from_utf8_lossy(&v2.stdout).to_string();
    }
    Ok(interpretar_build(
        &versao,
        &String::from_utf8_lossy(&e.stdout),
    ))
}

/// Argumentos do FFmpeg: copia o vídeo, codifica o áudio mixado em AAC.
pub fn argumentos_exportacao(video: &Path, mix: &Path, destino: &Path) -> Vec<String> {
    ["-hide_banner", "-nostdin", "-y", "-loglevel", "error", "-i"]
        .iter()
        .map(|s| s.to_string())
        .chain([video.display().to_string()])
        .chain(["-i".into(), mix.display().to_string()])
        .chain(
            [
                "-map",
                "0:v:0",
                "-map",
                "1:a:0",
                "-c:v",
                "copy",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-movflags",
                "+faststart",
                "-f",
                "mp4",
                "-progress",
                "pipe:1",
                "-nostats",
            ]
            .iter()
            .map(|s| s.to_string()),
        )
        .chain([destino.display().to_string()])
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub enum FimExportacao {
    Concluida { segundos: f64 },
    Cancelada,
}

/// Arquivo temporário ao lado do destino; só vira o destino quando o FFmpeg termina bem.
pub fn caminho_parcial(destino: &Path) -> PathBuf {
    let mut nome = destino
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    nome.push_str(".parcial");
    destino.with_file_name(nome)
}

/// Executa o FFmpeg com barra de progresso. `cancelar_apos` simula o botão Cancelar.
pub fn exportar(
    ffmpeg: &Path,
    video: &Path,
    mix: &Path,
    destino: &Path,
    duracao_ms: u64,
    cancelar_apos: Option<Duration>,
    mut progresso: impl FnMut(f64),
) -> Result<FimExportacao> {
    let parcial = caminho_parcial(destino);
    let _ = std::fs::remove_file(&parcial);
    let inicio = Instant::now();
    let mut filho = Command::new(ffmpeg)
        .args(argumentos_exportacao(video, mix, &parcial))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("iniciar {}", ffmpeg.display()))?;
    let stdout = filho.stdout.take().expect("stdout");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for l in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    loop {
        while let Ok(l) = rx.try_recv() {
            if let Some(v) = l
                .strip_prefix("out_time_us=")
                .or(l.strip_prefix("out_time_ms="))
            {
                if let Ok(us) = v.trim().parse::<f64>() {
                    progresso((us / 1000.0 / duracao_ms as f64).clamp(0.0, 1.0));
                }
            }
        }
        if let Some(st) = filho.try_wait()? {
            if !st.success() {
                let mut err = String::new();
                if let Some(mut e) = filho.stderr.take() {
                    use std::io::Read;
                    let _ = e.read_to_string(&mut err);
                }
                let _ = std::fs::remove_file(&parcial);
                bail!("ffmpeg terminou com {st}: {}", err.trim());
            }
            break;
        }
        if cancelar_apos.is_some_and(|c| inicio.elapsed() >= c) {
            filho.kill()?;
            filho.wait()?;
            std::fs::remove_file(&parcial).ok();
            return Ok(FimExportacao::Cancelada);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    progresso(1.0);
    std::fs::rename(&parcial, destino).context("mover o arquivo parcial para o destino")?;
    Ok(FimExportacao::Concluida {
        segundos: inicio.elapsed().as_secs_f64(),
    })
}

// ------------------------------------------------------------------ ffprobe

#[derive(Debug, Clone, Deserialize)]
pub struct Sonda {
    pub streams: Vec<Faixa>,
    pub format: Formato,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Faixa {
    pub codec_type: String,
    pub codec_name: String,
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub nb_frames: Option<String>,
    #[serde(default)]
    pub sample_rate: Option<String>,
    #[serde(default)]
    pub channels: Option<u32>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Formato {
    pub duration: String,
}

pub fn sondar(ffprobe: &Path, arquivo: &Path) -> Result<Sonda> {
    let o = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-show_streams",
            "-show_format",
            "-of",
            "json",
        ])
        .arg(arquivo)
        .output()
        .with_context(|| format!("executar {}", ffprobe.display()))?;
    if !o.status.success() {
        bail!("ffprobe falhou: {}", String::from_utf8_lossy(&o.stderr));
    }
    Ok(serde_json::from_slice(&o.stdout)?)
}

/// MD5 dos pacotes da faixa de vídeo (sem decodificar): igual na fonte e na saída
/// prova que o vídeo foi copiado sem recodificar.
pub fn md5_video(ffmpeg: &Path, arquivo: &Path) -> Result<String> {
    let o = Command::new(ffmpeg)
        .args(["-hide_banner", "-nostdin", "-loglevel", "error", "-i"])
        .arg(arquivo)
        .args(["-map", "0:v:0", "-c", "copy", "-f", "md5", "-"])
        .output()?;
    if !o.status.success() {
        bail!(
            "md5 do vídeo falhou: {}",
            String::from_utf8_lossy(&o.stderr)
        );
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

#[derive(Debug, Clone)]
pub struct Verificacao {
    pub itens: Vec<(String, bool)>,
}

impl Verificacao {
    pub fn aprovado(&self) -> bool {
        !self.itens.is_empty() && self.itens.iter().all(|(_, ok)| *ok)
    }
}

fn dur(s: &Option<String>) -> Option<f64> {
    s.as_ref().and_then(|v| v.parse().ok())
}

/// Confere faixas e duração (diferença ≤ 1 quadro em relação à cena).
pub fn verificar(sonda: &Sonda, cena_ms: u64, fps: u32, codec_video_fonte: &str) -> Verificacao {
    let quadro = 1.0 / fps as f64;
    let cena = cena_ms as f64 / 1000.0;
    let mut itens = Vec::new();
    let videos: Vec<&Faixa> = sonda
        .streams
        .iter()
        .filter(|f| f.codec_type == "video")
        .collect();
    let audios: Vec<&Faixa> = sonda
        .streams
        .iter()
        .filter(|f| f.codec_type == "audio")
        .collect();
    itens.push((
        format!(
            "1 faixa de vídeo {codec_video_fonte} (achou {})",
            videos.len()
        ),
        videos.len() == 1 && videos[0].codec_name == codec_video_fonte,
    ));
    itens.push((
        format!(
            "1 faixa de áudio aac (achou {}: {})",
            audios.len(),
            audios
                .iter()
                .map(|a| a.codec_name.as_str())
                .collect::<Vec<_>>()
                .join(",")
        ),
        audios.len() == 1 && audios[0].codec_name == "aac",
    ));
    let df: Option<f64> = sonda.format.duration.parse().ok();
    let mut checar = |rotulo: &str, d: Option<f64>| {
        let ok = d.is_some_and(|d| (d - cena).abs() <= quadro + 1e-9);
        let txt = d
            .map(|d| format!("{d:.4} s (diferença {:+.1} ms)", (d - cena) * 1000.0))
            .unwrap_or_else(|| "sem duração".into());
        itens.push((
            format!("{rotulo}: {txt}; limite ±{:.1} ms", quadro * 1000.0),
            ok,
        ));
    };
    checar("duração do arquivo", df);
    checar(
        "duração do vídeo",
        videos.first().and_then(|v| dur(&v.duration)),
    );
    checar(
        "duração do áudio",
        audios.first().and_then(|a| dur(&a.duration)),
    );
    Verificacao { itens }
}

/// Erro amigável quando um caminho não existe.
pub fn exigir(p: &Path, o_que: &str) -> Result<()> {
    if !p.exists() {
        return Err(anyhow!("{o_que} não encontrado: {}", p.display()));
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn mono(taxa: u32, v: Vec<f32>) -> Audio {
        Audio {
            taxa,
            canais: 1,
            amostras: v,
        }
    }

    #[test]
    fn rf_prj_06_mix_tem_exatamente_a_duracao_da_cena() {
        let me = Audio {
            taxa: 1000,
            canais: 2,
            amostras: vec![0.1; 2 * 500],
        };
        let r = mixar(&me, &[], 800);
        assert_eq!(r.audio.quadros(), 800);
        assert_eq!(r.audio.amostras[2 * 499], 0.1);
        assert_eq!(r.audio.amostras[2 * 500], 0.0);
        let r = mixar(&me, &[], 300);
        assert_eq!(r.audio.quadros(), 300);
    }

    #[test]
    fn rf_prj_06_take_entra_na_posicao_e_no_ganho() {
        let me = Audio {
            taxa: 1000,
            canais: 2,
            amostras: vec![0.0; 2 * 1000],
        };
        let take = mono(1000, vec![0.5; 10]);
        let r = mixar(&me, &[(take, 250, -6.0206)], 1000);
        let a = &r.audio.amostras;
        assert_eq!(a[2 * 249], 0.0);
        assert!((a[2 * 250] - 0.25).abs() < 1e-4);
        assert!((a[2 * 259 + 1] - 0.25).abs() < 1e-4);
        assert_eq!(a[2 * 260], 0.0);
    }

    #[test]
    fn rf_prj_06_take_alem_do_fim_e_cortado_e_limitador_conta() {
        let me = Audio {
            taxa: 1000,
            canais: 1,
            amostras: vec![0.9; 100],
        };
        let take = mono(1000, vec![0.5; 50]);
        let r = mixar(&me, &[(take, 80, 0.0)], 100);
        assert_eq!(r.audio.quadros(), 100);
        assert_eq!(r.limitadas, 20);
        assert!(r.audio.amostras.iter().all(|s| s.abs() <= 1.0));
    }

    #[test]
    fn reamostragem_preserva_duracao() {
        let t = mono(44_100, vec![0.0; 44_100]);
        let r = reamostrar(&t, 48_000);
        assert_eq!(r.quadros(), 48_000);
    }

    #[test]
    fn wav_ida_e_volta() {
        let dir = std::env::temp_dir().join(format!("v4-wav-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.wav");
        let a = Audio {
            taxa: 48_000,
            canais: 2,
            amostras: vec![0.25, -0.5, 0.0, 1.0],
        };
        escrever_wav_f32(&p, &a).unwrap();
        assert_eq!(ler_wav(&p).unwrap(), a);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn c5_reconhece_build_lgpl_gpl_e_aac() {
        let lgpl =
            "ffmpeg version n8.1\nbuilt with gcc\nconfiguration: --prefix=/x --enable-libvpx\n";
        let gpl = "ffmpeg version 6.1\nconfiguration: --enable-gpl --enable-libx264\n";
        let enc = " A....D aac                  AAC (Advanced Audio Coding)\n V....D h264_mf  H264 via MediaFoundation\n";
        let b = interpretar_build(lgpl, enc);
        assert!(!b.gpl && !b.nonfree && b.tem_aac);
        assert!(b.licenca().starts_with("LGPL"));
        let b = interpretar_build(gpl, "");
        assert!(b.gpl && !b.tem_aac);
    }

    #[test]
    fn rf_prj_06_parcial_fica_ao_lado_do_destino() {
        assert_eq!(
            caminho_parcial(Path::new("/x/y/cena.mp4")),
            PathBuf::from("/x/y/cena.mp4.parcial")
        );
    }

    #[test]
    fn rf_prj_06_verificacao_aceita_ate_1_quadro() {
        let j = r#"{"streams":[
            {"codec_type":"video","codec_name":"h264","duration":"180.000000"},
            {"codec_type":"audio","codec_name":"aac","duration":"180.021333"}],
            "format":{"duration":"180.021333"}}"#;
        let s: Sonda = serde_json::from_str(j).unwrap();
        assert!(verificar(&s, 180_000, 30, "h264").aprovado());
        let j = j.replace("180.021333", "180.040000");
        let s: Sonda = serde_json::from_str(&j).unwrap();
        assert!(!verificar(&s, 180_000, 30, "h264").aprovado());
    }
}
