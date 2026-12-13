//! Sessão do host: fonte da verdade (RF-SES-04).
//!
//! `handle` valida o comando contra o estado e as regras e, só se tudo passar,
//! gera os eventos e os aplica. Uma recusa nunca altera o estado (RF-SES-03).

use dubsim_domain::{CharacterId, LineId, ParticipantId, Script, SessionId, TakeId};
use serde::{Deserialize, Serialize};

use crate::state::SessionData;
use crate::{
    check_protocol_version, Command, CommandEnvelope, ConsolidationReport, ConsolidationTrigger,
    DeliveredTake, Envelope, Event, EventEnvelope, FilledLine, LeaveReason, Rejection,
    RejectionCode, SessionState, SessionView, PROTOCOL_VERSION,
};

/// Limite padrão de participantes no multiplayer (host incluído).
pub const DEFAULT_MAX_PARTICIPANTS: u32 = 4;
/// Limite de espectadores por sala (RF-SES-15).
pub const MAX_SPECTATORS: usize = 16;
/// Limite de pessoas numa sala na rede (dubladores e quem só assiste).
pub const LAN_MAX_PARTICIPANTS: u32 = 16;
/// Tamanho máximo da foto (data URL) de um jogador.
pub const MAX_AVATAR_CHARS: usize = 400_000;

/// Configuração da sessão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionConfig {
    /// Máximo de participantes, host incluído (mínimo 1).
    pub max_participants: u32,
}

impl SessionConfig {
    /// Single player: 1 participante, que é o host (RF-SES-02).
    pub fn single_player() -> Self {
        Self {
            max_participants: 1,
        }
    }

    /// Sala na rede: todos entram sem personagem (assistindo) e dublam ao pegar um.
    pub fn lan() -> Self {
        Self {
            max_participants: LAN_MAX_PARTICIPANTS,
        }
    }

    /// Multiplayer com o limite padrão ([`DEFAULT_MAX_PARTICIPANTS`]).
    pub fn multiplayer() -> Self {
        Self {
            max_participants: DEFAULT_MAX_PARTICIPANTS,
        }
    }
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self::multiplayer()
    }
}

/// CONTRATO: sessão mantida pelo host (fonte da verdade, RF-SES-04).
#[derive(Debug, Clone)]
pub struct HostSession {
    data: SessionData,
    history: Vec<Event>,
}

fn reject(code: RejectionCode, message: impl Into<String>) -> Rejection {
    Rejection::new(code, message)
}

/// SHA-256 em hexadecimal: 64 dígitos. Devolve em minúsculas.
fn normalize_sha256(s: &str) -> Option<String> {
    (s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s.to_ascii_lowercase())
}

impl HostSession {
    /// Cria a sessão em `lobby` com o host como único participante e devolve os
    /// eventos iniciais (`SessionCreated`), que devem ir para o log e para as réplicas.
    ///
    /// O roteiro deve ter sido validado antes com
    /// [`dubsim_domain::validate_script`] (RF-DUB-02), ao abrir o pacote da cena.
    /// `max_participants` menor que 1 é tratado como 1.
    pub fn new(
        session_id: SessionId,
        script: Script,
        host: ParticipantId,
        host_name: impl Into<String>,
        config: SessionConfig,
    ) -> (Self, Vec<Event>) {
        let created = Event::SessionCreated {
            session_id,
            protocol_version: PROTOCOL_VERSION,
            script,
            host,
            host_name: host_name.into(),
            max_participants: config.max_participants.max(1),
        };
        let data = SessionData::from_created(&created)
            .expect("SessionCreated gerado pelo host é sempre válido");
        let history = vec![created];
        (
            Self {
                data,
                history: history.clone(),
            },
            history,
        )
    }

    /// Single player: sessão de um participante que é o host (RF-SES-02).
    pub fn single_player(
        session_id: SessionId,
        script: Script,
        player: ParticipantId,
        player_name: impl Into<String>,
    ) -> (Self, Vec<Event>) {
        Self::new(
            session_id,
            script,
            player,
            player_name,
            SessionConfig::single_player(),
        )
    }

    /// CONTRATO
    pub fn view(&self) -> SessionView {
        self.data.view()
    }

    /// CONTRATO
    pub fn script(&self) -> &Script {
        &self.data.script
    }

    pub fn state(&self) -> SessionState {
        self.data.state
    }

    pub fn session_id(&self) -> &SessionId {
        &self.data.session_id
    }

    pub fn host(&self) -> &ParticipantId {
        &self.data.host
    }

    pub fn config(&self) -> SessionConfig {
        SessionConfig {
            max_participants: self.data.max_participants,
        }
    }

    /// Todos os eventos emitidos desde a criação, em ordem. Enviar a quem entra
    /// depois permite montar a réplica com [`crate::ReplicaSession::from_events`].
    pub fn history(&self) -> &[Event] {
        &self.history
    }

    /// Eventos com `seq` maior que `after_seq`, em envelopes numerados
    /// (`seq` = posição no histórico, começando em 1). `after_seq = 0` devolve tudo.
    pub fn event_envelopes_since(&self, after_seq: u64) -> Vec<EventEnvelope> {
        self.history
            .iter()
            .enumerate()
            .map(|(i, e)| (i as u64 + 1, e))
            .filter(|(seq, _)| *seq > after_seq)
            .map(|(seq, e)| Envelope::new(self.data.session_id.clone(), seq, e.clone()))
            .collect()
    }

    /// Trata um comando recebido em envelope: confere versão e sessão e chama [`Self::handle`].
    pub fn handle_envelope(
        &mut self,
        from: &ParticipantId,
        envelope: CommandEnvelope,
    ) -> Result<Vec<Event>, Rejection> {
        check_protocol_version(PROTOCOL_VERSION, envelope.protocol_version)?;
        if envelope.session_id != self.data.session_id {
            return Err(reject(
                RejectionCode::WrongSession,
                format!(
                    "Mensagem da sessão «{}», mas esta sessão é «{}».",
                    envelope.session_id, self.data.session_id
                ),
            ));
        }
        self.handle(from, envelope.payload)
    }

    /// Valida o comando de `from` e, se aceito, aplica e devolve os eventos gerados.
    /// Se recusado, o estado não muda.
    pub fn handle(&mut self, from: &ParticipantId, cmd: Command) -> Result<Vec<Event>, Rejection> {
        let events = self.plan(from, &cmd)?;
        for e in &events {
            self.data
                .apply(e)
                .expect("evento gerado pelo host é sempre aplicável");
        }
        self.history.extend(events.iter().cloned());
        Ok(events)
    }

    // ---------------------------------------------------------------- regras

    fn plan(&self, from: &ParticipantId, cmd: &Command) -> Result<Vec<Event>, Rejection> {
        if let Command::Join {
            participant,
            name,
            protocol_version,
        } = cmd
        {
            return self.plan_join(from, participant, name, *protocol_version, cmd);
        }
        if let Command::Watch {
            participant,
            name,
            protocol_version,
        } = cmd
        {
            return self.plan_watch(from, participant, name, *protocol_version, cmd);
        }
        if self.data.is_spectator(from) {
            return match cmd {
                Command::Leave => Ok(vec![Event::SpectatorLeft {
                    participant: from.clone(),
                }]),
                Command::SetAvatar { avatar } => self.plan_avatar(from, avatar),
                Command::SetRole { spectator } => {
                    self.require_state(cmd)?;
                    if *spectator {
                        return Ok(vec![]);
                    }
                    let max = self.data.max_participants;
                    if self.data.participants.len() as u64 >= u64::from(max) {
                        return Err(reject(
                            RejectionCode::SessionFull,
                            format!("A sala já tem {max} dubladores."),
                        ));
                    }
                    Ok(vec![Event::RoleChanged {
                        participant: from.clone(),
                        spectator: false,
                    }])
                }
                _ => Err(reject(
                    RejectionCode::SpectatorOnly,
                    format!("Espectadores só assistem: não dá para {}.", cmd.label_pt()),
                )),
            };
        }
        if !self.data.is_participant(from) {
            return Err(reject(
                RejectionCode::UnknownParticipant,
                format!("«{from}» não é participante desta sessão."),
            ));
        }
        self.require_state(cmd)?;
        if cmd.is_host_only() && from != &self.data.host {
            return Err(reject(
                RejectionCode::NotHost,
                format!("Só o host pode {}.", cmd.label_pt()),
            ));
        }
        match cmd {
            Command::Join { .. } | Command::Watch { .. } => unreachable!("tratado acima"),
            Command::SetRole { spectator } => {
                if !*spectator {
                    return Ok(vec![]);
                }
                if from == &self.data.host {
                    return Err(reject(
                        RejectionCode::HostMustDub,
                        "Quem hospeda a sala dubla; para só assistir, fique sem personagem.",
                    ));
                }
                let mut events: Vec<Event> = self
                    .data
                    .characters_of(from)
                    .into_iter()
                    .map(|character| Event::CharacterReleased {
                        character,
                        participant: from.clone(),
                    })
                    .collect();
                events.push(Event::RoleChanged {
                    participant: from.clone(),
                    spectator: true,
                });
                Ok(events)
            }
            Command::Leave => self.plan_leave(from, LeaveReason::Left),
            Command::Kick { target } => self.plan_kick(target),
            Command::StartCharacterSelection => {
                Ok(vec![self.state_change(SessionState::CharacterSelection)])
            }
            Command::ClaimCharacter { character } => self.plan_assign(character, from),
            Command::AssignCharacter {
                character,
                participant,
            } => {
                if !self.data.is_participant(participant) {
                    return Err(reject(
                        RejectionCode::UnknownParticipant,
                        format!("«{participant}» não é participante desta sessão."),
                    ));
                }
                self.plan_assign(character, participant)
            }
            Command::ReleaseCharacter { character } => self.plan_release(from, character),
            Command::ExcludeCharacter { character } => self.plan_exclude(character),
            Command::IncludeCharacter { character } => {
                let name = self.character_name(character)?;
                if !self.data.excluded.contains(character) {
                    return Err(reject(
                        RejectionCode::CharacterNotExcluded,
                        format!("O personagem «{name}» não está marcado como fora da sessão."),
                    ));
                }
                Ok(vec![Event::CharacterIncluded {
                    character: character.clone(),
                }])
            }
            Command::StartRecording => self.plan_start_recording(),
            Command::RecordTakeDelivered {
                line,
                take,
                participant,
                sha256,
            } => self.plan_take_delivered(line, take, participant, sha256),
            Command::FinishRecording => {
                if self.data.finished.contains(from) {
                    return Err(reject(
                        RejectionCode::AlreadyFinished,
                        "Você já informou que terminou a gravação.",
                    ));
                }
                let mut events = vec![Event::ParticipantFinished {
                    participant: from.clone(),
                }];
                // só quem dubla precisa terminar; quem não tem personagem só assiste
                let all_finished = self
                    .data
                    .participants
                    .iter()
                    .filter(|p| self.data.is_dubber(&p.id))
                    .all(|p| &p.id == from || self.data.finished.contains(&p.id));
                if all_finished {
                    events.extend(self.consolidation_events(ConsolidationTrigger::AllFinished));
                }
                Ok(events)
            }
            Command::EndRecording => Ok(self.consolidation_events(ConsolidationTrigger::HostEnded)),
            Command::ConcludeReview => Ok(vec![self.state_change(SessionState::Results)]),
            Command::SceneStatus { ready, progress } => Ok(vec![Event::SceneStatusChanged {
                participant: from.clone(),
                status: crate::SceneStatus {
                    ready: *ready,
                    progress: if *ready { 100 } else { (*progress).min(99) },
                },
            }]),
            Command::ChangeScene { script, ready } => {
                if let Err(erros) = script.validate() {
                    return Err(reject(
                        RejectionCode::InvalidScript,
                        format!(
                            "Essa cena não pode ser usada: {}",
                            erros
                                .iter()
                                .map(|e| e.to_string())
                                .collect::<Vec<_>>()
                                .join("; ")
                        ),
                    ));
                }
                let mut events = vec![Event::SceneChanged {
                    script: script.clone(),
                    ready: ready.clone(),
                }];
                if self.data.state != SessionState::CharacterSelection {
                    events.push(self.state_change(SessionState::CharacterSelection));
                }
                Ok(events)
            }
            Command::NewRound => Ok(vec![
                Event::RoundRestarted,
                self.state_change(SessionState::CharacterSelection),
            ]),
            Command::SuggestScene {
                scene,
                version,
                name,
                duration_ms,
                characters,
                lines,
            } => {
                if scene == &self.data.script.scene && version == &self.data.script.version {
                    return Err(reject(
                        RejectionCode::AlreadyCurrentScene,
                        "Essa já é a cena da sala.",
                    ));
                }
                Ok(vec![Event::SceneSuggested {
                    suggestion: crate::SceneSuggestion {
                        by: from.clone(),
                        scene: scene.clone(),
                        version: version.clone(),
                        name: name.clone(),
                        duration_ms: *duration_ms,
                        characters: *characters,
                        lines: *lines,
                    },
                }])
            }
            Command::PlayPremiere => Ok(vec![Event::PremierePlayed {
                participant: from.clone(),
            }]),
            Command::ReadyForResults => {
                if self.data.ready_for_results.contains(from) {
                    return Err(reject(
                        RejectionCode::AlreadyReady,
                        "Você já pediu para ver o resultado.",
                    ));
                }
                let mut events = vec![Event::ParticipantReadyForResults {
                    participant: from.clone(),
                }];
                let all_ready = self
                    .data
                    .participants
                    .iter()
                    .filter(|p| !self.data.offline.contains(&p.id))
                    .all(|p| &p.id == from || self.data.ready_for_results.contains(&p.id));
                if all_ready {
                    events.push(self.state_change(SessionState::Results));
                }
                Ok(events)
            }
            Command::SetPresence {
                participant,
                online,
            } => {
                if !self.data.is_participant(participant) && !self.data.is_spectator(participant) {
                    return Err(reject(
                        RejectionCode::UnknownParticipant,
                        format!("«{participant}» não é participante desta sessão."),
                    ));
                }
                if self.data.offline.contains(participant) != *online {
                    return Ok(vec![]);
                }
                Ok(vec![Event::PresenceChanged {
                    participant: participant.clone(),
                    online: *online,
                }])
            }
            Command::MarkFinalReady { participant } => {
                if !self.data.is_participant(participant) && !self.data.is_spectator(participant) {
                    return Err(reject(
                        RejectionCode::UnknownParticipant,
                        format!("«{participant}» não é participante desta sessão."),
                    ));
                }
                if self.data.final_ready.contains(participant) {
                    return Ok(vec![]);
                }
                Ok(vec![Event::FinalReady {
                    participant: participant.clone(),
                }])
            }
            Command::ReadyToWatch => {
                if self.data.ready_to_watch.contains(from) {
                    return Ok(vec![]);
                }
                Ok(vec![Event::ParticipantReadyToWatch {
                    participant: from.clone(),
                }])
            }
            Command::FinalProgress { progress } => {
                if self.data.final_ready.contains(from) {
                    return Ok(vec![]);
                }
                let progress = (*progress).min(99);
                if self.data.final_progress.get(from) == Some(&progress) {
                    return Ok(vec![]);
                }
                Ok(vec![Event::FinalProgressChanged {
                    participant: from.clone(),
                    progress,
                }])
            }
            Command::SetAvatar { avatar } => self.plan_avatar(from, avatar),
            Command::Close => Ok(vec![self.state_change(SessionState::Closed)]),
        }
    }

    fn plan_avatar(
        &self,
        from: &ParticipantId,
        avatar: &Option<String>,
    ) -> Result<Vec<Event>, Rejection> {
        if let Some(a) = avatar {
            if !a.starts_with("data:image/") || a.len() > MAX_AVATAR_CHARS {
                return Err(reject(
                    RejectionCode::InvalidAvatar,
                    "A foto precisa ser uma imagem pequena (até 300 KB).",
                ));
            }
        }
        Ok(vec![Event::AvatarChanged {
            participant: from.clone(),
            avatar: avatar.clone(),
        }])
    }

    fn require_state(&self, cmd: &Command) -> Result<(), Rejection> {
        if cmd.is_allowed_in(self.data.state) {
            Ok(())
        } else {
            Err(reject(
                RejectionCode::InvalidState,
                format!(
                    "Não é possível {} com a sessão no estado «{}».",
                    cmd.label_pt(),
                    self.data.state.label_pt()
                ),
            ))
        }
    }

    fn state_change(&self, to: SessionState) -> Event {
        Event::StateChanged {
            from: self.data.state,
            to,
        }
    }

    fn character_name(&self, character: &CharacterId) -> Result<&str, Rejection> {
        self.data
            .character(character)
            .map(|c| c.name.as_str())
            .ok_or_else(|| {
                reject(
                    RejectionCode::UnknownCharacter,
                    format!("O personagem «{character}» não existe nesta cena."),
                )
            })
    }

    fn plan_join(
        &self,
        from: &ParticipantId,
        participant: &ParticipantId,
        name: &str,
        protocol_version: u32,
        cmd: &Command,
    ) -> Result<Vec<Event>, Rejection> {
        check_protocol_version(PROTOCOL_VERSION, protocol_version)?;
        if from != participant {
            return Err(reject(
                RejectionCode::IdentityMismatch,
                format!("O pedido de entrada de «{participant}» veio de «{from}»."),
            ));
        }
        self.require_state(cmd)?;
        if self.data.is_participant(participant) {
            return Err(reject(
                RejectionCode::AlreadyJoined,
                format!("«{participant}» já está na sessão."),
            ));
        }
        let name = name.trim();
        if name.is_empty() {
            return Err(reject(
                RejectionCode::InvalidName,
                "Informe um nome para entrar na sessão.",
            ));
        }
        let max = self.data.max_participants;
        if self.data.participants.len() as u64 >= u64::from(max) {
            return Err(reject(
                RejectionCode::SessionFull,
                format!("A sessão está cheia: o limite é de {max} participante(s)."),
            ));
        }
        Ok(vec![Event::ParticipantJoined {
            participant: participant.clone(),
            name: name.to_string(),
        }])
    }

    fn plan_watch(
        &self,
        from: &ParticipantId,
        participant: &ParticipantId,
        name: &str,
        protocol_version: u32,
        cmd: &Command,
    ) -> Result<Vec<Event>, Rejection> {
        check_protocol_version(PROTOCOL_VERSION, protocol_version)?;
        if from != participant {
            return Err(reject(
                RejectionCode::IdentityMismatch,
                format!("O pedido de entrada de «{participant}» veio de «{from}»."),
            ));
        }
        self.require_state(cmd)?;
        if self.data.is_participant(participant) || self.data.is_spectator(participant) {
            return Err(reject(
                RejectionCode::AlreadyJoined,
                format!("«{participant}» já está na sessão."),
            ));
        }
        let name = name.trim();
        if name.is_empty() {
            return Err(reject(
                RejectionCode::InvalidName,
                "Informe um nome para assistir.",
            ));
        }
        if self.data.spectators.len() >= MAX_SPECTATORS {
            return Err(reject(
                RejectionCode::SessionFull,
                format!("A sala já tem {MAX_SPECTATORS} espectadores."),
            ));
        }
        Ok(vec![Event::SpectatorJoined {
            participant: participant.clone(),
            name: name.to_string(),
        }])
    }

    fn plan_leave(
        &self,
        who: &ParticipantId,
        reason: LeaveReason,
    ) -> Result<Vec<Event>, Rejection> {
        if who == &self.data.host {
            return Err(reject(
                RejectionCode::HostCannotLeave,
                "O host não sai da sessão; para terminar, encerre a sessão.",
            ));
        }
        let mut events: Vec<Event> = self
            .data
            .characters_of(who)
            .into_iter()
            .map(|character| Event::CharacterReleased {
                character,
                participant: who.clone(),
            })
            .collect();
        events.push(Event::ParticipantLeft {
            participant: who.clone(),
            reason,
        });
        // Se todos os que ficaram já tinham terminado, a gravação se consolida.
        if self.data.state == SessionState::Recording {
            let remaining_all_finished = self
                .data
                .participants
                .iter()
                .filter(|p| &p.id != who && self.data.is_dubber(&p.id))
                .all(|p| self.data.finished.contains(&p.id));
            if remaining_all_finished {
                events.extend(self.consolidation_events(ConsolidationTrigger::AllFinished));
            }
        }
        // Na revisão, se todos os que ficaram já pediram o resultado, a nota aparece.
        if self.data.state == SessionState::Review {
            let mut restantes = self
                .data
                .participants
                .iter()
                .filter(|p| &p.id != who && !self.data.offline.contains(&p.id))
                .peekable();
            if restantes.peek().is_some()
                && restantes.all(|p| self.data.ready_for_results.contains(&p.id))
            {
                events.push(self.state_change(SessionState::Results));
            }
        }
        Ok(events)
    }

    fn plan_kick(&self, target: &ParticipantId) -> Result<Vec<Event>, Rejection> {
        if target == &self.data.host {
            return Err(reject(
                RejectionCode::CannotKickHost,
                "O host não pode ser removido.",
            ));
        }
        if self.data.is_spectator(target) {
            return Ok(vec![Event::SpectatorLeft {
                participant: target.clone(),
            }]);
        }
        if !self.data.is_participant(target) {
            return Err(reject(
                RejectionCode::UnknownParticipant,
                format!("«{target}» não é participante desta sessão."),
            ));
        }
        self.plan_leave(target, LeaveReason::Kicked)
    }

    fn plan_assign(
        &self,
        character: &CharacterId,
        participant: &ParticipantId,
    ) -> Result<Vec<Event>, Rejection> {
        let name = self.character_name(character)?;
        if self.data.excluded.contains(character) {
            return Err(reject(
                RejectionCode::CharacterExcluded,
                format!("O personagem «{name}» está marcado como fora da sessão."),
            ));
        }
        match self.data.assignments.get(character) {
            Some(owner) if owner == participant => Err(reject(
                RejectionCode::AlreadyOwner,
                format!(
                    "O personagem «{name}» já é de «{}».",
                    self.data.participant_name(owner)
                ),
            )),
            Some(owner) => Err(reject(
                RejectionCode::CharacterTaken,
                format!(
                    "O personagem «{name}» já é de «{}».",
                    self.data.participant_name(owner)
                ),
            )),
            None => Ok(vec![Event::CharacterAssigned {
                character: character.clone(),
                participant: participant.clone(),
            }]),
        }
    }

    fn plan_release(
        &self,
        from: &ParticipantId,
        character: &CharacterId,
    ) -> Result<Vec<Event>, Rejection> {
        let name = self.character_name(character)?;
        let Some(owner) = self.data.assignments.get(character) else {
            return Err(reject(
                RejectionCode::CharacterNotAssigned,
                format!("O personagem «{name}» não tem dono."),
            ));
        };
        if owner != from && from != &self.data.host {
            return Err(reject(
                RejectionCode::NotCharacterOwner,
                format!("O personagem «{name}» não é seu."),
            ));
        }
        Ok(vec![Event::CharacterReleased {
            character: character.clone(),
            participant: owner.clone(),
        }])
    }

    fn plan_exclude(&self, character: &CharacterId) -> Result<Vec<Event>, Rejection> {
        let name = self.character_name(character)?;
        if self.data.excluded.contains(character) {
            return Err(reject(
                RejectionCode::CharacterExcluded,
                format!("O personagem «{name}» já está marcado como fora da sessão."),
            ));
        }
        if let Some(owner) = self.data.assignments.get(character) {
            return Err(reject(
                RejectionCode::CharacterTaken,
                format!(
                    "O personagem «{name}» é de «{}»; libere-o antes de marcá-lo como fora da sessão.",
                    self.data.participant_name(owner)
                ),
            ));
        }
        Ok(vec![Event::CharacterExcluded {
            character: character.clone(),
        }])
    }

    fn plan_start_recording(&self) -> Result<Vec<Event>, Rejection> {
        let missing: Vec<String> = self
            .data
            .script
            .characters
            .iter()
            .filter(|c| {
                !self.data.assignments.contains_key(&c.id) && !self.data.excluded.contains(&c.id)
            })
            .map(|c| format!("«{}» ({})", c.name, c.id))
            .collect();
        if !missing.is_empty() {
            return Err(reject(
                RejectionCode::NotAllAssigned,
                format!(
                    "A gravação não pode começar: falta atribuir {} ou marcar como fora da sessão.",
                    missing.join(", ")
                ),
            ));
        }
        if self.data.assignments.is_empty() {
            return Err(reject(
                RejectionCode::NoCharacterAssigned,
                "A gravação não pode começar: nenhum personagem foi atribuído.",
            ));
        }
        let sem_cena: Vec<String> = self
            .data
            .participants
            .iter()
            // só quem dubla precisa da cena; quem assiste recebe a dublagem pronta
            .filter(|p| {
                self.data.is_dubber(&p.id)
                    && self.data.scene_status.get(&p.id).is_some_and(|s| !s.ready)
            })
            .map(|p| p.name.clone())
            .collect();
        if !sem_cena.is_empty() {
            return Err(reject(
                RejectionCode::SceneNotReady,
                format!(
                    "A gravação não pode começar: falta baixar a cena ({}).",
                    sem_cena.join(", ")
                ),
            ));
        }
        Ok(vec![self.state_change(SessionState::Recording)])
    }

    fn plan_take_delivered(
        &self,
        line: &LineId,
        take: &TakeId,
        participant: &ParticipantId,
        sha256: &str,
    ) -> Result<Vec<Event>, Rejection> {
        let Some(script_line) = self.data.script.line(line) else {
            return Err(reject(
                RejectionCode::UnknownLine,
                format!("A fala «{line}» não existe nesta cena."),
            ));
        };
        if !self.data.is_participant(participant) {
            return Err(reject(
                RejectionCode::UnknownParticipant,
                format!("«{participant}» não é participante desta sessão."),
            ));
        }
        if self.data.assignments.get(&script_line.character) != Some(participant) {
            return Err(reject(
                RejectionCode::NotCharacterOwner,
                format!(
                    "A fala «{line}» é do personagem «{}», que não é de «{}».",
                    script_line.character,
                    self.data.participant_name(participant)
                ),
            ));
        }
        let Some(sha256) = normalize_sha256(sha256) else {
            return Err(reject(
                RejectionCode::InvalidSha256,
                "O hash do take precisa ser SHA-256 em hexadecimal (64 dígitos).",
            ));
        };
        if self.data.takes.iter().any(|t| &t.take == take) {
            return Err(reject(
                RejectionCode::DuplicateTake,
                format!("O take «{take}» já foi registrado como entregue."),
            ));
        }
        Ok(vec![Event::TakeDelivered {
            take: DeliveredTake {
                line: line.clone(),
                take: take.clone(),
                participant: participant.clone(),
                sha256,
            },
        }])
    }

    /// `recording → consolidation`, relatório e `consolidation → review` (RF-SES-09).
    fn consolidation_events(&self, trigger: ConsolidationTrigger) -> Vec<Event> {
        let mut report = ConsolidationReport {
            trigger,
            filled: Vec::new(),
            empty: Vec::new(),
            excluded: Vec::new(),
        };
        for line in &self.data.script.lines {
            // Take ativo da fala: o último entregue. Takes nunca são descartados.
            if let Some(t) = self.data.takes.iter().rev().find(|t| t.line == line.id) {
                report.filled.push(FilledLine {
                    line: line.id.clone(),
                    character: line.character.clone(),
                    take: t.take.clone(),
                    participant: t.participant.clone(),
                    sha256: t.sha256.clone(),
                });
            } else if self.data.excluded.contains(&line.character) {
                report.excluded.push(line.id.clone());
            } else {
                report.empty.push(line.id.clone());
            }
        }
        vec![
            Event::StateChanged {
                from: SessionState::Recording,
                to: SessionState::Consolidation,
            },
            Event::SessionConsolidated { report },
            Event::StateChanged {
                from: SessionState::Consolidation,
                to: SessionState::Review,
            },
        ]
    }
}
