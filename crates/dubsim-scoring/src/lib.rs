//! Pontuação por análise de sinal, regras versionadas, perfis e progressão
//! (RF-SCO-*, ADR-0008).
//!
//! Crate puro e determinístico: recebe amostras já decodificadas (não abre
//! arquivos de áudio nem dispositivos) e não usa APIs exclusivas do Windows.
//! O único I/O é o arquivo de perfis de [`ProfileStore`].
//!
//! - [`Rules`]: pesos, limites, faixas S/A/B/C/D e curva de níveis, com versão.
//! - [`score_take`] / [`analyze_take`]: nota do take (sincronia, cobertura,
//!   técnica) e dica principal em português (RF-SCO-01, 02).
//! - [`scene_score`] e [`multiplayer_scores`]: nota da cena ponderada pela
//!   duração e nota por participante (RF-SCO-03, 09).
//! - [`challenges`]: três desafios fixos por cena (RF-SCO-05).
//! - [`ProfileStore`]: perfis locais, XP, níveis, medalhas e histórico
//!   (RF-SCO-06 a 08).
//!
//! ```
//! use dubsim_scoring::{score_take, Rules, TakeWindow};
//!
//! let sr = 48_000;
//! // 1 s de silêncio, 2 s de tom (a "voz"), 1 s de silêncio.
//! let mut audio = vec![0.0f32; sr as usize * 4];
//! for (i, x) in audio.iter_mut().enumerate().skip(sr as usize).take(2 * sr as usize) {
//!     *x = 0.3 * (i as f32 * 2.0 * std::f32::consts::PI * 220.0 / sr as f32).sin();
//! }
//! let w = TakeWindow { line_start_ms: 1000, line_end_ms: 3000 };
//! let nota = score_take(&audio, sr, w, &Rules::v1());
//! assert!(nota.voice_detected);
//! assert_eq!(nota.sync, 100);
//! assert_eq!(nota.rules_version, 1);
//! ```

#![warn(missing_docs)]

mod error;
mod profile;
mod rules;
mod scene;
mod take;

pub use error::ScoringError;
pub use profile::{
    xp_for_result, HistoryEntry, Profile, ProfileStore, ResultEntry, XpGain, MAX_NAME_CHARS,
    MEDAL_FIRST_SCENE, MEDAL_GRADE_S, MEDAL_LEVEL_5, MEDAL_TEN_SCENES, PROFILES_FILE,
    PROFILES_FORMAT_VERSION,
};
pub use rules::{
    ChallengeRules, CoverageRules, GradeBand, ProgressionRules, Rules, SyncRules, TechnicalRules,
    VoiceRules, Weights,
};
pub use scene::{
    challenges, challenges_with, multiplayer_scores, scene_score, ChallengeResult, LineResultInput,
    LineScore, MultiplayerScore, SceneResultInput, SceneScore, ScoredLine, CHALLENGE_COMPLETE,
    CHALLENGE_SCORE, CHALLENGE_SYNC,
};
pub use take::{
    analyze_take, score_take, TakeAnalysis, TakeMeasurements, TakeScore, TakeWindow,
    HINT_EXCELLENT, HINT_NO_VOICE,
};
