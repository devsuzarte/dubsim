//! Projeto de dublagem: modelo em camadas, edições desfazíveis, validação e
//! persistência (RF-EDT-*, RF-PRJ-*, RF-DUB-11). Sem I/O de áudio e sem APIs de
//! plataforma: passa em `cargo test` no Linux (CLAUDE.md, regra 4).
//!
//! Contrato público: `docs/dev/contratos-mvp.md`.
//!
//! - [`model`] e [`edit`]: tipos do CONTRATO (formato salvo e edições da interface).
//! - [`editor`]: [`Editor`] aplica edições com as regras da timeline e desfazer/refazer.
//! - [`project`]: `Project::from_import`, `to_script` e `validate`.
//! - [`mix`]: `Project::mix_plan`, quem toca, quando e com que ganho/efeitos.
//! - [`persist`]: `save`, `load`, `save_autosave` e `recover`.

pub mod edit;
pub mod editor;
mod ids;
pub mod mix;
pub mod model;
pub mod persist;
pub mod project;

pub use edit::Edit;
pub use editor::{EditError, Editor, UNDO_LIMIT};
pub use mix::{MixItem, MixPlan, MixPurpose, MUTE_MARGIN_MS};
pub use model::*;
pub use persist::{load, recover, save, save_autosave, PersistError, AUTOSAVE_FILE, PROJECT_FILE};
pub use project::{ProjectError, ORIGINAL_LAYER_NAME};
