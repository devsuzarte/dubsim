//! Estado de aplicação de um ponto (arquivos pendentes, confirmações e fila de
//! eventos), compartilhado pelas implementações local e de teste. A parte de
//! entrega (ordem, confiabilidade, enlaces) fica em cada implementação.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::error::TransportError;
use crate::event::TransportEvent;
use crate::types::{FileId, PeerId, Sha256Digest};

/// Conteúdo de um fluxo ordenado entre dois pontos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Payload {
    Message(Vec<u8>),
    File {
        file_id: FileId,
        bytes: Vec<u8>,
        sha256: Sha256Digest,
    },
    FileAck {
        file_id: FileId,
    },
    FileNack {
        file_id: FileId,
    },
}

impl Payload {
    pub(crate) fn is_file(&self) -> bool {
        matches!(self, Payload::File { .. })
    }

    /// Cópia com um byte alterado (o resumo informado fica igual), para
    /// simular corrupção em trânsito. Uma cópia que já não confere com o
    /// resumo fica como está (corromper duas vezes não pode desfazer a
    /// corrupção).
    pub(crate) fn corrupted(&self) -> Payload {
        match self {
            Payload::File {
                file_id,
                bytes,
                sha256,
            } => {
                if Sha256Digest::of(bytes) != *sha256 {
                    return self.clone();
                }
                let mut bytes = bytes.clone();
                if bytes.is_empty() {
                    bytes.push(0xFF);
                } else {
                    let i = bytes.len() / 2;
                    bytes[i] ^= 0xFF;
                }
                Payload::File {
                    file_id: file_id.clone(),
                    bytes,
                    sha256: *sha256,
                }
            }
            other => other.clone(),
        }
    }
}

struct PendingFile {
    bytes: Vec<u8>,
    sha256: Sha256Digest,
    attempt: u32,
}

/// Estado de um ponto que não depende de como os bytes viajam.
#[derive(Default)]
pub(crate) struct EndpointState {
    events: VecDeque<TransportEvent>,
    pending: BTreeMap<(PeerId, FileId), PendingFile>,
    received_unacked: BTreeSet<(PeerId, FileId)>,
}

impl EndpointState {
    pub(crate) fn push(&mut self, event: TransportEvent) {
        self.events.push_back(event);
    }

    pub(crate) fn drain(&mut self) -> Vec<TransportEvent> {
        self.events.drain(..).collect()
    }

    pub(crate) fn pending_files(&self) -> Vec<(PeerId, FileId)> {
        self.pending.keys().cloned().collect()
    }

    /// Registra um envio de arquivo e devolve o conteúdo a transmitir.
    pub(crate) fn start_file(
        &mut self,
        to: &PeerId,
        file_id: FileId,
        bytes: Vec<u8>,
    ) -> Result<Payload, TransportError> {
        let key = (to.clone(), file_id.clone());
        if self.pending.contains_key(&key) {
            return Err(TransportError::FileAlreadyPending {
                to: to.clone(),
                file_id,
            });
        }
        let sha256 = Sha256Digest::of(&bytes);
        self.pending.insert(
            key,
            PendingFile {
                bytes: bytes.clone(),
                sha256,
                attempt: 1,
            },
        );
        Ok(Payload::File {
            file_id,
            bytes,
            sha256,
        })
    }

    /// Confirma um arquivo recebido íntegro e devolve a confirmação a enviar.
    pub(crate) fn acknowledge(
        &mut self,
        from: &PeerId,
        file_id: &FileId,
    ) -> Result<Payload, TransportError> {
        if self
            .received_unacked
            .remove(&(from.clone(), file_id.clone()))
        {
            Ok(Payload::FileAck {
                file_id: file_id.clone(),
            })
        } else {
            Err(TransportError::UnknownFile {
                from: from.clone(),
                file_id: file_id.clone(),
            })
        }
    }

    /// Processa um conteúdo já entregue em ordem. Devolve a resposta que deve
    /// voltar para `from` pelo fluxo confiável, se houver.
    pub(crate) fn receive(&mut self, from: &PeerId, payload: Payload) -> Option<Payload> {
        match payload {
            Payload::Message(bytes) => {
                self.push(TransportEvent::Message {
                    from: from.clone(),
                    bytes,
                });
                None
            }
            Payload::File {
                file_id,
                bytes,
                sha256,
            } => {
                let actual = Sha256Digest::of(&bytes);
                if actual == sha256 {
                    self.received_unacked
                        .insert((from.clone(), file_id.clone()));
                    self.push(TransportEvent::FileReceived {
                        from: from.clone(),
                        file_id,
                        bytes,
                        sha256,
                    });
                    None
                } else {
                    self.push(TransportEvent::FileRejected {
                        from: from.clone(),
                        file_id: file_id.clone(),
                        expected: sha256,
                        actual,
                    });
                    Some(Payload::FileNack { file_id })
                }
            }
            Payload::FileAck { file_id } => {
                if self
                    .pending
                    .remove(&(from.clone(), file_id.clone()))
                    .is_some()
                {
                    self.push(TransportEvent::FileAcknowledged {
                        to: from.clone(),
                        file_id,
                    });
                }
                None
            }
            Payload::FileNack { file_id } => {
                let pending = self.pending.get_mut(&(from.clone(), file_id.clone()))?;
                pending.attempt += 1;
                let resend = Payload::File {
                    file_id: file_id.clone(),
                    bytes: pending.bytes.clone(),
                    sha256: pending.sha256,
                };
                let attempt = pending.attempt;
                self.push(TransportEvent::FileResent {
                    to: from.clone(),
                    file_id,
                    attempt,
                });
                Some(resend)
            }
        }
    }
}

/// Chave não direcionada de um enlace.
pub(crate) fn link_key(a: &PeerId, b: &PeerId) -> (PeerId, PeerId) {
    if a <= b {
        (a.clone(), b.clone())
    } else {
        (b.clone(), a.clone())
    }
}

/// Trava ignorando envenenamento: o estado continua consistente porque nenhuma
/// operação entra em pânico no meio de uma atualização.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
