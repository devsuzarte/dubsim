//! Eventos: fatos confirmados pelo host (RF-SES-04). Participantes aplicam
//! somente eventos; o host aplica os mesmos eventos ao próprio estado, o que
//! garante a convergência.

use dubsim_domain::{CharacterId, LineId, ParticipantId, Script, SessionId, TakeId};
use serde::{Deserialize, Serialize};

use crate::SessionState;

/// Take confirmado pelo host como recebido íntegro (RF-SES-08).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveredTake {
    pub line: LineId,
    pub take: TakeId,
    pub participant: ParticipantId,
    /// SHA-256 do arquivo, em hexadecimal minúsculo.
    pub sha256: String,
}

/// Motivo da saída de um participante.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaveReason {
    /// O próprio participante saiu.
    Left,
    /// O host removeu o participante.
    Kicked,
}

/// O que levou à consolidação (RF-SES-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsolidationTrigger {
    /// Todos os participantes informaram que terminaram.
    AllFinished,
    /// O host encerrou a gravação.
    HostEnded,
}

/// Fala com take entregue no projeto consolidado (take ativo = último entregue).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilledLine {
    pub line: LineId,
    pub character: CharacterId,
    pub take: TakeId,
    pub participant: ParticipantId,
    pub sha256: String,
}

/// Projeto consolidado no host (RF-SES-09). As listas seguem a ordem do roteiro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsolidationReport {
    pub trigger: ConsolidationTrigger,
    /// Falas com take ativo.
    pub filled: Vec<FilledLine>,
    /// Falas sem take entregue (ficam vazias).
    pub empty: Vec<LineId>,
    /// Falas de personagens marcados como fora da sessão e sem take.
    pub excluded: Vec<LineId>,
}

/// Evento emitido pelo host. Em JSON: `{"type": "character_assigned", ...}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// Primeiro evento de toda sessão: cria a sessão em `lobby` com o host
    /// como único participante. Leva o roteiro para a réplica ser autossuficiente.
    SessionCreated {
        session_id: SessionId,
        protocol_version: u32,
        script: Script,
        host: ParticipantId,
        host_name: String,
        max_participants: u32,
    },
    ParticipantJoined {
        participant: ParticipantId,
        name: String,
    },
    /// Espectador entrou (RF-SES-15).
    SpectatorJoined {
        participant: ParticipantId,
        name: String,
    },
    /// Alguém trocou de papel no lobby: passou a assistir (`spectator`) ou a dublar.
    RoleChanged {
        participant: ParticipantId,
        spectator: bool,
    },
    /// Espectador saiu ou foi removido.
    SpectatorLeft {
        participant: ParticipantId,
    },
    /// Saída de participante. Antes dele vêm os `CharacterReleased` dos seus
    /// personagens; takes entregues continuam na sessão (RF-SES-11).
    ParticipantLeft {
        participant: ParticipantId,
        reason: LeaveReason,
    },
    StateChanged {
        from: SessionState,
        to: SessionState,
    },
    CharacterAssigned {
        character: CharacterId,
        participant: ParticipantId,
    },
    CharacterReleased {
        character: CharacterId,
        participant: ParticipantId,
    },
    CharacterExcluded {
        character: CharacterId,
    },
    CharacterIncluded {
        character: CharacterId,
    },
    TakeDelivered {
        take: DeliveredTake,
    },
    ParticipantFinished {
        participant: ParticipantId,
    },
    /// Emitido entre `recording → consolidation` e `consolidation → review`.
    SessionConsolidated {
        report: ConsolidationReport,
    },
    /// Alguém tocou a estreia para todos; a interface toca a cena do início.
    PremierePlayed {
        participant: ParticipantId,
    },
    /// O participante pediu para ver a nota.
    ParticipantReadyForResults {
        participant: ParticipantId,
    },
    /// Situação da cena num participante.
    SceneStatusChanged {
        participant: ParticipantId,
        status: crate::SceneStatus,
    },
    /// O host trocou a cena: escolhas, gravações e pedidos zeram; quem não está em
    /// `ready` precisa ter a nova cena.
    SceneChanged {
        script: Script,
        ready: Vec<ParticipantId>,
    },
    /// Próxima rodada (resultados → escolha de personagens).
    RoundRestarted,
    /// Cena indicada por um participante.
    SceneSuggested {
        suggestion: crate::SceneSuggestion,
    },
    /// O participante caiu (`online: false`) ou voltou.
    PresenceChanged {
        participant: ParticipantId,
        online: bool,
    },
    /// O participante já tem a dublagem final.
    FinalReady {
        participant: ParticipantId,
    },
    /// Quanto da dublagem final já chegou no PC do participante (0 a 99).
    FinalProgressChanged {
        participant: ParticipantId,
        progress: u8,
    },
    /// O participante está pronto para assistir (sala de espera).
    ParticipantReadyToWatch {
        participant: ParticipantId,
    },
    /// Foto do participante (data URL) ou sem foto.
    AvatarChanged {
        participant: ParticipantId,
        avatar: Option<String>,
    },
}

impl Event {
    /// Nome estável (snake_case, igual ao campo `type` do JSON).
    pub fn name(&self) -> &'static str {
        match self {
            Event::SessionCreated { .. } => "session_created",
            Event::ParticipantJoined { .. } => "participant_joined",
            Event::ParticipantLeft { .. } => "participant_left",
            Event::SpectatorJoined { .. } => "spectator_joined",
            Event::SpectatorLeft { .. } => "spectator_left",
            Event::RoleChanged { .. } => "role_changed",
            Event::StateChanged { .. } => "state_changed",
            Event::CharacterAssigned { .. } => "character_assigned",
            Event::CharacterReleased { .. } => "character_released",
            Event::CharacterExcluded { .. } => "character_excluded",
            Event::CharacterIncluded { .. } => "character_included",
            Event::TakeDelivered { .. } => "take_delivered",
            Event::ParticipantFinished { .. } => "participant_finished",
            Event::SessionConsolidated { .. } => "session_consolidated",
            Event::PremierePlayed { .. } => "premiere_played",
            Event::ParticipantReadyForResults { .. } => "participant_ready_for_results",
            Event::SceneStatusChanged { .. } => "scene_status_changed",
            Event::SceneChanged { .. } => "scene_changed",
            Event::RoundRestarted => "round_restarted",
            Event::SceneSuggested { .. } => "scene_suggested",
            Event::PresenceChanged { .. } => "presence_changed",
            Event::FinalReady { .. } => "final_ready",
            Event::FinalProgressChanged { .. } => "final_progress_changed",
            Event::ParticipantReadyToWatch { .. } => "participant_ready_to_watch",
            Event::AvatarChanged { .. } => "avatar_changed",
        }
    }
}
