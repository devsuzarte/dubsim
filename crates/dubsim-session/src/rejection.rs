//! Recusa de comando pelo host: código estável (snake_case) e mensagem em pt-BR.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Código estável de recusa. Em JSON é a string snake_case (por exemplo
/// `"invalid_state"`); a interface pode traduzir ou exibir a mensagem pronta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectionCode {
    /// Comando não permitido no estado atual (RF-SES-03).
    InvalidState,
    /// Comando exclusivo do host enviado por outro participante.
    NotHost,
    /// Remetente (ou alvo) não é participante da sessão.
    UnknownParticipant,
    /// `Join` de quem já está na sessão.
    AlreadyJoined,
    /// `Join` em que o remetente não é o participante informado.
    IdentityMismatch,
    /// Nome de participante vazio.
    InvalidName,
    /// Foto inválida ou grande demais.
    InvalidAvatar,
    /// Sessão no limite de participantes.
    SessionFull,
    /// Versão de protocolo diferente da do host (RF-SES-07).
    IncompatibleVersion,
    /// Mensagem de outra sessão.
    WrongSession,
    /// Mensagem que não pôde ser decodificada.
    MalformedMessage,
    /// O host não sai da sessão; ele encerra (`Close`).
    HostCannotLeave,
    /// O host não pode ser removido.
    CannotKickHost,
    /// Personagem que não existe na cena.
    UnknownCharacter,
    /// Personagem já tem dono (RF-SES-05).
    CharacterTaken,
    /// Personagem marcado como fora da sessão.
    CharacterExcluded,
    /// Personagem não está marcado como fora da sessão.
    CharacterNotExcluded,
    /// Personagem sem dono.
    CharacterNotAssigned,
    /// O participante já é dono do personagem.
    AlreadyOwner,
    /// O participante não é dono do personagem.
    NotCharacterOwner,
    /// Há personagem sem dono e não excluído (RF-SES-05).
    NotAllAssigned,
    /// Nenhum personagem atribuído (todos excluídos).
    NoCharacterAssigned,
    /// Fala que não existe na cena.
    UnknownLine,
    /// Hash SHA-256 que não tem 64 dígitos hexadecimais.
    InvalidSha256,
    /// Take já registrado como entregue.
    DuplicateTake,
    /// Participante já informou que terminou a gravação.
    AlreadyFinished,
    /// Participante já pediu para ver o resultado.
    AlreadyReady,
    /// Alguém ainda não tem a cena da sala.
    SceneNotReady,
    /// Roteiro da nova cena inválido.
    InvalidScript,
    /// A cena indicada já é a da sala.
    AlreadyCurrentScene,
    /// Espectador só assiste (e sai).
    SpectatorOnly,
    /// O host da sala sempre dubla (pode ficar sem personagem).
    HostMustDub,
}

impl RejectionCode {
    /// Código como string snake_case (igual ao JSON).
    pub fn as_str(self) -> &'static str {
        match self {
            RejectionCode::InvalidState => "invalid_state",
            RejectionCode::NotHost => "not_host",
            RejectionCode::UnknownParticipant => "unknown_participant",
            RejectionCode::AlreadyJoined => "already_joined",
            RejectionCode::IdentityMismatch => "identity_mismatch",
            RejectionCode::InvalidName => "invalid_name",
            RejectionCode::InvalidAvatar => "invalid_avatar",
            RejectionCode::SessionFull => "session_full",
            RejectionCode::IncompatibleVersion => "incompatible_version",
            RejectionCode::WrongSession => "wrong_session",
            RejectionCode::MalformedMessage => "malformed_message",
            RejectionCode::HostCannotLeave => "host_cannot_leave",
            RejectionCode::CannotKickHost => "cannot_kick_host",
            RejectionCode::UnknownCharacter => "unknown_character",
            RejectionCode::CharacterTaken => "character_taken",
            RejectionCode::CharacterExcluded => "character_excluded",
            RejectionCode::CharacterNotExcluded => "character_not_excluded",
            RejectionCode::CharacterNotAssigned => "character_not_assigned",
            RejectionCode::AlreadyOwner => "already_owner",
            RejectionCode::NotCharacterOwner => "not_character_owner",
            RejectionCode::NotAllAssigned => "not_all_assigned",
            RejectionCode::NoCharacterAssigned => "no_character_assigned",
            RejectionCode::UnknownLine => "unknown_line",
            RejectionCode::InvalidSha256 => "invalid_sha256",
            RejectionCode::DuplicateTake => "duplicate_take",
            RejectionCode::AlreadyFinished => "already_finished",
            RejectionCode::AlreadyReady => "already_ready",
            RejectionCode::SceneNotReady => "scene_not_ready",
            RejectionCode::InvalidScript => "invalid_script",
            RejectionCode::AlreadyCurrentScene => "already_current_scene",
            RejectionCode::SpectatorOnly => "spectator_only",
            RejectionCode::HostMustDub => "host_must_dub",
        }
    }
}

impl fmt::Display for RejectionCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Recusa de um comando. O estado da sessão não muda quando há recusa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message} ({code})")]
pub struct Rejection {
    pub code: RejectionCode,
    /// Mensagem em pt-BR pronta para a interface.
    pub message: String,
}

impl Rejection {
    pub fn new(code: RejectionCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
