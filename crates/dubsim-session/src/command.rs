//! Comandos: intenções de um participante, validadas pelo host (RF-SES-04).
//!
//! O remetente não faz parte do comando: ele é informado pelo transporte em
//! [`crate::HostSession::handle`] (`from`).

use dubsim_domain::{CharacterId, LineId, Ms, ParticipantId, SceneId, Script, TakeId};
use serde::{Deserialize, Serialize};

use crate::SessionState;

/// Comando enviado ao host. Em JSON: `{"type": "claim_character", "character": "capita"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// Pedido de entrada na sessão (lobby ou seleção de personagens).
    /// `participant` precisa ser o próprio remetente.
    Join {
        participant: ParticipantId,
        name: String,
        protocol_version: u32,
    },
    /// Entrada como espectador (RF-SES-15): assiste à dublagem, à estreia e à nota sem
    /// dublar. Aceito em qualquer estado (menos encerrada); `participant` = remetente.
    Watch {
        participant: ParticipantId,
        name: String,
        protocol_version: u32,
    },
    /// No lobby, o remetente escolhe dublar (`spectator: false`) ou só assistir
    /// (`spectator: true`). O host sempre dubla (pode ficar sem personagem).
    SetRole { spectator: bool },
    /// O remetente sai da sessão (RF-SES-11). O host usa `Close`.
    Leave,
    /// O host remove um participante (RF-SES-11).
    Kick { target: ParticipantId },
    /// O host abre a seleção de personagens.
    StartCharacterSelection,
    /// O remetente pede um personagem livre.
    ClaimCharacter { character: CharacterId },
    /// O dono (ou o host) libera um personagem.
    ReleaseCharacter { character: CharacterId },
    /// O host atribui um personagem livre a um participante.
    AssignCharacter {
        character: CharacterId,
        participant: ParticipantId,
    },
    /// O host marca um personagem livre como fora da sessão.
    ExcludeCharacter { character: CharacterId },
    /// O host desfaz a exclusão de um personagem.
    IncludeCharacter { character: CharacterId },
    /// O host inicia a gravação (todos os personagens atribuídos ou excluídos).
    StartRecording,
    /// Só o host emite, depois de verificar que o arquivo do take chegou
    /// íntegro (RF-SES-08). `sha256` em hexadecimal (64 dígitos).
    RecordTakeDelivered {
        line: LineId,
        take: TakeId,
        participant: ParticipantId,
        sha256: String,
    },
    /// O remetente terminou de gravar.
    FinishRecording,
    /// O host encerra a gravação; falas sem take ficam vazias (RF-SES-09).
    EndRecording,
    /// O host conclui a revisão e a sessão vai para resultados.
    ConcludeReview,
    /// Estreia: toca a dublagem montada para todos ao mesmo tempo (revisão ou resultados).
    /// Qualquer participante pode pedir; cada pedido incrementa `premiere_plays`.
    PlayPremiere,
    /// O remetente quer ver a nota. Quando todos pedirem, a sessão vai para resultados.
    ReadyForResults,
    /// Situação da cena da sala no remetente (tem / baixando com `progress` %).
    SceneStatus { ready: bool, progress: u8 },
    /// O host troca a cena da sala (sala, resultados ou escolha de personagens).
    /// `ready`: participantes que já têm a nova cena (o host e os jogadores do PC dele).
    ChangeScene {
        script: Script,
        ready: Vec<ParticipantId>,
    },
    /// O host abre a próxima rodada: todos voltam para a escolha de personagens.
    NewRound,
    /// O remetente indica uma cena da biblioteca dele para o host escolher.
    SuggestScene {
        scene: SceneId,
        version: String,
        name: String,
        duration_ms: Ms,
        characters: u32,
        lines: u32,
    },
    /// O host informa se o participante está conectado. Quem cai continua na sala (com
    /// os personagens e as gravações) e volta de onde parou ao reconectar.
    SetPresence {
        participant: ParticipantId,
        online: bool,
    },
    /// O host confirma que o participante já tem a dublagem final (pacote recebido).
    MarkFinalReady { participant: ParticipantId },
    /// Sala de espera: o remetente está pronto para assistir à dublagem final.
    ReadyToWatch,
    /// Quanto da dublagem final já chegou neste PC (0 a 100), na sala de espera.
    FinalProgress { progress: u8 },
    /// O remetente define a própria foto (imagem pequena em data URL) ou a remove.
    SetAvatar { avatar: Option<String> },
    /// O host encerra a sessão (de qualquer estado, exceto encerrada).
    Close,
}

impl Command {
    /// Nome estável (snake_case, igual ao campo `type` do JSON).
    pub fn name(&self) -> &'static str {
        match self {
            Command::Join { .. } => "join",
            Command::Watch { .. } => "watch",
            Command::SetRole { .. } => "set_role",
            Command::Leave => "leave",
            Command::Kick { .. } => "kick",
            Command::StartCharacterSelection => "start_character_selection",
            Command::ClaimCharacter { .. } => "claim_character",
            Command::ReleaseCharacter { .. } => "release_character",
            Command::AssignCharacter { .. } => "assign_character",
            Command::ExcludeCharacter { .. } => "exclude_character",
            Command::IncludeCharacter { .. } => "include_character",
            Command::StartRecording => "start_recording",
            Command::RecordTakeDelivered { .. } => "record_take_delivered",
            Command::FinishRecording => "finish_recording",
            Command::EndRecording => "end_recording",
            Command::ConcludeReview => "conclude_review",
            Command::PlayPremiere => "play_premiere",
            Command::ReadyForResults => "ready_for_results",
            Command::SceneStatus { .. } => "scene_status",
            Command::ChangeScene { .. } => "change_scene",
            Command::NewRound => "new_round",
            Command::SuggestScene { .. } => "suggest_scene",
            Command::SetPresence { .. } => "set_presence",
            Command::MarkFinalReady { .. } => "mark_final_ready",
            Command::ReadyToWatch => "ready_to_watch",
            Command::FinalProgress { .. } => "final_progress",
            Command::SetAvatar { .. } => "set_avatar",
            Command::Close => "close",
        }
    }

    /// Descrição curta em pt-BR, usada nas mensagens de recusa.
    pub fn label_pt(&self) -> &'static str {
        match self {
            Command::Join { .. } => "entrar na sessão",
            Command::Watch { .. } => "entrar como espectador",
            Command::SetRole { .. } => "trocar entre dublar e assistir",
            Command::Leave => "sair da sessão",
            Command::Kick { .. } => "remover participante",
            Command::StartCharacterSelection => "iniciar a seleção de personagens",
            Command::ClaimCharacter { .. } => "escolher personagem",
            Command::ReleaseCharacter { .. } => "liberar personagem",
            Command::AssignCharacter { .. } => "atribuir personagem",
            Command::ExcludeCharacter { .. } => "marcar personagem como fora da sessão",
            Command::IncludeCharacter { .. } => "incluir personagem de volta",
            Command::StartRecording => "iniciar a gravação",
            Command::RecordTakeDelivered { .. } => "registrar take entregue",
            Command::FinishRecording => "concluir a gravação",
            Command::EndRecording => "encerrar a gravação",
            Command::ConcludeReview => "concluir a revisão",
            Command::PlayPremiere => "tocar a estreia",
            Command::ReadyForResults => "pedir o resultado",
            Command::SceneStatus { .. } => "informar a cena",
            Command::ChangeScene { .. } => "trocar a cena",
            Command::NewRound => "abrir a próxima rodada",
            Command::SuggestScene { .. } => "indicar uma cena",
            Command::SetPresence { .. } => "informar quem está conectado",
            Command::MarkFinalReady { .. } => "confirmar a dublagem final",
            Command::ReadyToWatch => "ficar pronto para assistir",
            Command::FinalProgress { .. } => "informar o download do vídeo final",
            Command::SetAvatar { .. } => "trocar a foto",
            Command::Close => "encerrar a sessão",
        }
    }

    /// Se o comando é exclusivo do host.
    pub fn is_host_only(&self) -> bool {
        matches!(
            self,
            Command::Kick { .. }
                | Command::StartCharacterSelection
                | Command::AssignCharacter { .. }
                | Command::ExcludeCharacter { .. }
                | Command::IncludeCharacter { .. }
                | Command::StartRecording
                | Command::RecordTakeDelivered { .. }
                | Command::EndRecording
                | Command::ConcludeReview
                | Command::ChangeScene { .. }
                | Command::NewRound
                | Command::SetPresence { .. }
                | Command::MarkFinalReady { .. }
                | Command::Close
        )
    }

    /// Se o comando é permitido no estado (RF-SES-03). A interface pode usar
    /// para habilitar botões; o host recusa com `invalid_state` quando é falso.
    pub fn is_allowed_in(&self, state: SessionState) -> bool {
        use SessionState as S;
        match self {
            // quem chega com a dublagem em andamento entra sem personagem (assiste)
            Command::Join { .. } => !matches!(state, S::Consolidation | S::Closed),
            Command::SetPresence { .. } | Command::SetAvatar { .. } => state != S::Closed,
            Command::MarkFinalReady { .. }
            | Command::ReadyToWatch
            | Command::FinalProgress { .. } => state == S::Review,
            Command::Watch { .. } | Command::Leave | Command::Kick { .. } | Command::Close => {
                state != S::Closed
            }
            Command::StartCharacterSelection => state == S::Lobby,
            Command::SetRole { .. } => {
                matches!(state, S::Lobby | S::CharacterSelection | S::Results)
            }
            Command::ClaimCharacter { .. }
            | Command::ReleaseCharacter { .. }
            | Command::AssignCharacter { .. }
            | Command::ExcludeCharacter { .. }
            | Command::IncludeCharacter { .. } => {
                matches!(state, S::CharacterSelection | S::Recording)
            }
            Command::StartRecording => state == S::CharacterSelection,
            Command::RecordTakeDelivered { .. }
            | Command::FinishRecording
            | Command::EndRecording => state == S::Recording,
            Command::ConcludeReview | Command::ReadyForResults => state == S::Review,
            Command::PlayPremiere => matches!(state, S::Review | S::Results),
            Command::SceneStatus { .. } => !matches!(state, S::Closed),
            Command::ChangeScene { .. } | Command::SuggestScene { .. } => {
                matches!(state, S::Lobby | S::CharacterSelection | S::Results)
            }
            Command::NewRound => state == S::Results,
        }
    }
}
