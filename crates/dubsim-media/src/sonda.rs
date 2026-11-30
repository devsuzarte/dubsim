//! Inspeção de arquivos: ffprobe (JSON) ou, sem ele, a saída de `ffmpeg -i`.

use std::path::Path;

use serde::Deserialize;

use crate::processo::comando;
use crate::{AudioInfo, MediaError, MediaInfo, VideoInfo};

#[derive(Debug, Deserialize)]
struct SondaJson {
    #[serde(default)]
    streams: Vec<FaixaJson>,
    #[serde(default)]
    format: Option<FormatoJson>,
}

#[derive(Debug, Deserialize)]
struct FaixaJson {
    #[serde(default)]
    codec_type: Option<String>,
    #[serde(default)]
    codec_name: Option<String>,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
    #[serde(default)]
    avg_frame_rate: Option<String>,
    #[serde(default)]
    r_frame_rate: Option<String>,
    #[serde(default)]
    sample_rate: Option<String>,
    #[serde(default)]
    channels: Option<u16>,
    #[serde(default)]
    duration: Option<String>,
    #[serde(default)]
    disposition: Option<DisposicaoJson>,
}

#[derive(Debug, Deserialize)]
struct DisposicaoJson {
    #[serde(default)]
    attached_pic: u8,
}

#[derive(Debug, Deserialize)]
struct FormatoJson {
    #[serde(default)]
    duration: Option<String>,
}

fn mdc(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        mdc(b, a % b)
    }
}

/// "30000/1001" → (30000, 1001); "0/0" e lixo → None.
pub(crate) fn racional(s: &str) -> Option<(u32, u32)> {
    let (n, d) = s.trim().split_once('/')?;
    let (n, d): (u32, u32) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
    if n == 0 || d == 0 {
        return None;
    }
    let g = mdc(n, d);
    Some((n / g, d / g))
}

/// fps decimal da saída de `ffmpeg -i` → fração (29,97 → 30000/1001).
pub(crate) fn fps_racional(v: f64) -> Option<(u32, u32)> {
    if v.is_nan() || v <= 0.0 {
        return None;
    }
    for n in [24_000u32, 30_000, 48_000, 60_000, 120_000] {
        if (v - n as f64 / 1001.0).abs() < 0.006 {
            return Some((n, 1001));
        }
    }
    if (v - v.round()).abs() < 0.001 {
        return Some((v.round() as u32, 1));
    }
    let n = (v * 1000.0).round() as u32;
    let g = mdc(n, 1000);
    Some((n / g, 1000 / g))
}

fn segundos_para_ms(s: &str) -> Option<u64> {
    let v: f64 = s.trim().parse().ok()?;
    (v.is_finite() && v >= 0.0).then(|| (v * 1000.0).round() as u64)
}

pub(crate) fn interpretar_ffprobe(json: &str, arquivo: &Path) -> Result<MediaInfo, MediaError> {
    let s: SondaJson = serde_json::from_str(json).map_err(|e| MediaError::ArquivoInvalido {
        arquivo: arquivo.to_path_buf(),
        detalhe: format!("resposta inesperada do ffprobe: {e}"),
    })?;
    let tipo = |f: &FaixaJson, t: &str| f.codec_type.as_deref() == Some(t);
    let video = s
        .streams
        .iter()
        .filter(|f| tipo(f, "video"))
        .find(|f| f.disposition.as_ref().is_none_or(|d| d.attached_pic == 0));
    let audio = s.streams.iter().find(|f| tipo(f, "audio"));
    let mut duration_ms = s
        .format
        .as_ref()
        .and_then(|f| f.duration.as_deref())
        .and_then(segundos_para_ms);
    if duration_ms.is_none() {
        duration_ms = s
            .streams
            .iter()
            .filter_map(|f| f.duration.as_deref().and_then(segundos_para_ms))
            .max();
    }
    Ok(MediaInfo {
        duration_ms: duration_ms.unwrap_or(0),
        video: video.map(|v| {
            let (fps_num, fps_den) = v
                .avg_frame_rate
                .as_deref()
                .and_then(racional)
                .or_else(|| v.r_frame_rate.as_deref().and_then(racional))
                .unwrap_or((0, 1));
            VideoInfo {
                width: v.width.unwrap_or(0),
                height: v.height.unwrap_or(0),
                fps_num,
                fps_den,
                codec: v.codec_name.clone().unwrap_or_default(),
            }
        }),
        audio: audio.map(|a| AudioInfo {
            sample_rate: a
                .sample_rate
                .as_deref()
                .and_then(|r| r.trim().parse().ok())
                .unwrap_or(0),
            channels: a.channels.unwrap_or(0),
        }),
    })
}

/// Divide por vírgulas fora de parênteses e colchetes.
fn partes(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut atual = String::new();
    let mut nivel = 0i32;
    for c in s.chars() {
        match c {
            '(' | '[' => nivel += 1,
            ')' | ']' => nivel -= 1,
            ',' if nivel == 0 => {
                v.push(atual.trim().to_string());
                atual.clear();
                continue;
            }
            _ => {}
        }
        atual.push(c);
    }
    if !atual.trim().is_empty() {
        v.push(atual.trim().to_string());
    }
    v
}

fn canais_do_layout(s: &str) -> Option<u16> {
    let s = s.trim();
    let base = s.split('(').next().unwrap_or(s).trim();
    let n = match base {
        "mono" => 1,
        "stereo" | "downmix" => 2,
        "2.1" | "3.0" => 3,
        "quad" | "4.0" | "3.1" => 4,
        "5.0" | "4.1" => 5,
        "5.1" | "6.0" => 6,
        "6.1" | "7.0" => 7,
        "7.1" => 8,
        _ => {
            let n = base.strip_suffix("channels")?.trim();
            return n.parse().ok();
        }
    };
    Some(n)
}

fn duracao_hhmmss(s: &str) -> Option<u64> {
    let mut p = s.trim().split(':');
    let h: f64 = p.next()?.parse().ok()?;
    let m: f64 = p.next()?.parse().ok()?;
    let seg: f64 = p.next()?.parse().ok()?;
    Some((((h * 60.0 + m) * 60.0 + seg) * 1000.0).round() as u64)
}

/// Interpreta o stderr de `ffmpeg -i <arquivo>` (só o primeiro arquivo de entrada).
pub(crate) fn interpretar_ffmpeg_i(texto: &str) -> Option<MediaInfo> {
    let mut linhas = texto.lines().skip_while(|l| !l.starts_with("Input #0"));
    linhas.next()?;
    let mut info = MediaInfo {
        duration_ms: 0,
        video: None,
        audio: None,
    };
    for l in linhas {
        let t = l.trim();
        if l.starts_with("Input #") || l.starts_with("Output #") || !l.starts_with(' ') {
            break;
        }
        if let Some(r) = t.strip_prefix("Duration:") {
            let d = r.split(',').next().unwrap_or("");
            info.duration_ms = duracao_hhmmss(d).unwrap_or(0);
        } else if t.starts_with("Stream #") {
            if let Some((_, r)) = t.split_once(": Video: ") {
                if info.video.is_some() || t.contains("(attached pic)") {
                    continue;
                }
                let p = partes(r);
                let codec = p
                    .first()
                    .and_then(|c| c.split_whitespace().next())
                    .unwrap_or("")
                    .to_string();
                let (width, height) = p
                    .iter()
                    .filter_map(|x| {
                        let tam = x.split_whitespace().next()?;
                        let (w, h) = tam.split_once('x')?;
                        Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
                    })
                    .next()
                    .unwrap_or((0, 0));
                let fps = |sufixo: &str| {
                    p.iter().find_map(|x| {
                        x.strip_suffix(sufixo)
                            .and_then(|n| n.trim().parse::<f64>().ok())
                    })
                };
                let (fps_num, fps_den) = fps(" fps")
                    .or_else(|| fps(" tbr"))
                    .and_then(fps_racional)
                    .unwrap_or((0, 1));
                info.video = Some(VideoInfo {
                    width,
                    height,
                    fps_num,
                    fps_den,
                    codec,
                });
            } else if let Some((_, r)) = t.split_once(": Audio: ") {
                if info.audio.is_some() {
                    continue;
                }
                let p = partes(r);
                let sample_rate = p
                    .iter()
                    .find_map(|x| x.strip_suffix(" Hz").and_then(|n| n.trim().parse().ok()))
                    .unwrap_or(0);
                let channels = p
                    .iter()
                    .skip(1)
                    .find_map(|x| canais_do_layout(x))
                    .unwrap_or(0);
                info.audio = Some(AudioInfo {
                    sample_rate,
                    channels,
                });
            }
        }
    }
    Some(info)
}

pub(crate) fn com_ffprobe(ffprobe: &Path, input: &Path) -> Result<MediaInfo, MediaError> {
    let o = comando(ffprobe)
        .args([
            "-v",
            "error",
            "-show_streams",
            "-show_format",
            "-of",
            "json",
        ])
        .arg(input)
        .output()
        .map_err(|erro| MediaError::Executar {
            programa: ffprobe.to_path_buf(),
            erro,
        })?;
    if !o.status.success() {
        return Err(MediaError::ArquivoInvalido {
            arquivo: input.to_path_buf(),
            detalhe: String::from_utf8_lossy(&o.stderr).trim().to_string(),
        });
    }
    interpretar_ffprobe(&String::from_utf8_lossy(&o.stdout), input)
}

pub(crate) fn com_ffmpeg(ffmpeg: &Path, input: &Path) -> Result<MediaInfo, MediaError> {
    // Sem arquivo de saída o ffmpeg termina com código 1 depois de descrever a entrada.
    let o = comando(ffmpeg)
        .args(["-hide_banner", "-nostdin", "-i"])
        .arg(input)
        .output()
        .map_err(|erro| MediaError::Executar {
            programa: ffmpeg.to_path_buf(),
            erro,
        })?;
    let texto = String::from_utf8_lossy(&o.stderr);
    interpretar_ffmpeg_i(&texto).ok_or_else(|| MediaError::ArquivoInvalido {
        arquivo: input.to_path_buf(),
        detalhe: texto
            .lines()
            .map(str::trim)
            .rfind(|l| !l.is_empty())
            .unwrap_or("sem mensagem")
            .to_string(),
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    const SAIDA_I: &str = "Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'cena.mp4':
  Metadata:
    major_brand     : isom
  Duration: 00:00:03.03, start: 0.000000, bitrate: 135 kb/s
  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709, progressive), 1920x1080 [SAR 1:1 DAR 16:9], 26 kb/s, 29.97 fps, 29.97 tbr, 30k tbn (default)
      Metadata:
        handler_name    : VideoHandler
  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 44100 Hz, mono, fltp, 69 kb/s (default)
  Stream #0:2[0x3](und): Video: mjpeg (Baseline), yuvj420p(pc), 300x300, 90k tbr, 90k tbn (attached pic)
At least one output file must be specified
";

    #[test]
    fn rf_edt_10_interpreta_ffmpeg_i_sem_ffprobe() {
        let i = interpretar_ffmpeg_i(SAIDA_I).unwrap();
        assert_eq!(i.duration_ms, 3_030);
        assert_eq!(
            i.video,
            Some(VideoInfo {
                width: 1920,
                height: 1080,
                fps_num: 30_000,
                fps_den: 1001,
                codec: "h264".into()
            })
        );
        assert_eq!(
            i.audio,
            Some(AudioInfo {
                sample_rate: 44_100,
                channels: 1
            })
        );
        assert!(interpretar_ffmpeg_i("cena.mp4: No such file or directory").is_none());
    }

    #[test]
    fn rf_edt_10_arquivo_so_de_audio_sem_video() {
        let t = "Input #0, wav, from 'a.wav':\n  Duration: 00:01:00.50, bitrate: 1536 kb/s\n  Stream #0:0: Audio: pcm_s16le ([1][0][0][0] / 0x0001), 48000 Hz, 5.1(side), s16, 1536 kb/s\n";
        let i = interpretar_ffmpeg_i(t).unwrap();
        assert_eq!(i.duration_ms, 60_500);
        assert!(i.video.is_none());
        assert_eq!(i.audio.unwrap().channels, 6);
    }

    #[test]
    fn rf_edt_10_interpreta_json_do_ffprobe() {
        let j = r#"{"streams":[
            {"codec_type":"video","codec_name":"mjpeg","width":300,"height":300,
             "avg_frame_rate":"0/0","r_frame_rate":"90000/1","disposition":{"attached_pic":1}},
            {"codec_type":"video","codec_name":"h264","width":640,"height":360,
             "avg_frame_rate":"0/0","r_frame_rate":"25/1","duration":"6.000000",
             "disposition":{"attached_pic":0}},
            {"codec_type":"audio","codec_name":"aac","sample_rate":"48000","channels":2}],
            "format":{"duration":"6.021333"}}"#;
        let i = interpretar_ffprobe(j, Path::new("x.mp4")).unwrap();
        assert_eq!(i.duration_ms, 6_021);
        let v = i.video.unwrap();
        assert_eq!(
            (v.width, v.fps_num, v.fps_den, v.codec.as_str()),
            (640, 25, 1, "h264")
        );
        assert_eq!(i.audio.unwrap().sample_rate, 48_000);
        assert!(interpretar_ffprobe("{lixo", Path::new("x.mp4")).is_err());
    }

    #[test]
    fn fracoes_de_fps() {
        assert_eq!(fps_racional(29.97), Some((30_000, 1001)));
        assert_eq!(fps_racional(23.98), Some((24_000, 1001)));
        assert_eq!(fps_racional(59.94), Some((60_000, 1001)));
        assert_eq!(fps_racional(25.0), Some((25, 1)));
        assert_eq!(fps_racional(12.5), Some((25, 2)));
        assert_eq!(racional("60/2"), Some((30, 1)));
        assert_eq!(racional("0/0"), None);
    }
}
