//! Envelope versionado das mensagens de sessão (RF-SES-07, design D2).
//!
//! Formato JSON: `{ "protocol_version": 1, "session_id": "...", "seq": 7, "payload": {...} }`.
//! Na decodificação, a versão é lida antes do resto, para que uma mensagem de
//! outra versão seja recusada como versão incompatível (e não como JSON malformado).

use dubsim_domain::SessionId;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::{Command, Event, Rejection, RejectionCode, PROTOCOL_VERSION};

/// Envelope de mensagem de sessão.
///
/// `seq` é o número de sequência do remetente. Para eventos do host é a posição
/// do evento no histórico da sessão, começando em 1 (ver
/// [`crate::HostSession::event_envelopes_since`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope<T> {
    pub protocol_version: u32,
    pub session_id: SessionId,
    pub seq: u64,
    pub payload: T,
}

/// Envelope de comando (participante → host).
pub type CommandEnvelope = Envelope<Command>;
/// Envelope de evento (host → participantes).
pub type EventEnvelope = Envelope<Event>;

/// Erro ao decodificar um envelope.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProtocolError {
    #[error(
        "Versão do protocolo incompatível: este aplicativo usa a versão {local} e a mensagem recebida usa a versão {remote}."
    )]
    IncompatibleVersion { local: u32, remote: u32 },
    #[error("Mensagem de sessão malformada: {0}")]
    Malformed(String),
}

impl ProtocolError {
    /// Converte em recusa (para responder ao remetente).
    pub fn to_rejection(&self) -> Rejection {
        let code = match self {
            ProtocolError::IncompatibleVersion { .. } => RejectionCode::IncompatibleVersion,
            ProtocolError::Malformed(_) => RejectionCode::MalformedMessage,
        };
        Rejection::new(code, self.to_string())
    }
}

#[derive(Deserialize)]
struct Header {
    protocol_version: u32,
}

impl<T> Envelope<T> {
    /// Envelope na versão atual do protocolo ([`PROTOCOL_VERSION`]).
    pub fn new(session_id: SessionId, seq: u64, payload: T) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            session_id,
            seq,
            payload,
        }
    }
}

impl<T: Serialize> Envelope<T> {
    /// Serializa em JSON (uma linha).
    pub fn to_json(&self) -> Result<String, ProtocolError> {
        serde_json::to_string(self).map_err(|e| ProtocolError::Malformed(e.to_string()))
    }
}

impl<T: DeserializeOwned> Envelope<T> {
    /// Decodifica um envelope JSON, recusando versão diferente de [`PROTOCOL_VERSION`].
    pub fn from_json(json: &str) -> Result<Self, ProtocolError> {
        let header: Header =
            serde_json::from_str(json).map_err(|e| ProtocolError::Malformed(e.to_string()))?;
        if header.protocol_version != PROTOCOL_VERSION {
            return Err(ProtocolError::IncompatibleVersion {
                local: PROTOCOL_VERSION,
                remote: header.protocol_version,
            });
        }
        serde_json::from_str(json).map_err(|e| ProtocolError::Malformed(e.to_string()))
    }
}

/// Compara a versão do host com a do participante que pede entrada (RF-SES-07).
/// A mensagem de recusa mostra as duas versões.
pub fn check_protocol_version(
    host_version: u32,
    participant_version: u32,
) -> Result<(), Rejection> {
    if host_version == participant_version {
        Ok(())
    } else {
        Err(Rejection::new(
            RejectionCode::IncompatibleVersion,
            format!(
                "Versão do protocolo incompatível: o host usa a versão {host_version} e o participante usa a versão {participant_version}."
            ),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dubsim_domain::{CharacterId, LineId, ParticipantId, TakeId};

    fn sid() -> SessionId {
        SessionId::new("s1")
    }

    fn all_commands() -> Vec<Command> {
        let p = ParticipantId::new("p2");
        let c = CharacterId::new("capita");
        vec![
            Command::Join {
                participant: p.clone(),
                name: "Ana".into(),
                protocol_version: 1,
            },
            Command::Leave,
            Command::Kick { target: p.clone() },
            Command::StartCharacterSelection,
            Command::ClaimCharacter {
                character: c.clone(),
            },
            Command::ReleaseCharacter {
                character: c.clone(),
            },
            Command::AssignCharacter {
                character: c.clone(),
                participant: p.clone(),
            },
            Command::ExcludeCharacter {
                character: c.clone(),
            },
            Command::IncludeCharacter {
                character: c.clone(),
            },
            Command::StartRecording,
            Command::RecordTakeDelivered {
                line: LineId::new("f1"),
                take: TakeId::new("t1"),
                participant: p,
                sha256: "ab".repeat(32),
            },
            Command::FinishRecording,
            Command::EndRecording,
            Command::ConcludeReview,
            Command::Close,
        ]
    }

    #[test]
    fn rf_ses_07_envelope_ida_e_volta_de_todos_os_comandos() {
        for (i, cmd) in all_commands().into_iter().enumerate() {
            let env = Envelope::new(sid(), i as u64, cmd);
            let json = env.to_json().unwrap();
            let back: CommandEnvelope = Envelope::from_json(&json).unwrap();
            assert_eq!(back, env, "ida e volta de {json}");
        }
    }

    #[test]
    fn rf_ses_07_envelope_tem_formato_documentado() {
        let env = Envelope::new(sid(), 3, Command::StartRecording);
        let v: serde_json::Value = serde_json::from_str(&env.to_json().unwrap()).unwrap();
        assert_eq!(
            v,
            serde_json::json!({
                "protocol_version": PROTOCOL_VERSION,
                "session_id": "s1",
                "seq": 3,
                "payload": { "type": "start_recording" }
            })
        );
    }

    #[test]
    fn rf_ses_07_envelope_de_evento_ida_e_volta() {
        let (host, events) = crate::HostSession::single_player(
            sid(),
            dubsim_domain::Script::demo(),
            ParticipantId::new("p1"),
            "Jogador",
        );
        let envs = host.event_envelopes_since(0);
        assert_eq!(envs.len(), events.len());
        for env in envs {
            let json = env.to_json().unwrap();
            let back: EventEnvelope = Envelope::from_json(&json).unwrap();
            assert_eq!(back, env);
        }
    }

    #[test]
    fn rf_ses_07_envelope_de_versao_incompativel_e_recusado_com_as_duas_versoes() {
        // Payload de formato desconhecido: a versão é verificada antes do conteúdo.
        let json =
            r#"{"protocol_version":99,"session_id":"s1","seq":0,"payload":{"type":"algo_novo"}}"#;
        let err = Envelope::<Command>::from_json(json).unwrap_err();
        assert_eq!(
            err,
            ProtocolError::IncompatibleVersion {
                local: PROTOCOL_VERSION,
                remote: 99
            }
        );
        let msg = err.to_string();
        assert!(msg.contains(&format!("versão {PROTOCOL_VERSION}")) && msg.contains("versão 99"));
        assert_eq!(err.to_rejection().code, RejectionCode::IncompatibleVersion);
    }

    #[test]
    fn rf_ses_07_envelope_malformado() {
        assert!(matches!(
            Envelope::<Command>::from_json("{}"),
            Err(ProtocolError::Malformed(_))
        ));
        assert!(matches!(
            Envelope::<Command>::from_json(
                r#"{"protocol_version":1,"session_id":"s1","seq":0,"payload":{"type":"nao_existe"}}"#
            ),
            Err(ProtocolError::Malformed(_))
        ));
    }

    #[test]
    fn rf_ses_07_versoes_diferentes_host_3_participante_2() {
        let r = check_protocol_version(3, 2).unwrap_err();
        assert_eq!(r.code, RejectionCode::IncompatibleVersion);
        assert!(r.message.contains("host usa a versão 3"), "{}", r.message);
        assert!(
            r.message.contains("participante usa a versão 2"),
            "{}",
            r.message
        );
        assert_eq!(check_protocol_version(3, 3), Ok(()));
    }

    #[test]
    fn rejeicao_serializa_codigo_em_snake_case() {
        let r = Rejection::new(RejectionCode::NotAllAssigned, "x");
        assert_eq!(
            serde_json::to_value(&r).unwrap(),
            serde_json::json!({ "code": "not_all_assigned", "message": "x" })
        );
        assert_eq!(RejectionCode::NotAllAssigned.as_str(), "not_all_assigned");
    }
}
