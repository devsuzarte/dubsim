//! Domínio do Simulador de Dublagem: tipos puros, sem I/O e sem APIs de plataforma.
//!
//! - Identificadores (`SceneId`, `CharacterId`, `LineId`, `TakeId`,
//!   `ParticipantId`, `SessionId`) e tempo em milissegundos (`Ms`).
//! - Roteiro da cena (`Script`, `Character`, `Line`).
//! - Validação básica de roteiro, base de RF-DUB-02 (`validate_script`,
//!   `ScriptError`).
//!
//! Contrato público estável para as outras crates está descrito em
//! `docs/dev/contratos-fase0.md`. Não renomeie nem remova itens marcados como
//! CONTRATO sem atualizar esse documento.

mod validation;

pub use validation::{format_ms, validate_script, ScriptError};

use serde::{Deserialize, Serialize};

/// Tempo em milissegundos desde o início da cena.
pub type Ms = u64;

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
id_type!(SceneId);
id_type!(CharacterId);
id_type!(LineId);
id_type!(TakeId);
id_type!(ParticipantId);
id_type!(SessionId);

/// CONTRATO: personagem da cena.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Character {
    pub id: CharacterId,
    pub name: String,
}

/// CONTRATO: fala do roteiro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub id: LineId,
    pub character: CharacterId,
    pub start_ms: Ms,
    pub end_ms: Ms,
    pub text: String,
}

/// CONTRATO: roteiro de uma cena (parte `scene.json` do pacote, ADR-0011 §5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Script {
    pub scene: SceneId,
    /// Revisão do conteúdo da cena (mesmo `scene` depois de editada muda só isto).
    pub version: String,
    /// Nome da cena, para mostrar na sala antes de ter a cena baixada.
    #[serde(default)]
    pub name: String,
    pub duration_ms: Ms,
    pub characters: Vec<Character>,
    pub lines: Vec<Line>,
}

impl Script {
    /// Valida o roteiro (RF-DUB-02); atalho para [`validate_script`].
    pub fn validate(&self) -> Result<(), Vec<ScriptError>> {
        validate_script(self)
    }

    /// Personagem pelo identificador.
    pub fn character(&self, id: &CharacterId) -> Option<&Character> {
        self.characters.iter().find(|c| &c.id == id)
    }

    /// Fala pelo identificador.
    pub fn line(&self, id: &LineId) -> Option<&Line> {
        self.lines.iter().find(|l| &l.id == id)
    }

    /// CONTRATO: cena de teste própria usada pelo Hub mínimo e pelos testes (Fase 0).
    pub fn demo() -> Self {
        let c = |id: &str, name: &str| Character {
            id: CharacterId::new(id),
            name: name.into(),
        };
        let l = |id: &str, ch: &str, s: Ms, e: Ms, t: &str| Line {
            id: LineId::new(id),
            character: CharacterId::new(ch),
            start_ms: s,
            end_ms: e,
            text: t.into(),
        };
        Script {
            scene: SceneId::new("demo-ponte"),
            version: "1".into(),
            name: String::new(),
            duration_ms: 30_000,
            characters: vec![c("capita", "Capitã"), c("piloto", "Piloto")],
            lines: vec![
                l(
                    "f1",
                    "capita",
                    2_000,
                    4_500,
                    "Não temos tempo. Liguem os motores!",
                ),
                l("f2", "piloto", 5_000, 6_500, "Sim, senhora."),
                l(
                    "f3",
                    "capita",
                    8_000,
                    11_000,
                    "Rumo ao norte, velocidade máxima.",
                ),
                l("f4", "piloto", 12_000, 14_000, "Segurem-se!"),
            ],
        }
    }
}
