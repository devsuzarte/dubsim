//! Áudio: mixagem da timeline, WAV, motor de reprodução e gravação com relógio mestre
//! (RF-DUB-04 a 08, RF-AUD-*). Contrato público: `docs/dev/contratos-mvp.md` §3.3.
//!
//! Organização (a lógica testável fica separada do backend `cpal`):
//! - [`wav`]: leitura (PCM 8/16/24/32 inteiro e float 32) e escrita (PCM 24 bits) de WAV;
//!   [`wav::WavRecorder`] grava de forma incremental e durável (RF-DUB-08).
//! - [`loader`]: [`SourceLoader`] e [`FolderLoader`] (arquivos da pasta do projeto, com cache).
//! - [`render`](mod@render): [`render()`] executa um [`MixPlan`] (de `dubsim-project`) e
//!   [`peaks`] gera a forma de onda.
//! - [`reamostragem`]: reamostragem linear (em lote e em fluxo).
//! - [`relogio`], [`transporte`], [`gravacao`], [`dispositivos`]: núcleo do motor, puro
//!   e testável sem placa de som.
//! - [`engine`]: [`AudioEngine`], o motor com `cpal` (WASAPI no Windows, ALSA no Linux).

pub mod dispositivos;
pub mod engine;
pub mod gravacao;
pub mod loader;
pub mod reamostragem;
pub mod relogio;
pub mod render;
pub mod transporte;
pub mod wav;

use std::path::PathBuf;

pub use dispositivos::{Device, Devices};
pub use dubsim_domain::{Ms, ParticipantId};
pub use dubsim_project::SourceId;
pub use dubsim_project::{MixItem, MixPlan};
pub use engine::{AudioEngine, EngineEvent, RecordedTake, VirtualInput};
pub use loader::{FolderLoader, SourceLoader};
pub use render::{peaks, render, TRANSICAO_MS};
pub use wav::{read_wav, write_wav, WavRecorder};

/// Taxa de amostragem interna do projeto: fontes, mix e takes (RF-PRJ-04).
pub const TAXA_PROJETO: u32 = 48_000;

/// Áudio decodificado em `f32` intercalado (−1,0 a 1,0).
#[derive(Debug, Clone, PartialEq)]
pub struct Audio {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl Audio {
    /// Número de quadros (uma amostra por canal).
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1) as usize
    }

    /// Duração em milissegundos (arredondada para baixo).
    pub fn duration_ms(&self) -> Ms {
        if self.sample_rate == 0 {
            return 0;
        }
        self.frames() as u64 * 1000 / self.sample_rate as u64
    }
}

/// Erros do áudio. As mensagens estão prontas para a interface (PT-BR).
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("erro de arquivo: {0}")]
    Io(#[from] std::io::Error),
    #[error("não foi possível ler o WAV {arquivo}: {detalhe}")]
    Wav { arquivo: PathBuf, detalhe: String },
    #[error("o arquivo de áudio '{0}' não está no projeto")]
    FonteDesconhecida(SourceId),
    #[error("formato de áudio não suportado: {0}")]
    FormatoNaoSuportado(String),
    #[error("dispositivo de áudio não encontrado: {0}. Ele pode ter sido desconectado")]
    DispositivoNaoEncontrado(String),
    #[error("problema no dispositivo de áudio: {0}")]
    Dispositivo(String),
    #[error("nenhum microfone escolhido para o participante {0}")]
    SemEntrada(ParticipantId),
    #[error("o microfone do participante {0} foi desconectado; escolha outro")]
    EntradaDesconectada(ParticipantId),
    #[error("o participante {0} já está gravando")]
    JaGravando(ParticipantId),
    #[error("o participante {0} não está gravando")]
    NaoGravando(ParticipantId),
    #[error("não é possível trocar o microfone do participante {0} durante a gravação")]
    TrocaDuranteGravacao(ParticipantId),
    #[error("o motor de áudio não respondeu ({0})")]
    MotorIndisponivel(String),
}
