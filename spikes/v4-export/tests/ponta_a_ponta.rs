//! Teste ponta a ponta da V4 com o FFmpeg instalado (variáveis FFMPEG e FFPROBE ou PATH).
//! Gera uma cena curta própria, mixa, exporta, confere e testa o cancelamento.
//! Sem FFmpeg disponível, o teste é pulado com aviso.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use v4_export::*;

fn ferramenta(var: &str, nome: &str) -> Option<PathBuf> {
    let p = std::env::var_os(var)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(nome));
    Command::new(&p)
        .arg("-version")
        .output()
        .ok()?
        .status
        .success()
        .then_some(p)
}

fn ffmpeg_ok(ffmpeg: &Path, args: &[&str]) {
    let o = Command::new(ffmpeg).args(args).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

fn encoder_video(ffmpeg: &Path) -> &'static str {
    let o = Command::new(ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&o.stdout);
    ["libx264", "h264_mf", "mpeg4"]
        .into_iter()
        .find(|e| s.lines().any(|l| l.split_whitespace().nth(1) == Some(e)))
        .expect("nenhum encoder de vídeo para o teste")
}

#[test]
fn rf_prj_06_exporta_cena_curta_copiando_video_e_cancela_sem_sobras() {
    let (Some(ffmpeg), Some(ffprobe)) = (
        ferramenta("FFMPEG", "ffmpeg"),
        ferramenta("FFPROBE", "ffprobe"),
    ) else {
        eprintln!("AVISO: ffmpeg/ffprobe não encontrados; teste ponta a ponta pulado");
        return;
    };
    let dir = std::env::temp_dir().join(format!("v4-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let video = dir.join("video.mp4");
    let enc = encoder_video(&ffmpeg);
    // 6 s, 30 fps, sem áudio
    ffmpeg_ok(
        &ffmpeg,
        &[
            "-hide_banner",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=30",
            "-frames:v",
            "180",
            "-an",
            "-c:v",
            enc,
            "-pix_fmt",
            "yuv420p",
            "-g",
            "60",
            video.to_str().unwrap(),
        ],
    );
    let codec_fonte = sondar(&ffprobe, &video).unwrap().streams[0]
        .codec_name
        .clone();

    let me = Audio {
        taxa: 48_000,
        canais: 2,
        amostras: (0..48_000 * 6 * 2)
            .map(|i| ((i as f32) * 0.01).sin() * 0.1)
            .collect(),
    };
    let take = Audio {
        taxa: 44_100,
        canais: 1,
        amostras: vec![0.3; 44_100],
    };
    let mix = mixar(&me, &[(take, 2_000, 0.0)], 6_000);
    assert_eq!(mix.audio.quadros(), 48_000 * 6);
    let p_mix = dir.join("mix.wav");
    escrever_wav_f32(&p_mix, &mix.audio).unwrap();

    let destino = dir.join("saida.mp4");
    let mut ultimo = 0.0;
    let fim = exportar(&ffmpeg, &video, &p_mix, &destino, 6_000, None, |f| {
        ultimo = f
    })
    .unwrap();
    assert!(matches!(fim, FimExportacao::Concluida { .. }));
    assert_eq!(ultimo, 1.0);
    assert!(!caminho_parcial(&destino).exists());

    let sonda = sondar(&ffprobe, &destino).unwrap();
    let v = verificar(&sonda, 6_000, 30, &codec_fonte);
    for (item, ok) in &v.itens {
        eprintln!("[{}] {item}", if *ok { "ok" } else { "FALHA" });
    }
    assert!(v.aprovado());
    assert_eq!(
        md5_video(&ffmpeg, &video).unwrap(),
        md5_video(&ffmpeg, &destino).unwrap()
    );

    // Cancelamento imediato: nada no destino
    let destino2 = dir.join("cancelada.mp4");
    let fim = exportar(
        &ffmpeg,
        &video,
        &p_mix,
        &destino2,
        6_000,
        Some(Duration::ZERO),
        |_| {},
    )
    .unwrap();
    assert_eq!(fim, FimExportacao::Cancelada);
    assert!(!destino2.exists());
    assert!(!caminho_parcial(&destino2).exists());

    std::fs::remove_dir_all(dir).unwrap();
}
