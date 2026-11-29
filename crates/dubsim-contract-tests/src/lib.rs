//! Suíte de contrato da sessão sobre os transportes (tarefa 4.4 da change
//! `setup-project-foundation`; RF-SES-01, RF-SES-04, RF-SES-06, RF-SES-07,
//! RF-SES-08 e RF-SES-11).
//!
//! Este crate liga o núcleo de sessão (`dubsim-session`) a qualquer
//! implementação de [`Transport`] por meio de um pequeno arnês de teste:
//!
//! - [`HostNode`]: mantém a [`HostSession`], recebe comandos, emite eventos
//!   numerados para cada participante e registra takes que chegam íntegros;
//! - [`ParticipantNode`]: mantém uma [`ReplicaSession`] que só aplica eventos;
//! - [`Cluster`]: cria os nós sobre uma [`ContractNetwork`] e bombeia mensagens
//!   até a rede ficar quieta.
//!
//! O formato de fio usado aqui ([`HostMessage`] e `CommandEnvelope` em JSON) é
//! o do arnês de testes. O formato definitivo da LAN é decidido na Fase 6 e
//! deve passar nesta mesma suíte.

use std::collections::BTreeMap;

use dubsim_domain::{LineId, ParticipantId, Script, SessionId, TakeId};
use dubsim_session::{
    Command, CommandEnvelope, Envelope, Event, EventEnvelope, HostSession, Rejection,
    ReplicaSession, SessionConfig, SessionView,
};
use dubsim_transport::contract::ContractNetwork;
use dubsim_transport::{FileId, PeerId, Sha256Digest, Transport, TransportEvent};
use serde::{Deserialize, Serialize};

/// Mensagem do host para um participante.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HostMessage {
    /// Eventos novos, em ordem, numerados pelo host.
    Events {
        /// Envelopes em ordem crescente de `seq`.
        envelopes: Vec<EventEnvelope>,
    },
    /// Comando do participante recusado pelo host.
    Rejected {
        /// `seq` do envelope de comando recusado.
        command_seq: u64,
        /// Motivo da recusa.
        rejection: Rejection,
    },
}

/// Identificador do arquivo de um take no transporte: `"<fala>/<take>"`.
pub fn take_file_id(line: &LineId, take: &TakeId) -> FileId {
    FileId::new(format!("{}/{}", line.as_str(), take.as_str()))
}

fn parse_take_file_id(id: &FileId) -> Option<(LineId, TakeId)> {
    let (line, take) = id.as_str().split_once('/')?;
    Some((LineId::new(line), TakeId::new(take)))
}

fn to_peer(p: &ParticipantId) -> PeerId {
    PeerId::new(p.as_str())
}

fn to_participant(p: &PeerId) -> ParticipantId {
    ParticipantId::new(p.as_str())
}

/// Nó do host: sessão autoritativa + transporte.
pub struct HostNode<T: Transport> {
    /// Sessão do host (fonte da verdade).
    pub session: HostSession,
    transport: T,
    /// Último `seq` de evento enviado a cada par.
    sent_seq: BTreeMap<PeerId, u64>,
    /// Takes guardados "em disco" pelo host (bytes por arquivo).
    pub stored_takes: BTreeMap<FileId, Vec<u8>>,
    /// Arquivos recusados por hash inválido.
    pub rejected_files: u32,
}

impl<T: Transport> HostNode<T> {
    fn new(session: HostSession, transport: T) -> Self {
        Self {
            session,
            transport,
            sent_seq: BTreeMap::new(),
            stored_takes: BTreeMap::new(),
            rejected_files: 0,
        }
    }

    /// Executa um comando do próprio host (sem passar pela rede).
    pub fn command(&mut self, cmd: Command) -> Result<Vec<Event>, Rejection> {
        let host = self.session.host().clone();
        self.session.handle(&host, cmd)
    }

    fn is_participant(&self, peer: &PeerId) -> bool {
        let id = to_participant(peer);
        self.session.view().participants.iter().any(|p| p.id == id)
    }

    /// Processa eventos do transporte e envia eventos pendentes.
    /// Devolve quantos itens foram tratados.
    fn step(&mut self) -> usize {
        let events = self.transport.poll();
        let n = events.len();
        for ev in events {
            match ev {
                TransportEvent::Message { from, bytes } => self.on_message(&from, &bytes),
                TransportEvent::FileReceived {
                    from,
                    file_id,
                    bytes,
                    sha256,
                } => self.on_file(&from, file_id, bytes, sha256),
                TransportEvent::FileRejected { .. } => self.rejected_files += 1,
                _ => {}
            }
        }
        n + self.flush_events()
    }

    fn on_message(&mut self, from: &PeerId, bytes: &[u8]) {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return;
        };
        let envelope = match CommandEnvelope::from_json(text) {
            Ok(env) => env,
            Err(err) => {
                // Versão incompatível ou mensagem malformada (RF-SES-07).
                let seq = serde_json::from_str::<serde_json::Value>(text)
                    .ok()
                    .and_then(|v| v.get("seq").and_then(|s| s.as_u64()))
                    .unwrap_or(0);
                self.reply(from, seq, err.to_rejection());
                return;
            }
        };
        let seq = envelope.seq;
        let sender = to_participant(from);
        if let Err(rejection) = self.session.handle_envelope(&sender, envelope) {
            self.reply(from, seq, rejection);
        }
        // Quem fala com o host passa a receber eventos desde o primeiro,
        // assim que for participante.
        self.sent_seq.entry(from.clone()).or_insert(0);
    }

    fn on_file(&mut self, from: &PeerId, file_id: FileId, bytes: Vec<u8>, sha: Sha256Digest) {
        // Guardar de forma durável antes de confirmar (RF-SES-08, ADR-0007).
        self.stored_takes.insert(file_id.clone(), bytes);
        self.transport
            .acknowledge_file(from, &file_id)
            .expect("arquivo recebido íntegro pode ser confirmado");
        if let Some((line, take)) = parse_take_file_id(&file_id) {
            let _ = self.command(Command::RecordTakeDelivered {
                line,
                take,
                participant: to_participant(from),
                sha256: sha.to_hex(),
            });
        }
    }

    fn reply(&mut self, to: &PeerId, command_seq: u64, rejection: Rejection) {
        let msg = HostMessage::Rejected {
            command_seq,
            rejection,
        };
        let bytes = serde_json::to_vec(&msg).expect("mensagem serializável");
        let _ = self.transport.send(to, bytes);
    }

    /// Envia a cada participante os eventos que ele ainda não recebeu.
    fn flush_events(&mut self) -> usize {
        let peers: Vec<PeerId> = self.sent_seq.keys().cloned().collect();
        let mut sent = 0;
        for peer in peers {
            if !self.is_participant(&peer) {
                continue;
            }
            let after = self.sent_seq[&peer];
            let envelopes = self.session.event_envelopes_since(after);
            if envelopes.is_empty() {
                continue;
            }
            let last = envelopes.last().map(|e| e.seq).unwrap_or(after);
            let bytes = serde_json::to_vec(&HostMessage::Events { envelopes })
                .expect("eventos serializáveis");
            if self.transport.send(&peer, bytes).is_ok() {
                self.sent_seq.insert(peer, last);
                sent += 1;
            }
        }
        sent
    }
}

/// Nó de participante: réplica + transporte.
pub struct ParticipantNode<T: Transport> {
    /// Identificador do participante.
    pub id: ParticipantId,
    transport: T,
    host: PeerId,
    session_id: SessionId,
    next_seq: u64,
    /// Réplica do estado (existe depois do primeiro evento recebido).
    pub replica: Option<ReplicaSession>,
    /// Recusas recebidas do host, na ordem.
    pub rejections: Vec<Rejection>,
    /// Versão de protocolo usada nos envelopes enviados (testes de RF-SES-07).
    pub protocol_version: u32,
}

impl<T: Transport> ParticipantNode<T> {
    /// Envia um comando ao host.
    pub fn send(&mut self, cmd: Command) {
        self.next_seq += 1;
        let mut env: CommandEnvelope = Envelope::new(self.session_id.clone(), self.next_seq, cmd);
        env.protocol_version = self.protocol_version;
        let json = env.to_json().expect("comando serializável");
        self.transport
            .send(&self.host, json.into_bytes())
            .expect("host conhecido");
    }

    /// Pede para entrar na sessão.
    pub fn join(&mut self, name: &str) {
        let participant = self.id.clone();
        let protocol_version = self.protocol_version;
        self.send(Command::Join {
            participant,
            name: name.into(),
            protocol_version,
        });
    }

    /// Envia o arquivo de um take ao host (entrega confirmada, RF-SES-08).
    pub fn send_take(&mut self, line: &LineId, take: &TakeId, bytes: Vec<u8>) {
        self.transport
            .send_file(&self.host, take_file_id(line, take), bytes)
            .expect("envio de take aceito pelo transporte");
    }

    /// Arquivos ainda sem confirmação do host.
    pub fn pending_files(&self) -> Vec<(PeerId, FileId)> {
        self.transport.pending_files()
    }

    /// Fotografia da réplica.
    pub fn view(&self) -> Option<SessionView> {
        self.replica.as_ref().map(|r| r.view())
    }

    fn step(&mut self) -> usize {
        let events = self.transport.poll();
        let n = events.len();
        for ev in events {
            if let TransportEvent::Message { from, bytes } = ev {
                if from != self.host {
                    continue;
                }
                match serde_json::from_slice::<HostMessage>(&bytes) {
                    Ok(HostMessage::Events { envelopes }) => {
                        for env in envelopes {
                            self.apply(env);
                        }
                    }
                    Ok(HostMessage::Rejected { rejection, .. }) => self.rejections.push(rejection),
                    Err(_) => {}
                }
            }
        }
        n
    }

    fn apply(&mut self, env: EventEnvelope) {
        match &mut self.replica {
            None => {
                if env.seq == 1 {
                    self.replica =
                        Some(ReplicaSession::new(&env.payload).expect("primeiro evento válido"));
                }
            }
            Some(replica) => {
                replica
                    .apply_envelope(&env)
                    .expect("eventos do host chegam em ordem e coerentes");
            }
        }
    }
}

/// Conjunto host + participantes sobre uma rede de contrato.
pub struct Cluster<N: ContractNetwork> {
    /// Rede usada (local ou de teste).
    pub net: N,
    /// Nó do host.
    pub host: HostNode<N::Transport>,
    /// Participantes, na ordem de criação.
    pub participants: Vec<ParticipantNode<N::Transport>>,
}

impl<N: ContractNetwork> Cluster<N> {
    /// Cria a sessão multiplayer com o host `host_id` e os participantes
    /// indicados (ainda fora da sessão: cada um precisa chamar `join`).
    pub fn new(mut net: N, script: Script, host_id: &str, participant_ids: &[&str]) -> Self {
        let session_id = SessionId::new("sessao-contrato");
        let host_pid = ParticipantId::new(host_id);
        let host_peer = to_peer(&host_pid);
        let host_transport = net.create_endpoint(&host_peer);
        let (session, _) = HostSession::new(
            session_id.clone(),
            script,
            host_pid,
            "Host",
            SessionConfig::multiplayer(),
        );
        let host = HostNode::new(session, host_transport);
        let participants = participant_ids
            .iter()
            .map(|id| {
                let pid = ParticipantId::new(*id);
                let transport = net.create_endpoint(&to_peer(&pid));
                ParticipantNode {
                    id: pid,
                    transport,
                    host: host_peer.clone(),
                    session_id: session_id.clone(),
                    next_seq: 0,
                    replica: None,
                    rejections: Vec::new(),
                    protocol_version: dubsim_session::PROTOCOL_VERSION,
                }
            })
            .collect();
        Self {
            net,
            host,
            participants,
        }
    }

    /// Bombeia a rede até nenhum nó ter mais nada a processar.
    pub fn pump(&mut self) {
        let mut quiet_rounds = 0;
        for _ in 0..10_000 {
            self.net.settle();
            let mut work = self.host.step();
            for p in &mut self.participants {
                work += p.step();
            }
            if work == 0 {
                quiet_rounds += 1;
                if quiet_rounds >= 2 {
                    return;
                }
            } else {
                quiet_rounds = 0;
            }
        }
        panic!("a rede não estabilizou em 10.000 rodadas");
    }

    /// Participante pelo índice.
    pub fn p(&mut self, i: usize) -> &mut ParticipantNode<N::Transport> {
        &mut self.participants[i]
    }

    /// Verdadeiro se cada participante que está na sessão tem a mesma
    /// fotografia do host (RF-SES-04).
    pub fn converged(&self) -> bool {
        let host = self.host.session.view();
        self.participants
            .iter()
            .filter(|p| host.participants.iter().any(|v| v.id == p.id))
            .all(|p| p.view().as_ref() == Some(&host))
    }
}
