//! Ponta a ponta com o FFmpeg real: gera um MP4 curto, inspeciona, extrai o áudio,
//! exporta de novo e cancela. Pula com aviso quando não há FFmpeg (DUBSIM_FFMPEG ou PATH).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use dubsim_media::{Ffmpeg, MediaError};

fn ffmpeg() -> Option<Ffmpeg> {
    match Ffmpeg::locate() {
        Ok(f) => Some(f),
        Err(e) => {
            eprintln!("teste pulado: {e}");
            None
        }
    }
}

/// MP4 de teste: vídeo testsrc 320x240 a 30 fps + tom de 440 Hz, `segundos` de duração.
fn gerar_mp4(f: &Ffmpeg, destino: &Path, segundos: u32) -> bool {
    let codec = if Command::new(f.ffmpeg_path())
        .args(["-hide_banner", "-encoders"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("libx264"))
        .unwrap_or(false)
    {
        "libx264"
    } else {
        "mpeg4"
    };
    let d = segundos.to_string();
    Command::new(f.ffmpeg_path())
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
        ])
        .arg(format!("testsrc=size=320x240:rate=30:duration={d}"))
        .args(["-f", "lavfi", "-i"])
        .arg(format!("sine=frequency=440:sample_rate=44100:duration={d}"))
        .args([
            "-c:v",
            codec,
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(destino)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn pasta() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().to_path_buf();
    (t, p)
}

#[test]
fn rf_edt_10_rf_prj_06_importar_extrair_e_exportar() {
    let Some(f) = ffmpeg() else { return };
    let (_t, dir) = pasta();
    let entrada = dir.join("cena.mp4");
    assert!(gerar_mp4(&f, &entrada, 3), "não gerou o MP4 de teste");

    let info = f.probe(&entrada).unwrap();
    let video = info.video.expect("tem vídeo");
    assert_eq!((video.width, video.height), (320, 240));
    assert_eq!(video.fps_num / video.fps_den.max(1), 30);
    assert!(info.audio.is_some());
    assert!(
        (2_900..=3_100).contains(&info.duration_ms),
        "{}",
        info.duration_ms
    );

    let wav = dir.join("original.wav");
    let ultimo = std::sync::Mutex::new(0.0f32);
    f.extract_audio(
        &entrada,
        &wav,
        &|p| *ultimo.lock().unwrap() = p,
        &AtomicBool::new(false),
    )
    .unwrap();
    let extraido = f.probe(&wav).unwrap();
    let a = extraido.audio.expect("wav com áudio");
    assert_eq!((a.sample_rate, a.channels), (48_000, 2), "48 kHz estéreo");
    assert!(extraido.duration_ms.abs_diff(info.duration_ms) <= 100);

    let saida = dir.join("dublado.mp4");
    f.export_mp4(&entrada, &wav, &saida, &|_| {}, &AtomicBool::new(false))
        .unwrap();
    let exportado = f.probe(&saida).unwrap();
    assert!(exportado.video.is_some() && exportado.audio.is_some());
    // diferença de no máximo um quadro (33 ms) mais o arredondamento do AAC
    assert!(
        exportado.duration_ms.abs_diff(info.duration_ms) <= 70,
        "{} vs {}",
        exportado.duration_ms,
        info.duration_ms
    );
    assert!(!dir.join("dublado.mp4.parcial").exists());
}

#[test]
fn rf_prj_06_cancelar_nao_deixa_arquivo_no_destino() {
    let Some(f) = ffmpeg() else { return };
    let (_t, dir) = pasta();
    let entrada = dir.join("cena.mp4");
    assert!(gerar_mp4(&f, &entrada, 2));
    let saida = dir.join("cancelado.wav");
    let r = f.extract_audio(&entrada, &saida, &|_| {}, &AtomicBool::new(true));
    assert!(matches!(r, Err(MediaError::Cancelado)), "{r:?}");
    assert!(!saida.exists());
}

#[test]
fn rf_edt_10_arquivo_que_nao_e_video_e_recusado() {
    let Some(f) = ffmpeg() else { return };
    let (_t, dir) = pasta();
    let falso = dir.join("falso.mp4");
    std::fs::write(&falso, b"isto nao e um video").unwrap();
    let r = f.probe(&falso);
    assert!(r.is_err(), "{r:?}");
    let msg = r.unwrap_err().to_string();
    assert!(!msg.is_empty());
}
