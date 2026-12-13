//! Estado da sessão e aplicação de eventos, compartilhados por host e réplica.
//!
//! O host valida o comando, gera eventos e os aplica com [`SessionData::apply`];
//! a réplica aplica os mesmos eventos com a mesma função. Por isso a `view()` dos
//! dois é idêntica depois de aplicados os mesmos eventos (RF-SES-04).

use std::collections::{BTreeMap, BTreeSet};

use dubsim_domain::{Character, CharacterId, ParticipantId, Script, SessionId};

use crate::{
    DeliveredTake, Event, ParticipantView, ReplicaError, SessionState, SessionView,
    PROTOCOL_VERSION,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SessionData {
    pub session_id: SessionId,
    pub script: Script,
    pub host: ParticipantId,
    pub max_participants: u32,
    pub participants: Vec<ParticipantView>,
    pub spectators: Vec<ParticipantView>,
    pub state: SessionState,
    pub assignments: BTreeMap<CharacterId, ParticipantId>,
    pub excluded: BTreeSet<CharacterId>,
    pub finished: BTreeSet<ParticipantId>,
    pub takes: Vec<DeliveredTake>,
    pub consolidation: Option<crate::ConsolidationReport>,
    pub applied_events: u64,
    pub premiere_plays: u32,
    pub ready_for_results: BTreeSet<ParticipantId>,
    pub scene_status: BTreeMap<ParticipantId, crate::SceneStatus>,
    pub suggestions: Vec<crate::SceneSuggestion>,
    pub offline: BTreeSet<ParticipantId>,
    pub final_ready: BTreeSet<ParticipantId>,
    pub final_progress: BTreeMap<ParticipantId, u8>,
    pub ready_to_watch: BTreeSet<ParticipantId>,
}

fn inconsistent(event: &Event, reason: impl Into<String>) -> ReplicaError {
    ReplicaError::Inconsistent {
        event: event.name().to_string(),
        reason: reason.into(),
    }
}

impl SessionData {
    /// Cria o estado a partir do evento `SessionCreated`.
    pub fn from_created(event: &Event) -> Result<Self, ReplicaError> {
        match event {
            Event::SessionCreated {
                session_id,
                protocol_version,
                script,
                host,
                host_name,
                max_participants,
            } => {
                if *protocol_version != PROTOCOL_VERSION {
                    return Err(ReplicaError::IncompatibleVersion {
                        local: PROTOCOL_VERSION,
                        remote: *protocol_version,
                    });
                }
                Ok(SessionData {
                    session_id: session_id.clone(),
                    script: script.clone(),
                    host: host.clone(),
                    max_participants: *max_participants,
                    participants: vec![ParticipantView::new(host.clone(), host_name.clone())],
                    spectators: Vec::new(),
                    state: SessionState::Lobby,
                    assignments: BTreeMap::new(),
                    excluded: BTreeSet::new(),
                    finished: BTreeSet::new(),
                    takes: Vec::new(),
                    consolidation: None,
                    applied_events: 1,
                    premiere_plays: 0,
                    ready_for_results: BTreeSet::new(),
                    scene_status: BTreeMap::new(),
                    suggestions: Vec::new(),
                    offline: BTreeSet::new(),
                    final_ready: BTreeSet::new(),
                    final_progress: BTreeMap::new(),
                    ready_to_watch: BTreeSet::new(),
                })
            }
            _ => Err(ReplicaError::MissingSessionCreated {
                received: event.name().to_string(),
            }),
        }
    }

    pub fn is_participant(&self, id: &ParticipantId) -> bool {
        self.participants.iter().any(|p| &p.id == id)
    }

    pub fn is_spectator(&self, id: &ParticipantId) -> bool {
        self.spectators.iter().any(|p| &p.id == id)
    }

    pub fn participant_name<'a>(&'a self, id: &'a ParticipantId) -> &'a str {
        self.participants
            .iter()
            .find(|p| &p.id == id)
            .map(|p| p.name.as_str())
            .unwrap_or(id.as_str())
    }

    pub fn character(&self, id: &CharacterId) -> Option<&Character> {
        self.script.character(id)
    }

    /// Se o participante dubla (tem ao menos um personagem).
    pub fn is_dubber(&self, id: &ParticipantId) -> bool {
        self.assignments.values().any(|dono| dono == id)
    }

    /// Personagens do participante, na ordem do roteiro.
    pub fn characters_of(&self, participant: &ParticipantId) -> Vec<CharacterId> {
        self.script
            .characters
            .iter()
            .filter(|c| self.assignments.get(&c.id) == Some(participant))
            .map(|c| c.id.clone())
            .collect()
    }

    /// Aplica um evento. Falha (sem alterar o estado) se o evento não for
    /// coerente com o estado atual — sinal de réplica fora de sincronia.
    pub fn apply(&mut self, event: &Event) -> Result<(), ReplicaError> {
        match event {
            Event::SessionCreated { .. } => return Err(ReplicaError::UnexpectedSessionCreated),
            Event::ParticipantJoined { participant, name } => {
                if self.is_participant(participant) {
                    return Err(inconsistent(
                        event,
                        format!("«{participant}» já está na sessão"),
                    ));
                }
                self.participants
                    .push(ParticipantView::new(participant.clone(), name.clone()));
                // sem entrada = tem a cena; quem entra pela rede informa logo em seguida
                // (scene_status) se precisa baixar (RF-LAN-14)
            }
            Event::SpectatorJoined { participant, name } => {
                if self.is_participant(participant) || self.is_spectator(participant) {
                    return Err(inconsistent(
                        event,
                        format!("«{participant}» já está na sessão"),
                    ));
                }
                self.spectators
                    .push(ParticipantView::new(participant.clone(), name.clone()));
            }
            Event::RoleChanged {
                participant,
                spectator,
            } => {
                if *spectator {
                    let Some(i) = self.participants.iter().position(|p| &p.id == participant)
                    else {
                        return Err(inconsistent(
                            event,
                            format!("«{participant}» não está na sessão"),
                        ));
                    };
                    let p = self.participants.remove(i);
                    self.finished.remove(participant);
                    self.ready_for_results.remove(participant);
                    self.scene_status.remove(participant);
                    self.assignments.retain(|_, owner| owner != participant);
                    self.spectators.push(p);
                } else {
                    let Some(i) = self.spectators.iter().position(|p| &p.id == participant) else {
                        return Err(inconsistent(
                            event,
                            format!("«{participant}» não é espectador"),
                        ));
                    };
                    let p = self.spectators.remove(i);
                    self.participants.push(p);
                    // quem passa a dublar precisa ter a cena (informa logo em seguida)
                    self.scene_status.insert(
                        participant.clone(),
                        crate::SceneStatus {
                            ready: false,
                            progress: 0,
                        },
                    );
                }
            }
            Event::SpectatorLeft { participant } => {
                if !self.is_spectator(participant) {
                    return Err(inconsistent(
                        event,
                        format!("«{participant}» não é espectador"),
                    ));
                }
                self.spectators.retain(|p| &p.id != participant);
                self.offline.remove(participant);
            }
            Event::ParticipantLeft { participant, .. } => {
                if !self.is_participant(participant) {
                    return Err(inconsistent(
                        event,
                        format!("«{participant}» não está na sessão"),
                    ));
                }
                self.participants.retain(|p| &p.id != participant);
                self.finished.remove(participant);
                self.ready_for_results.remove(participant);
                self.scene_status.remove(participant);
                self.suggestions.retain(|s| &s.by != participant);
                self.assignments.retain(|_, owner| owner != participant);
                self.offline.remove(participant);
                self.final_ready.remove(participant);
                self.final_progress.remove(participant);
                self.ready_to_watch.remove(participant);
            }
            Event::StateChanged { from, to } => {
                if *from != self.state {
                    return Err(inconsistent(
                        event,
                        format!(
                            "estado atual é {:?}, evento parte de {:?}",
                            self.state, from
                        ),
                    ));
                }
                self.state = *to;
            }
            Event::CharacterAssigned {
                character,
                participant,
            } => {
                if self.character(character).is_none() {
                    return Err(inconsistent(
                        event,
                        format!("personagem «{character}» não existe"),
                    ));
                }
                if !self.is_participant(participant) {
                    return Err(inconsistent(
                        event,
                        format!("«{participant}» não está na sessão"),
                    ));
                }
                self.assignments
                    .insert(character.clone(), participant.clone());
            }
            Event::CharacterReleased { character, .. } => {
                if self.assignments.remove(character).is_none() {
                    return Err(inconsistent(
                        event,
                        format!("personagem «{character}» sem dono"),
                    ));
                }
            }
            Event::CharacterExcluded { character } => {
                self.excluded.insert(character.clone());
            }
            Event::CharacterIncluded { character } => {
                self.excluded.remove(character);
            }
            Event::TakeDelivered { take } => {
                self.takes.push(take.clone());
            }
            Event::ParticipantFinished { participant } => {
                self.finished.insert(participant.clone());
            }
            Event::SessionConsolidated { report } => {
                self.consolidation = Some(report.clone());
            }
            Event::SceneStatusChanged {
                participant,
                status,
            } => {
                if !self.is_participant(participant) {
                    return Err(inconsistent(
                        event,
                        format!("«{participant}» não está na sessão"),
                    ));
                }
                self.scene_status.insert(participant.clone(), *status);
            }
            Event::SceneChanged { script, ready } => {
                self.script = script.clone();
                self.assignments.clear();
                self.excluded.clear();
                self.finished.clear();
                self.takes.clear();
                self.consolidation = None;
                self.premiere_plays = 0;
                self.ready_for_results.clear();
                self.final_ready.clear();
                self.final_progress.clear();
                self.ready_to_watch.clear();
                self.suggestions
                    .retain(|s| s.scene != script.scene || s.version != script.version);
                for p in &self.participants {
                    let tem = p.id == self.host || ready.contains(&p.id);
                    self.scene_status.insert(
                        p.id.clone(),
                        crate::SceneStatus {
                            ready: tem,
                            progress: if tem { 100 } else { 0 },
                        },
                    );
                }
            }
            Event::RoundRestarted => {
                // de volta ao lobby: personagens livres (outros podem dublar ou assistir)
                self.assignments.clear();
                self.excluded.clear();
                self.finished.clear();
                self.takes.clear();
                self.consolidation = None;
                self.premiere_plays = 0;
                self.ready_for_results.clear();
                self.final_ready.clear();
                self.final_progress.clear();
                self.ready_to_watch.clear();
            }
            Event::SceneSuggested { suggestion } => {
                self.suggestions
                    .retain(|s| !(s.scene == suggestion.scene && s.version == suggestion.version));
                self.suggestions.push(suggestion.clone());
                if self.suggestions.len() > 20 {
                    self.suggestions.remove(0);
                }
            }
            Event::PremierePlayed { .. } => {
                self.premiere_plays = self.premiere_plays.saturating_add(1);
            }
            Event::ParticipantReadyForResults { participant } => {
                if !self.is_participant(participant) {
                    return Err(inconsistent(
                        event,
                        format!("«{participant}» não está na sessão"),
                    ));
                }
                self.ready_for_results.insert(participant.clone());
            }
            Event::PresenceChanged {
                participant,
                online,
            } => {
                if !self.is_participant(participant) && !self.is_spectator(participant) {
                    return Err(inconsistent(
                        event,
                        format!("«{participant}» não está na sessão"),
                    ));
                }
                if *online {
                    self.offline.remove(participant);
                } else {
                    self.offline.insert(participant.clone());
                }
            }
            Event::FinalReady { participant } => {
                self.final_ready.insert(participant.clone());
                self.final_progress.remove(participant);
            }
            Event::FinalProgressChanged {
                participant,
                progress,
            } => {
                self.final_progress.insert(participant.clone(), *progress);
            }
            Event::ParticipantReadyToWatch { participant } => {
                if !self.is_participant(participant) {
                    return Err(inconsistent(
                        event,
                        format!("«{participant}» não está na sessão"),
                    ));
                }
                self.ready_to_watch.insert(participant.clone());
            }
            Event::AvatarChanged {
                participant,
                avatar,
            } => {
                let Some(p) = self
                    .participants
                    .iter_mut()
                    .chain(self.spectators.iter_mut())
                    .find(|p| &p.id == participant)
                else {
                    return Err(inconsistent(
                        event,
                        format!("«{participant}» não está na sessão"),
                    ));
                };
                p.avatar = avatar.clone();
            }
        }
        self.applied_events += 1;
        Ok(())
    }

    pub fn view(&self) -> SessionView {
        SessionView {
            session_id: self.session_id.clone(),
            protocol_version: PROTOCOL_VERSION,
            scene: self.script.scene.clone(),
            state: self.state,
            host: self.host.clone(),
            participants: self.participants.clone(),
            spectators: self.spectators.clone(),
            assignments: self.assignments.clone(),
            max_participants: self.max_participants,
            excluded: self.excluded.clone(),
            finished: self.finished.clone(),
            takes: self.takes.clone(),
            consolidation: self.consolidation.clone(),
            applied_events: self.applied_events,
            premiere_plays: self.premiere_plays,
            ready_for_results: self.ready_for_results.clone(),
            script: self.script.clone(),
            scene_status: self.scene_status.clone(),
            suggestions: self.suggestions.clone(),
            offline: self.offline.clone(),
            final_ready: self.final_ready.clone(),
            final_progress: self.final_progress.clone(),
            ready_to_watch: self.ready_to_watch.clone(),
        }
    }
}
