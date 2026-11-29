//! CLI da V4: mixa M&E + takes, exporta MP4 com o FFmpeg externo e confere o resultado.

use anyhow::{Context, Result};
use clap::Parser;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;
use v4_export::*;

#[derive(Parser)]
#[command(
    name = "v4-export",
    about = "V4: exportação MP4 (vídeo copiado + áudio AAC) — C5, RF-PRJ-06"
)]
struct Cli {
    /// Pasta da cena (scene.json, video.mp4, me.wav)
    #[arg(long, default_value = "../assets/out/cena-teste")]
    cena: PathBuf,
    /// Lista de takes (JSON); padrão: <cena>/takes/takes.json
    #[arg(long)]
    takes: Option<PathBuf>,
    /// Executável do FFmpeg (no app: sidecar ffmpeg-x86_64-pc-windows-msvc.exe)
    #[arg(long, default_value = "ffmpeg")]
    ffmpeg: PathBuf,
    /// Executável do ffprobe; padrão: ao lado do ffmpeg, ou o do PATH
    #[arg(long)]
    ffprobe: Option<PathBuf>,
    /// Pasta dos resultados
    #[arg(long, default_value = "out")]
    pasta: PathBuf,
    /// Nome do MP4 final dentro da pasta de resultados
    #[arg(long, default_value = "exportacao.mp4")]
    saida: String,
    /// Simula o botão Cancelar depois deste tempo (ms) e confere que nada parcial ficou
    #[arg(long)]
    cancelar_apos_ms: Option<u64>,
}

fn ffprobe_padrao(ffmpeg: &Path) -> PathBuf {
    let ext = if cfg!(windows) { ".exe" } else { "" };
    if let Some(dir) = ffmpeg.parent().filter(|d| !d.as_os_str().is_empty()) {
        let p = dir.join(format!("ffprobe{ext}"));
        if p.exists() {
            return p;
        }
    }
    PathBuf::from("ffprobe")
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    fs::create_dir_all(&cli.pasta)?;
    let ffprobe = cli
        .ffprobe
        .clone()
        .unwrap_or_else(|| ffprobe_padrao(&cli.ffmpeg));
    let mut rel = String::new();
    let agora = chrono::Local::now();
    writeln!(
        rel,
        "=== V4 — exportação {} ===",
        agora.format("%Y-%m-%dT%H:%M:%S")
    )?;

    // 1. Build do FFmpeg e licença
    let b = info_build(&cli.ffmpeg)?;
    writeln!(
        rel,
        "FFmpeg: {} ({})",
        b.primeira_linha,
        cli.ffmpeg.display()
    )?;
    writeln!(rel, "Licença do build: {}", b.licenca())?;
    writeln!(
        rel,
        "Codificador AAC nativo presente: {}",
        if b.tem_aac { "sim" } else { "NÃO" }
    )?;
    writeln!(
        rel,
        "Nome como sidecar do Tauri no Windows: {NOME_SIDECAR_WINDOWS}"
    )?;
    print!("{rel}");

    // 2. Cena e takes
    exigir(&cli.cena.join("scene.json"), "scene.json")?;
    let cena: Cena = serde_json::from_str(&fs::read_to_string(cli.cena.join("scene.json"))?)
        .context("ler scene.json")?;
    let video = cli.cena.join("video.mp4");
    exigir(&video, "video.mp4")?;
    let me = ler_wav(&cli.cena.join("me.wav"))?;
    let p_takes = cli
        .takes
        .clone()
        .unwrap_or_else(|| cli.cena.join("takes").join("takes.json"));
    let lista: ListaTakes = serde_json::from_str(&fs::read_to_string(&p_takes)?)
        .with_context(|| format!("ler {}", p_takes.display()))?;
    let base = p_takes.parent().unwrap_or(Path::new("."));
    let mut takes = Vec::new();
    for t in &lista.takes {
        takes.push((ler_wav(&base.join(&t.arquivo))?, t.inicio_ms, t.ganho_db));
    }

    // 3. Mixagem
    let mix = mixar(&me, &takes, cena.duration_ms);
    let p_mix = cli.pasta.join("mix.wav");
    escrever_wav_f32(&p_mix, &mix.audio)?;
    let mut t = String::new();
    writeln!(
        t,
        "Cena \"{}\": {} ms, {} fps; M&E {} Hz {} canais; {} takes; amostras limitadas: {}",
        cena.scene,
        cena.duration_ms,
        cena.fps(),
        me.taxa,
        me.canais,
        takes.len(),
        mix.limitadas
    )?;

    // 4. Exportação
    let destino = cli.pasta.join(&cli.saida);
    let _ = fs::remove_file(&destino);
    let mut ultimo = -1i32;
    let fim = exportar(
        &cli.ffmpeg,
        &video,
        &p_mix,
        &destino,
        cena.duration_ms,
        cli.cancelar_apos_ms.map(Duration::from_millis),
        |f| {
            let pct = (f * 100.0) as i32;
            if pct / 10 != ultimo / 10 {
                ultimo = pct;
                println!("  progresso {pct:3}%");
            }
        },
    )?;
    match fim {
        FimExportacao::Cancelada => {
            let sobrou = destino.exists() || caminho_parcial(&destino).exists();
            writeln!(
                t,
                "Cancelamento após {} ms: {}",
                cli.cancelar_apos_ms.unwrap_or(0),
                if sobrou {
                    "REPROVADO — ficou arquivo no destino"
                } else {
                    "APROVADO — nenhum arquivo parcial no destino"
                }
            )?;
        }
        FimExportacao::Concluida { segundos } => {
            writeln!(t, "Exportado em {segundos:.1} s: {}", destino.display())?;
            // 5. Conferência
            let sonda = sondar(&ffprobe, &destino)?;
            let fonte = sondar(&ffprobe, &video)?;
            let codec_fonte = fonte
                .streams
                .iter()
                .find(|f| f.codec_type == "video")
                .map(|f| f.codec_name.clone())
                .unwrap_or_default();
            let mut v = verificar(&sonda, cena.duration_ms, cena.fps(), &codec_fonte);
            let md5_ok = md5_video(&cli.ffmpeg, &video)? == md5_video(&cli.ffmpeg, &destino)?;
            v.itens.push((
                "vídeo copiado sem recodificar (MD5 dos pacotes igual ao da fonte)".into(),
                md5_ok,
            ));
            if let Some(vf) = sonda.streams.iter().find(|f| f.codec_type == "video") {
                writeln!(
                    t,
                    "Vídeo: {} {}x{} ({} quadros)",
                    vf.codec_name,
                    vf.width.unwrap_or(0),
                    vf.height.unwrap_or(0),
                    vf.nb_frames.clone().unwrap_or_default()
                )?;
            }
            if let Some(af) = sonda.streams.iter().find(|f| f.codec_type == "audio") {
                writeln!(
                    t,
                    "Áudio: {} {} Hz {} canais",
                    af.codec_name,
                    af.sample_rate.clone().unwrap_or_default(),
                    af.channels.unwrap_or(0)
                )?;
            }
            for (item, ok) in &v.itens {
                writeln!(t, "  [{}] {item}", if *ok { "ok" } else { "FALHA" })?;
            }
            writeln!(
                t,
                "Conferência automática (RF-PRJ-06): {}",
                if v.aprovado() {
                    "APROVADO"
                } else {
                    "REPROVADO"
                }
            )?;
            writeln!(
                t,
                "Falta (manual, C5): abrir o MP4 no app de mídia padrão do Windows 10 e do 11."
            )?;
        }
    }
    print!("{t}");
    rel.push_str(&t);
    let p = cli.pasta.join("v4-relatorio.txt");
    let mut f = OpenOptions::new().create(true).append(true).open(&p)?;
    writeln!(f, "{rel}")?;
    println!("Relatório acrescentado em {}", p.display());
    Ok(())
}
