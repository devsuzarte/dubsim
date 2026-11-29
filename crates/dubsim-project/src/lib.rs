//! Projeto de dublagem: modelo em camadas, edições desfazíveis, validação e
//! persistência (RF-EDT-*, RF-PRJ-*, RF-DUB-11). Sem I/O de áudio e sem APIs de
//! plataforma: passa em `cargo test` no Linux (CLAUDE.md, regra 4).
//!
//! Contrato público: `docs/dev/contratos-mvp.md`.

pub mod edit;
pub mod model;

pub use edit::Edit;
pub use model::*;
