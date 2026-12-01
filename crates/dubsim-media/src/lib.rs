//! Adaptador FFmpeg (processo separado): inspecionar MP4, extrair áudio, exportar MP4
//! (RF-EDT-10, RF-PRJ-06, RF-PRJ-07). Contrato público: `docs/dev/contratos-mvp.md` §3.4.
//!
//! O FFmpeg é um executável externo (no app, o *sidecar* LGPL do Tauri; ADR-0011 §6): nada
//! do FFmpeg é ligado ao programa. Saídas são escritas num arquivo temporário ao lado do
//! destino (`<destino>.parcial`) e renomeadas no fim; cancelar mata o processo e apaga o
//! temporário, sem deixar nada no destino.
//!
//! O único código específico de plataforma é `CREATE_NO_WINDOW` no Windows, para o
//! processo filho não abrir uma janela de console.

mod localizar;
mod processo;
mod sonda;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use dubsim_domain::Ms;
use serde::{Deserialize, Serialize};

pub use localizar::{NOME_SIDECAR_WINDOWS, VARIAVEL_FFMPEG};

/// Taxa e canais do WAV extraído (RF-PRJ-04).
pub const TAXA_EXTRACAO: u32 = 48_000;
pub const CANAIS_EXTRACAO: u16 = 2;

/// Informações de um arquivo de mídia (CONTRATO §3.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaInfo {
    pub duration_ms: Ms,
    pub video: Option<VideoInfo>,
    pub audio: Option<AudioInfo>,
}

/// Primeira faixa de vídeo (capas embutidas são ignoradas).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub codec: String,
}

/// Primeira faixa de áudio. `channels` é 0 quando o FFmpeg não informa um layout conhecido.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioInfo {
    pub sample_rate: u32,
    pub channels: u16,
}

/// Erros de mídia. As mensagens estão prontas para a interface (PT-BR).
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error(
        "FFmpeg não encontrado. Reinstale o Simulador de Dublagem ou defina a variável \
         DUBSIM_FFMPEG com o caminho do ffmpeg"
    )]
    FfmpegNaoEncontrado,
    #[error("a variável DUBSIM_FFMPEG aponta para {0}, que não existe")]
    VariavelInvalida(PathBuf),
    #[error("não foi possível executar o FFmpeg ({programa}): {erro}")]
    Executar {
        programa: PathBuf,
        erro: std::io::Error,
    },
    #[error("arquivo não encontrado: {0}")]
    ArquivoNaoEncontrado(PathBuf),
    #[error("o FFmpeg não reconheceu {arquivo} como vídeo ou áudio: {detalhe}")]
    ArquivoInvalido { arquivo: PathBuf, detalhe: String },
    #[error("o arquivo {0} não tem faixa de vídeo")]
    SemVideo(PathBuf),
    #[error("o arquivo {0} não tem faixa de áudio")]
    SemAudio(PathBuf),
    #[error("o FFmpeg terminou com erro ({codigo}): {detalhe}")]
    Falhou { codigo: String, detalhe: String },
    #[error("operação cancelada")]
    Cancelado,
    #[error("erro de arquivo: {0}")]
    Io(#[from] std::io::Error),
}

/// Executável do FFmpeg (e do ffprobe, se houver ao lado dele).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ffmpeg {
    ffmpeg: PathBuf,
    ffprobe: Option<PathBuf>,
}

impl Ffmpeg {
    /// Procura o FFmpeg, nesta ordem: variável `DUBSIM_FFMPEG`; ao lado do executável do
    /// programa (`ffmpeg.exe` ou `ffmpeg-x86_64-pc-windows-msvc.exe`; `ffmpeg` fora do
    /// Windows); `PATH`. O ffprobe é procurado ao lado do ffmpeg encontrado.
    pub fn locate() -> Result<Self, MediaError> {
        let var = std::env::var_os(VARIAVEL_FFMPEG);
        let dir_exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let path: Option<OsString> = std::env::var_os("PATH");
        let ffmpeg = localizar::localizar_em(var, dir_exe.as_deref(), path)?;
        Ok(Self::from_path(ffmpeg))
    }

    /// Usa este ffmpeg; o ffprobe é procurado ao lado dele.
    pub fn from_path(ffmpeg: impl Into<PathBuf>) -> Self {
        let ffmpeg = ffmpeg.into();
        let ffprobe = localizar::ffprobe_ao_lado(&ffmpeg);
        Self { ffmpeg, ffprobe }
    }

    /// Caminhos explícitos (`ffprobe: None` = inspecionar pela saída de `ffmpeg -i`).
    pub fn with_paths(ffmpeg: impl Into<PathBuf>, ffprobe: Option<PathBuf>) -> Self {
        Self {
            ffmpeg: ffmpeg.into(),
            ffprobe,
        }
    }

    pub fn ffmpeg_path(&self) -> &Path {
        &self.ffmpeg
    }

    pub fn ffprobe_path(&self) -> Option<&Path> {
        self.ffprobe.as_deref()
    }

    /// Primeira linha de `ffmpeg -version`.
    pub fn version(&self) -> Result<String, MediaError> {
        let o = processo::comando(&self.ffmpeg)
            .args(["-hide_banner", "-version"])
            .output()
            .map_err(|erro| MediaError::Executar {
                programa: self.ffmpeg.clone(),
                erro,
            })?;
        Ok(String::from_utf8_lossy(&o.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string())
    }

    /// Inspeciona o arquivo. Usa o ffprobe (JSON) quando ele existe ao lado do ffmpeg;
    /// senão interpreta a saída de `ffmpeg -i` (duração em centésimos de segundo e fps
    /// decimal convertido em fração: 29,97 → 30000/1001).
    pub fn probe(&self, input: &Path) -> Result<MediaInfo, MediaError> {
        if !input.is_file() {
            return Err(MediaError::ArquivoNaoEncontrado(input.to_path_buf()));
        }
        match &self.ffprobe {
            Some(p) => sonda::com_ffprobe(p, input),
            None => sonda::com_ffmpeg(&self.ffmpeg, input),
        }
    }

    /// Extrai a primeira faixa de áudio para WAV PCM 16 bits, 48 kHz, estéreo.
    /// `progress` recebe 0 a 1; `cancel` em `true` mata o FFmpeg e devolve
    /// [`MediaError::Cancelado`] sem deixar arquivo em `out_wav`.
    pub fn extract_audio(
        &self,
        input: &Path,
        out_wav: &Path,
        progress: &dyn Fn(f32),
        cancel: &AtomicBool,
    ) -> Result<(), MediaError> {
        let info = self.probe(input)?;
        if info.audio.is_none() {
            return Err(MediaError::SemAudio(input.to_path_buf()));
        }
        let temp = processo::caminho_parcial(out_wav);
        let mut args: Vec<OsString> = vec![
            "-hide_banner".into(),
            "-nostdin".into(),
            "-y".into(),
            "-loglevel".into(),
            "error".into(),
            "-i".into(),
            input.into(),
        ];
        args.extend(
            [
                "-map",
                "0:a:0",
                "-vn",
                "-sn",
                "-dn",
                "-ac",
                "2",
                "-ar",
                "48000",
                "-c:a",
                "pcm_s16le",
                "-f",
                "wav",
                "-progress",
                "pipe:1",
                "-nostats",
            ]
            .map(OsString::from),
        );
        args.push(temp.clone().into());
        processo::executar(
            &self.ffmpeg,
            &args,
            info.duration_ms,
            &temp,
            out_wav,
            progress,
            cancel,
        )
    }

    /// Exporta o MP4: copia o vídeo de `video` sem recodificar (`-c:v copy`) e codifica
    /// `audio_wav` em AAC 192 kb/s (codificador nativo do FFmpeg). Temporário + rename;
    /// cancelamento como em [`Self::extract_audio`].
    pub fn export_mp4(
        &self,
        video: &Path,
        audio_wav: &Path,
        out: &Path,
        progress: &dyn Fn(f32),
        cancel: &AtomicBool,
    ) -> Result<(), MediaError> {
        let info = self.probe(video)?;
        if info.video.is_none() {
            return Err(MediaError::SemVideo(video.to_path_buf()));
        }
        if !audio_wav.is_file() {
            return Err(MediaError::ArquivoNaoEncontrado(audio_wav.to_path_buf()));
        }
        let temp = processo::caminho_parcial(out);
        let mut args: Vec<OsString> = vec![
            "-hide_banner".into(),
            "-nostdin".into(),
            "-y".into(),
            "-loglevel".into(),
            "error".into(),
            "-i".into(),
            video.into(),
            "-i".into(),
            audio_wav.into(),
        ];
        args.extend(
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
            .map(OsString::from),
        );
        args.push(temp.clone().into());
        processo::executar(
            &self.ffmpeg,
            &args,
            info.duration_ms,
            &temp,
            out,
            progress,
            cancel,
        )
    }

    /// Capa: grava o quadro do vídeo em `at_ms` (0 = primeiro) como JPEG de até 640 px de
    /// largura. Temporário + rename.
    pub fn frame_jpeg(&self, input: &Path, at_ms: Ms, out: &Path) -> Result<(), MediaError> {
        if !input.is_file() {
            return Err(MediaError::ArquivoNaoEncontrado(input.to_path_buf()));
        }
        let temp = processo::caminho_parcial(out).with_extension("parcial.jpg");
        let ss = format!("{:.3}", at_ms as f64 / 1000.0);
        let args: Vec<OsString> = vec![
            "-hide_banner".into(),
            "-nostdin".into(),
            "-y".into(),
            "-loglevel".into(),
            "error".into(),
            "-ss".into(),
            ss.into(),
            "-i".into(),
            input.into(),
            "-frames:v".into(),
            "1".into(),
            "-vf".into(),
            "scale='min(640,iw)':-2".into(),
            "-q:v".into(),
            "3".into(),
            temp.clone().into(),
        ];
        self.rodar_simples(&args)?;
        std::fs::rename(&temp, out)?;
        Ok(())
    }

    /// Foto do perfil: gira em quartos de volta (`quartos`, sentido horário), recorta o
    /// quadrado `recorte` (em pixels da imagem já girada) e reduz para `lado` × `lado`.
    /// GIF continua animado (paleta própria); outros formatos viram PNG.
    pub fn crop_image(
        &self,
        input: &Path,
        out: &Path,
        recorte: Recorte,
        quartos: u8,
        lado: u32,
    ) -> Result<(), MediaError> {
        if !input.is_file() {
            return Err(MediaError::ArquivoNaoEncontrado(input.to_path_buf()));
        }
        let gif = out
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("gif"));
        let giro = match quartos % 4 {
            1 => "transpose=1,",
            2 => "transpose=1,transpose=1,",
            3 => "transpose=2,",
            _ => "",
        };
        let base = format!(
            "{giro}crop={}:{}:{}:{},scale={lado}:{lado}:flags=lanczos",
            recorte.w.max(1),
            recorte.h.max(1),
            recorte.x,
            recorte.y
        );
        let filtro = if gif {
            format!("{base},split[a][b];[a]palettegen=reserve_transparent=1[p];[b][p]paletteuse")
        } else {
            base
        };
        let ext = if gif { "gif" } else { "png" };
        let temp = out.with_extension(format!("parcial.{ext}"));
        let mut args: Vec<OsString> = vec![
            "-hide_banner".into(),
            "-nostdin".into(),
            "-y".into(),
            "-loglevel".into(),
            "error".into(),
            "-i".into(),
            input.into(),
            "-vf".into(),
            filtro.into(),
        ];
        if gif {
            args.extend(["-loop".into(), "0".into()]);
        } else {
            args.extend(["-frames:v".into(), "1".into()]);
        }
        args.push(temp.clone().into());
        self.rodar_simples(&args)?;
        std::fs::rename(&temp, out)?;
        Ok(())
    }

    fn rodar_simples(&self, args: &[OsString]) -> Result<(), MediaError> {
        let o = processo::comando(&self.ffmpeg)
            .args(args)
            .output()
            .map_err(|erro| MediaError::Executar {
                programa: self.ffmpeg.clone(),
                erro,
            })?;
        if o.status.success() {
            Ok(())
        } else {
            Err(MediaError::Falhou {
                codigo: o.status.to_string(),
                detalhe: String::from_utf8_lossy(&o.stderr).trim().to_string(),
            })
        }
    }
}

/// Recorte em pixels (origem no canto superior esquerdo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recorte {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}
