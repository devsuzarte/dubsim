//! CONTRATO: modelo do projeto de dublagem (formato salvo e enviado à interface).
//!
//! Os nomes dos campos são o JSON do arquivo `projeto.json` e o que a interface recebe
//! (espelho em `apps/desktop/src/tipos/projeto.ts`). Não renomeie nem remova campos sem
//! atualizar `docs/dev/contratos-mvp.md`, o espelho TypeScript e `FORMAT_VERSION`.

use std::collections::BTreeMap;

use dubsim_domain::{Character, CharacterId, Line, LineId, Ms, ParticipantId, TakeId};
use dubsim_effects::CadeiaConfig;
use serde::{Deserialize, Serialize};

/// Versão do formato do arquivo de projeto (RF-PRJ-05).
pub const FORMAT_VERSION: u32 = 1;

macro_rules! id_type {
    ($name:ident) => {
        /// CONTRATO: identificador textual.
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);
        impl $name {
            pub fn new(s: impl Into<String>) -> Self {
                Self(s.into())
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}
id_type!(ProjectId);
id_type!(LayerId);
id_type!(ClipId);
id_type!(SourceId);

/// CONTRATO: projeto de dublagem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format_version: u32,
    pub id: ProjectId,
    pub name: String,
    /// Duração da cena (a do vídeo, quando há vídeo).
    pub duration_ms: Ms,
    /// Vídeo principal, sempre na camada de cima (RF-EDT-01). Não é cortado no MVP.
    pub video: Option<VideoRef>,
    /// Arquivos de áudio do projeto (WAV PCM na pasta do projeto, RF-PRJ-04).
    pub sources: Vec<MediaSource>,
    /// Camadas de áudio, na ordem de exibição (de cima para baixo).
    pub layers: Vec<AudioLayer>,
    pub characters: Vec<Character>,
    /// Falas marcadas na timeline (RF-EDT-14), ordenadas por início.
    pub lines: Vec<Line>,
    /// Takes gravados. Nunca apagados do disco pelo editor (CLAUDE.md, regra 5).
    pub takes: Vec<Take>,
    /// Take ativo por fala (RF-DUB-07).
    pub active_takes: BTreeMap<LineId, TakeId>,
    /// Efeitos de voz da faixa F do personagem (pedido de 02/12/2026): valem para as
    /// gravações de todas as falas dele. Configuração, nunca altera o take (regra 5).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub character_effects: BTreeMap<CharacterId, CadeiaConfig>,
    /// Efeitos de voz de uma fala só (somados aos do personagem).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub line_effects: BTreeMap<LineId, CadeiaConfig>,
}

/// CONTRATO: referência ao vídeo principal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoRef {
    /// Caminho relativo à pasta do projeto.
    pub file: String,
    pub duration_ms: Ms,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
}

/// CONTRATO: arquivo de áudio usado por clipes e takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaSource {
    pub id: SourceId,
    /// Caminho relativo à pasta do projeto.
    pub file: String,
    pub duration_ms: Ms,
    pub sample_rate: u32,
    pub channels: u16,
}

/// CONTRATO: papel da camada de áudio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LayerKind {
    /// Áudio original extraído do MP4 (antes de separar).
    Original,
    /// Voz original de um personagem: guia; fica muda no take desse personagem.
    Character { character: CharacterId },
    /// Música e efeitos (fundo), sempre tocada no take.
    Background,
}

/// CONTRATO: camada de áudio (RF-EDT-12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioLayer {
    pub id: LayerId,
    pub name: String,
    pub kind: LayerKind,
    pub volume_db: f32,
    pub muted: bool,
    pub solo: bool,
    /// Efeitos da camada (RF-FX-01); configuração, nunca destrutivos.
    pub effects: CadeiaConfig,
    /// Clipes sem sobreposição, ordenados por `start_ms`.
    pub clips: Vec<Clip>,
}

/// CONTRATO: trecho de um arquivo posicionado na timeline (RF-EDT-05, RF-EDT-11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub source: SourceId,
    /// Ponto do arquivo onde o clipe começa (aparo não destrutivo).
    pub source_in_ms: Ms,
    /// Posição na timeline.
    pub start_ms: Ms,
    pub duration_ms: Ms,
    pub gain_db: f32,
    /// Obsoleto (30/11/2026, desfeito em 01/12/2026): ligava o clipe a uma fala. Fica
    /// só para abrir projetos salvos nesse intervalo; nada mais usa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<LineId>,
}

/// CONTRATO: take gravado para uma fala.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Take {
    pub id: TakeId,
    pub line: LineId,
    pub participant: ParticipantId,
    pub source: SourceId,
    /// Posição na timeline (início do arquivo, já com a latência compensada).
    pub start_ms: Ms,
    /// Aparo não destrutivo (RF-EDT-05).
    pub trim_in_ms: Ms,
    pub duration_ms: Ms,
    pub gain_db: f32,
    /// Efeitos do take (RF-FX-02).
    pub effects: CadeiaConfig,
    /// Nota guardada quando o take foi pontuado (RF-SCO-04).
    pub score: Option<StoredScore>,
}

/// CONTRATO: nota guardada no projeto; o cálculo fica em `dubsim-scoring`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredScore {
    pub total: u8,
    pub rules_version: u32,
    /// Componentes nomeados ("sync", "coverage", "technical"), 0 a 100.
    pub components: BTreeMap<String, u8>,
    /// Dica principal em português (RF-SCO-02).
    pub hint: String,
}
