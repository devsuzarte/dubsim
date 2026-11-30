//! Nota da cena, pontuação por participante e desafios (RF-SCO-03, RF-SCO-05,
//! RF-SCO-09).

use std::collections::BTreeMap;

use dubsim_domain::{Ms, ParticipantId};
use dubsim_project::StoredScore;
use serde::{Deserialize, Serialize};

use crate::rules::Rules;
use crate::take::TakeScore;

/// Nota e classificação de uma cena (CONTRATO).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneScore {
    /// Média das notas ponderada pela duração das falas, 0 a 100.
    pub total: u8,
    /// Classificação pelas faixas das regras ("S", "A", "B", "C" ou "D").
    pub grade: String,
}

/// Nota da cena: média das notas dos takes ativos ponderada pela duração de
/// cada fala; fala sem take (`None`) conta como zero (RF-SCO-03). Cena sem
/// duração total tem nota 0.
pub fn scene_score(lines: &[(Ms, Option<u8>)], rules: &Rules) -> SceneScore {
    let total_ms: u128 = lines.iter().map(|(d, _)| u128::from(*d)).sum();
    let weighted: u128 = lines
        .iter()
        .map(|(d, s)| u128::from(*d) * u128::from(s.unwrap_or(0).min(100)))
        .sum();
    // Arredondamento para o inteiro mais próximo, só com inteiros.
    let total = (weighted + total_ms / 2)
        .checked_div(total_ms)
        .map_or(0, |t| t.min(100) as u8);
    SceneScore {
        total,
        grade: rules.grade_for(total),
    }
}

/// Fala de uma cena multiplayer: quem a gravou, duração e nota do take ativo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoredLine {
    /// Participante dono do personagem da fala (`None` se ninguém).
    pub participant: Option<ParticipantId>,
    /// Duração da fala (ms).
    pub duration_ms: Ms,
    /// Nota do take ativo, `None` sem take.
    pub score: Option<u8>,
}

/// Resultado multiplayer: nota da equipe e de cada participante (RF-SCO-09).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiplayerScore {
    /// Nota da equipe: todas as falas da cena.
    pub team: SceneScore,
    /// Nota de cada participante, só pelas falas dos seus personagens.
    pub participants: BTreeMap<ParticipantId, SceneScore>,
}

/// Agrupa as falas por participante e calcula a nota de cada um (só pelas
/// suas falas) e a da equipe (todas as falas, inclusive as sem dono).
pub fn multiplayer_scores(lines: &[ScoredLine], rules: &Rules) -> MultiplayerScore {
    let all: Vec<(Ms, Option<u8>)> = lines.iter().map(|l| (l.duration_ms, l.score)).collect();
    let mut by_participant: BTreeMap<ParticipantId, Vec<(Ms, Option<u8>)>> = BTreeMap::new();
    for l in lines {
        if let Some(p) = &l.participant {
            by_participant
                .entry(p.clone())
                .or_default()
                .push((l.duration_ms, l.score));
        }
    }
    MultiplayerScore {
        team: scene_score(&all, rules),
        participants: by_participant
            .into_iter()
            .map(|(p, ls)| (p, scene_score(&ls, rules)))
            .collect(),
    }
}

/// Nota de uma fala usada nos desafios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineScore {
    /// Nota do take.
    pub total: u8,
    /// Sincronia do take.
    pub sync: u8,
}

impl From<&TakeScore> for LineScore {
    fn from(s: &TakeScore) -> Self {
        Self {
            total: s.total,
            sync: s.sync,
        }
    }
}

impl LineScore {
    /// A partir da nota guardada no projeto (componente "sync"; ausente = 0).
    pub fn from_stored(s: &StoredScore) -> Self {
        Self {
            total: s.total,
            sync: s.components.get("sync").copied().unwrap_or(0),
        }
    }
}

/// Uma fala da cena concluída.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineResultInput {
    /// Duração da fala (ms).
    pub duration_ms: Ms,
    /// Nota do take ativo, `None` sem take.
    pub score: Option<LineScore>,
}

/// Entrada para os desafios: as falas da cena concluída.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SceneResultInput {
    /// Falas, em qualquer ordem.
    pub lines: Vec<LineResultInput>,
}

impl SceneResultInput {
    /// Nota da cena (RF-SCO-03) destas falas.
    pub fn scene_score(&self, rules: &Rules) -> SceneScore {
        let ls: Vec<(Ms, Option<u8>)> = self
            .lines
            .iter()
            .map(|l| (l.duration_ms, l.score.map(|s| s.total)))
            .collect();
        scene_score(&ls, rules)
    }
}

/// Desafio e se foi cumprido (campos de `Desafio` em `tipos/estudio.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengeResult {
    /// Identificador estável.
    pub id: String,
    /// Nome mostrado ao jogador.
    pub nome: String,
    /// Verdadeiro se o critério foi cumprido.
    pub concluido: bool,
}

/// Identificador do desafio "todas as falas com sincronia mínima".
pub const CHALLENGE_SYNC: &str = "sincronia-afiada";
/// Identificador do desafio "nota mínima da cena".
pub const CHALLENGE_SCORE: &str = "nota-de-estudio";
/// Identificador do desafio "nenhuma fala sem take".
pub const CHALLENGE_COMPLETE: &str = "elenco-completo";

/// Os três desafios fixos da cena com as regras v1 (RF-SCO-05).
pub fn challenges(scene: &SceneResultInput) -> Vec<ChallengeResult> {
    challenges_with(scene, &Rules::v1())
}

/// Os três desafios fixos da cena com as regras dadas. Cena sem falas não
/// cumpre nenhum.
pub fn challenges_with(scene: &SceneResultInput, rules: &Rules) -> Vec<ChallengeResult> {
    let has_lines = !scene.lines.is_empty();
    let c = &rules.challenges;
    let all_sync = scene
        .lines
        .iter()
        .all(|l| l.score.is_some_and(|s| s.sync >= c.sync_min));
    let total = scene.scene_score(rules).total;
    let complete = scene.lines.iter().all(|l| l.score.is_some());
    vec![
        ChallengeResult {
            id: CHALLENGE_SYNC.into(),
            nome: format!("Todas as falas com sincronia de pelo menos {}", c.sync_min),
            concluido: has_lines && all_sync,
        },
        ChallengeResult {
            id: CHALLENGE_SCORE.into(),
            nome: format!("Nota da cena de pelo menos {}", c.scene_min),
            concluido: has_lines && total >= c.scene_min,
        },
        ChallengeResult {
            id: CHALLENGE_COMPLETE.into(),
            nome: "Nenhuma fala sem take".into(),
            concluido: has_lines && complete,
        },
    ]
}
