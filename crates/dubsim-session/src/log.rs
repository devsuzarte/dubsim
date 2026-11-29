//! Registro local da sessão em JSON Lines (RF-SES-12).
//!
//! Cada linha é um [`LogRecord`]: carimbo `at_ms` fornecido pelo chamador (o
//! núcleo não lê relógio do sistema), id da sessão e o que aconteceu — comando
//! aceito, comando recusado (com código) ou evento. Nenhum tipo de sessão
//! carrega amostras de áudio; takes aparecem só como id, fala, participante e
//! SHA-256, então o log nunca contém áudio.

use std::io::{self, BufRead, Write};

use dubsim_domain::{ParticipantId, SessionId};
use serde::{Deserialize, Serialize};

use crate::{Command, Event, Rejection, RejectionCode};

/// Uma linha do log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogRecord {
    /// Carimbo de tempo em milissegundos, fornecido pelo chamador.
    pub at_ms: u64,
    pub session_id: SessionId,
    #[serde(flatten)]
    pub entry: LogEntry,
}

/// Conteúdo de uma linha do log. Em JSON leva o campo `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LogEntry {
    CommandAccepted {
        from: ParticipantId,
        command: Command,
    },
    CommandRejected {
        from: ParticipantId,
        command: Command,
        code: RejectionCode,
        message: String,
    },
    Event {
        event: Event,
    },
}

/// Erro ao ler um log.
#[derive(Debug, thiserror::Error)]
pub enum LogReadError {
    #[error("Erro ao ler o log: {0}")]
    Io(#[from] io::Error),
    #[error("Linha {line} do log inválida: {message}")]
    Parse { line: usize, message: String },
}

/// Escritor do log de uma sessão sobre qualquer `Write` (arquivo, memória).
#[derive(Debug)]
pub struct EventLog<W: Write> {
    writer: W,
    session_id: SessionId,
}

impl<W: Write> EventLog<W> {
    pub fn new(writer: W, session_id: SessionId) -> Self {
        Self { writer, session_id }
    }

    pub fn session_id(&self) -> &SessionId {
        &self.session_id
    }

    fn write_entry(&mut self, at_ms: u64, entry: LogEntry) -> io::Result<()> {
        let record = LogRecord {
            at_ms,
            session_id: self.session_id.clone(),
            entry,
        };
        serde_json::to_writer(&mut self.writer, &record).map_err(io::Error::other)?;
        self.writer.write_all(b"\n")
    }

    pub fn command_accepted(
        &mut self,
        at_ms: u64,
        from: &ParticipantId,
        command: &Command,
    ) -> io::Result<()> {
        self.write_entry(
            at_ms,
            LogEntry::CommandAccepted {
                from: from.clone(),
                command: command.clone(),
            },
        )
    }

    pub fn command_rejected(
        &mut self,
        at_ms: u64,
        from: &ParticipantId,
        command: &Command,
        rejection: &Rejection,
    ) -> io::Result<()> {
        self.write_entry(
            at_ms,
            LogEntry::CommandRejected {
                from: from.clone(),
                command: command.clone(),
                code: rejection.code,
                message: rejection.message.clone(),
            },
        )
    }

    pub fn event(&mut self, at_ms: u64, event: &Event) -> io::Result<()> {
        self.write_entry(
            at_ms,
            LogEntry::Event {
                event: event.clone(),
            },
        )
    }

    pub fn events(&mut self, at_ms: u64, events: &[Event]) -> io::Result<()> {
        events.iter().try_for_each(|e| self.event(at_ms, e))
    }

    /// Registra o resultado de `HostSession::handle`: comando aceito seguido dos
    /// eventos, ou comando recusado com o código.
    pub fn record(
        &mut self,
        at_ms: u64,
        from: &ParticipantId,
        command: &Command,
        result: &Result<Vec<Event>, Rejection>,
    ) -> io::Result<()> {
        match result {
            Ok(events) => {
                self.command_accepted(at_ms, from, command)?;
                self.events(at_ms, events)
            }
            Err(rejection) => self.command_rejected(at_ms, from, command, rejection),
        }
    }

    pub fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }

    pub fn into_inner(self) -> W {
        self.writer
    }
}

/// Lê um log JSON Lines (linhas vazias são ignoradas).
pub fn read_log<R: BufRead>(reader: R) -> Result<Vec<LogRecord>, LogReadError> {
    let mut records = Vec::new();
    for (i, line) in reader.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let record = serde_json::from_str(&line).map_err(|e| LogReadError::Parse {
            line: i + 1,
            message: e.to_string(),
        })?;
        records.push(record);
    }
    Ok(records)
}
