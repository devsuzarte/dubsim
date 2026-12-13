//! Núcleo de sessão (capacidade `session-core`, ADR-0004).
//!
//! Regras compartilhadas por single player, multiplayer local e LAN, sem I/O
//! (exceto o escritor de log), sem relógio do sistema e sem APIs de plataforma:
//!
//! - [`Envelope`]: protocolo versionado em JSON (RF-SES-07).
//! - [`Command`] → [`HostSession::handle`] → [`Event`] ou [`Rejection`]: host
//!   autoritativo (RF-SES-04), estados e transições (RF-SES-03), atribuição de
//!   personagens (RF-SES-05), entrega de takes no nível de sessão (RF-SES-08),
//!   consolidação (RF-SES-09) e saída de participante (RF-SES-11).
//! - [`ReplicaSession`]: participante que só aplica eventos e converge para o host.
//! - [`HostSession::single_player`] / [`new_single_player`]: single player como
//!   sessão de um participante que é o host (RF-SES-01, RF-SES-02).
//! - [`EventLog`]: registro JSON Lines com tempo fornecido pelo chamador (RF-SES-12).
//!
//! Itens marcados como CONTRATO estão descritos em `docs/dev/contratos-fase0.md`.

mod command;
mod event;
mod host;
mod log;
mod protocol;
mod rejection;
mod replica;
mod state;

use std::collections::{BTreeMap, BTreeSet};

use dubsim_domain::{CharacterId, Ms, ParticipantId, SceneId, Script, SessionId};
use serde::{Deserialize, Serialize};

pub use command::Command;
pub use event::{
    ConsolidationReport, ConsolidationTrigger, DeliveredTake, Event, FilledLine, LeaveReason,
};
pub use host::{
    HostSession, SessionConfig, DEFAULT_MAX_PARTICIPANTS, LAN_MAX_PARTICIPANTS, MAX_AVATAR_CHARS,
    MAX_SPECTATORS,
};
pub use log::{read_log, EventLog, LogEntry, LogReadError, LogRecord};
pub use protocol::{
    check_protocol_version, CommandEnvelope, Envelope, EventEnvelope, ProtocolError,
};
pub use rejection::{Rejection, RejectionCode};
pub use replica::{ApplyOutcome, ReplicaError, ReplicaSession};

/// CONTRATO: versão do protocolo de sessão (RF-SES-07).
pub const PROTOCOL_VERSION: u32 = 1;

/// CONTRATO: estados da sessão (RF-SES-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Lobby,
    CharacterSelection,
    Recording,
    Consolidation,
    Review,
    Results,
    Closed,
}

impl SessionState {
    /// Nome estável (snake_case, igual ao JSON).
    pub fn as_str(self) -> &'static str {
        match self {
            SessionState::Lobby => "lobby",
            SessionState::CharacterSelection => "character_selection",
            SessionState::Recording => "recording",
            SessionState::Consolidation => "consolidation",
            SessionState::Review => "review",
            SessionState::Results => "results",
            SessionState::Closed => "closed",
        }
    }

    /// Nome em pt-BR para a interface e as mensagens.
    pub fn label_pt(self) -> &'static str {
        match self {
            SessionState::Lobby => "lobby",
            SessionState::CharacterSelection => "seleção de personagens",
            SessionState::Recording => "gravação",
            SessionState::Consolidation => "consolidação",
            SessionState::Review => "revisão",
            SessionState::Results => "resultados",
            SessionState::Closed => "encerrada",
        }
    }
}

/// CONTRATO: participante visto pela interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParticipantView {
    pub id: ParticipantId,
    pub name: String,
    /// Foto do jogador (imagem pequena em data URL), se ele tiver uma.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
}

impl ParticipantView {
    pub fn new(id: ParticipantId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            avatar: None,
        }
    }
}

/// CONTRATO: fotografia serializável do estado da sessão, enviada à interface.
/// Campos podem ser acrescentados; os existentes não mudam de nome nem de tipo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionView {
    pub session_id: SessionId,
    pub protocol_version: u32,
    pub scene: SceneId,
    pub state: SessionState,
    pub host: ParticipantId,
    /// Em ordem de entrada; o host é o primeiro.
    pub participants: Vec<ParticipantView>,
    /// Espectadores (RF-SES-15): assistem, não dublam e não contam para "todos prontos".
    #[serde(default)]
    pub spectators: Vec<ParticipantView>,
    /// personagem -> dono
    pub assignments: BTreeMap<CharacterId, ParticipantId>,
    /// Limite de participantes, host incluído (single player = 1).
    pub max_participants: u32,
    /// Personagens marcados pelo host como fora da sessão.
    pub excluded: BTreeSet<CharacterId>,
    /// Participantes que informaram ter terminado a gravação.
    pub finished: BTreeSet<ParticipantId>,
    /// Takes confirmados pelo host, em ordem de entrega (inclui os de quem saiu).
    pub takes: Vec<DeliveredTake>,
    /// Projeto consolidado, a partir do estado `consolidation`.
    pub consolidation: Option<ConsolidationReport>,
    /// Número de eventos aplicados (= `seq` do último evento).
    pub applied_events: u64,
    /// Quantas vezes a estreia foi tocada para todos; cada aumento = tocar do início.
    #[serde(default)]
    pub premiere_plays: u32,
    /// Participantes que pediram para ver a nota (revisão).
    #[serde(default)]
    pub ready_for_results: BTreeSet<ParticipantId>,
    /// Roteiro da cena da sala (personagens e falas), para escolher personagem antes
    /// de ter a cena baixada.
    pub script: Script,
    /// Quem já tem a cena (e quem está baixando). Sem entrada = tem a cena.
    #[serde(default)]
    pub scene_status: BTreeMap<ParticipantId, SceneStatus>,
    /// Cenas indicadas pelos participantes para o host escolher.
    #[serde(default)]
    pub suggestions: Vec<SceneSuggestion>,
    /// Participantes que caíram e ainda não voltaram (continuam na sala).
    #[serde(default)]
    pub offline: BTreeSet<ParticipantId>,
    /// Quem já tem a dublagem final neste PC (revisão).
    #[serde(default)]
    pub final_ready: BTreeSet<ParticipantId>,
    /// Quanto da dublagem final já chegou em cada PC (0 a 99; quem está em `final_ready`
    /// tem tudo).
    #[serde(default)]
    pub final_progress: BTreeMap<ParticipantId, u8>,
    /// Sala de espera: quem está pronto para assistir à dublagem final.
    #[serde(default)]
    pub ready_to_watch: BTreeSet<ParticipantId>,
}

impl SessionView {
    /// Dubladores: participantes com ao menos um personagem. Quem não tem personagem
    /// assiste (espectador), inclusive quem chega com a dublagem em andamento.
    pub fn dubbers(&self) -> Vec<&ParticipantView> {
        self.participants
            .iter()
            .filter(|p| self.assignments.values().any(|dono| dono == &p.id))
            .collect()
    }
}

/// CONTRATO: situação da cena da sala num participante.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneStatus {
    pub ready: bool,
    /// 0 a 100 enquanto baixa.
    pub progress: u8,
}

/// CONTRATO: cena indicada por um participante (RF-LAN-15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneSuggestion {
    pub by: ParticipantId,
    pub scene: SceneId,
    pub version: String,
    pub name: String,
    pub duration_ms: Ms,
    pub characters: u32,
    pub lines: u32,
}

/// CONTRATO: cria a sessão single player como sessão de um participante que é o host (RF-SES-02).
/// Os eventos iniciais ficam em [`HostSession::history`]; para recebê-los
/// diretamente use [`HostSession::single_player`].
pub fn new_single_player(
    session_id: SessionId,
    script: Script,
    player: ParticipantId,
    player_name: impl Into<String>,
) -> HostSession {
    HostSession::single_player(session_id, script, player, player_name).0
}
