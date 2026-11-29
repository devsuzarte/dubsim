//! Réplica de participante: só aplica eventos confirmados pelo host (RF-SES-04).

use dubsim_domain::{Script, SessionId};

use crate::state::SessionData;
use crate::{Event, EventEnvelope, SessionState, SessionView, PROTOCOL_VERSION};

/// Erro ao aplicar eventos na réplica.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReplicaError {
    #[error("O primeiro evento da sessão deveria ser «session_created», mas chegou «{received}».")]
    MissingSessionCreated { received: String },
    #[error("Evento «session_created» repetido numa sessão já criada.")]
    UnexpectedSessionCreated,
    #[error("Evento «{event}» incoerente com o estado da réplica: {reason}.")]
    Inconsistent { event: String, reason: String },
    #[error("Evento fora de sequência: esperado o número {expected}, chegou o {received}.")]
    SequenceGap { expected: u64, received: u64 },
    #[error("Evento de outra sessão: esperado «{expected}», chegou «{received}».")]
    WrongSession {
        expected: SessionId,
        received: SessionId,
    },
    #[error(
        "Versão do protocolo incompatível: este aplicativo usa a versão {local} e o host usa a versão {remote}."
    )]
    IncompatibleVersion { local: u32, remote: u32 },
}

/// Resultado de [`ReplicaSession::apply_envelope`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyOutcome {
    /// Evento novo, aplicado.
    Applied,
    /// Evento já aplicado antes (duplicado pelo transporte); ignorado.
    Duplicate,
}

/// Cópia do estado da sessão mantida por um participante.
#[derive(Debug, Clone)]
pub struct ReplicaSession {
    data: SessionData,
}

impl ReplicaSession {
    /// Cria a réplica a partir do evento `SessionCreated` (o primeiro do histórico).
    pub fn new(created: &Event) -> Result<Self, ReplicaError> {
        Ok(Self {
            data: SessionData::from_created(created)?,
        })
    }

    /// Cria a réplica aplicando um histórico completo (o primeiro precisa ser
    /// `SessionCreated`). Útil para quem entra depois: o host envia
    /// [`crate::HostSession::history`].
    pub fn from_events<'a>(
        events: impl IntoIterator<Item = &'a Event>,
    ) -> Result<Self, ReplicaError> {
        let mut it = events.into_iter();
        let first = it
            .next()
            .ok_or_else(|| ReplicaError::MissingSessionCreated {
                received: "(nenhum evento)".to_string(),
            })?;
        let mut replica = Self::new(first)?;
        for e in it {
            replica.apply(e)?;
        }
        Ok(replica)
    }

    /// Aplica um evento do host. Em caso de erro o estado não muda.
    pub fn apply(&mut self, event: &Event) -> Result<(), ReplicaError> {
        // `SessionData::apply` verifica antes de mudar: erro não deixa estado parcial.
        self.data.apply(event)
    }

    /// Aplica um envelope de evento numerado pelo host (`seq` = posição no
    /// histórico, começando em 1). Duplicados são ignorados; lacunas são erro.
    pub fn apply_envelope(
        &mut self,
        envelope: &EventEnvelope,
    ) -> Result<ApplyOutcome, ReplicaError> {
        if envelope.protocol_version != PROTOCOL_VERSION {
            return Err(ReplicaError::IncompatibleVersion {
                local: PROTOCOL_VERSION,
                remote: envelope.protocol_version,
            });
        }
        if envelope.session_id != self.data.session_id {
            return Err(ReplicaError::WrongSession {
                expected: self.data.session_id.clone(),
                received: envelope.session_id.clone(),
            });
        }
        let expected = self.data.applied_events + 1;
        if envelope.seq < expected {
            return Ok(ApplyOutcome::Duplicate);
        }
        if envelope.seq > expected {
            return Err(ReplicaError::SequenceGap {
                expected,
                received: envelope.seq,
            });
        }
        self.apply(&envelope.payload)?;
        Ok(ApplyOutcome::Applied)
    }

    /// Fotografia do estado; idêntica à `HostSession::view()` após os mesmos eventos.
    pub fn view(&self) -> SessionView {
        self.data.view()
    }

    pub fn state(&self) -> SessionState {
        self.data.state
    }

    pub fn script(&self) -> &Script {
        &self.data.script
    }

    /// Quantidade de eventos aplicados (o `seq` do último evento).
    pub fn applied_events(&self) -> u64 {
        self.data.applied_events
    }
}
