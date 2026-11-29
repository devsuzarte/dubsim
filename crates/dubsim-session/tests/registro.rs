//! RF-SES-12: registro de eventos da sessão em JSON Lines, sem áudio.

mod common;

use common::*;
use dubsim_domain::Script;
use dubsim_session::{
    read_log, Command, Event, EventLog, HostSession, LogEntry, LogRecord, RejectionCode,
    SessionConfig, SessionState,
};

/// Sessão de dois jogadores concluída, com recusas e entregas, registrada no log.
fn concluded_session_log() -> Vec<u8> {
    let (mut host, initial) = HostSession::new(
        sid(),
        Script::demo(),
        p(HOST),
        "Host",
        SessionConfig::multiplayer(),
    );
    let mut log = EventLog::new(Vec::new(), sid());
    log.events(1_000, &initial).unwrap();
    let mut t = 1_000;
    let commands = [
        (ANA, join(ANA, "Ana")),
        (ANA, Command::StartRecording), // recusado: estado
        (HOST, Command::StartCharacterSelection),
        (HOST, claim("capita")),
        (ANA, claim("capita")), // recusado: já tem dono
        (ANA, claim("piloto")),
        (HOST, Command::StartRecording),
        (HOST, take("f1", "t1", HOST, 1)),
        (HOST, take("f2", "t2", ANA, 2)),
        (HOST, Command::EndRecording),
        (HOST, Command::ConcludeReview),
        (HOST, Command::Close),
    ];
    for (from, cmd) in commands {
        t += 250;
        let result = host.handle(&p(from), cmd.clone());
        log.record(t, &p(from), &cmd, &result).unwrap();
    }
    log.flush().unwrap();
    assert_eq!(log.session_id(), &sid());
    log.into_inner()
}

fn events(records: &[LogRecord]) -> impl Iterator<Item = &Event> {
    records.iter().filter_map(|r| match &r.entry {
        LogEntry::Event { event } => Some(event),
        _ => None,
    })
}

#[test]
fn rf_ses_12_log_apos_sessao() {
    let bytes = concluded_session_log();
    let records = read_log(&bytes[..]).unwrap();

    // Sequência de estados.
    assert_eq!(
        states_from_events(events(&records)),
        vec![
            SessionState::Lobby,
            SessionState::CharacterSelection,
            SessionState::Recording,
            SessionState::Consolidation,
            SessionState::Review,
            SessionState::Results,
            SessionState::Closed,
        ]
    );

    // Comandos recusados, com código.
    let rejected: Vec<_> = records
        .iter()
        .filter_map(|r| match &r.entry {
            LogEntry::CommandRejected {
                from,
                command,
                code,
                message,
            } => Some((from.as_str(), command.name(), *code, message.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(rejected.len(), 2);
    assert_eq!(rejected[0].0, ANA);
    assert_eq!(rejected[0].1, "start_recording");
    assert_eq!(rejected[0].2, RejectionCode::InvalidState);
    assert_eq!(rejected[1].1, "claim_character");
    assert_eq!(rejected[1].2, RejectionCode::CharacterTaken);
    assert!(!rejected[1].3.is_empty());

    // Entregas de takes.
    let delivered: Vec<_> = events(&records)
        .filter_map(|e| match e {
            Event::TakeDelivered { take } => Some((take.line.as_str(), take.take.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(delivered, vec![("f1", "t1"), ("f2", "t2")]);

    // Comandos aceitos também aparecem.
    let accepted = records
        .iter()
        .filter(|r| matches!(r.entry, LogEntry::CommandAccepted { .. }))
        .count();
    assert_eq!(accepted, 10);

    // Carimbos fornecidos pelo chamador, em ordem, e sessão em todas as linhas.
    assert_eq!(records[0].at_ms, 1_000);
    assert!(records.windows(2).all(|w| w[0].at_ms <= w[1].at_ms));
    assert!(records.iter().all(|r| r.session_id == sid()));
}

#[test]
fn rf_ses_12_log_e_json_lines_com_campos_estaveis() {
    let bytes = concluded_session_log();
    let text = String::from_utf8(bytes).unwrap();
    for line in text.lines() {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        let kind = v["kind"].as_str().unwrap();
        assert!(
            matches!(kind, "command_accepted" | "command_rejected" | "event"),
            "{kind}"
        );
        assert!(v["at_ms"].is_u64());
        assert_eq!(v["session_id"], "sessao-teste");
        // Ida e volta de cada linha.
        let record: LogRecord = serde_json::from_str(line).unwrap();
        assert_eq!(serde_json::to_value(&record).unwrap(), v);
    }
    let rejected_line = text
        .lines()
        .find(|l| l.contains("command_rejected"))
        .unwrap();
    let v: serde_json::Value = serde_json::from_str(rejected_line).unwrap();
    assert_eq!(v["code"], "invalid_state");
    assert_eq!(v["command"]["type"], "start_recording");
}

#[test]
fn rf_ses_12_log_nao_contem_audio() {
    let text = String::from_utf8(concluded_session_log()).unwrap();
    // Takes aparecem só como referência (fala, id, participante, SHA-256).
    for line in text.lines().filter(|l| l.contains("\"take_delivered\"")) {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        let take = v["event"]["take"].as_object().unwrap();
        let mut keys: Vec<_> = take.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["line", "participant", "sha256", "take"]);
    }
    for line in text.lines() {
        assert!(
            line.len() < 4_096,
            "linha grande demais para um log sem áudio: {}",
            line.len()
        );
        for word in ["\"samples\"", "\"audio\"", "\"pcm\"", "\"wav\""] {
            assert!(!line.contains(word));
        }
    }
}

#[test]
fn rf_ses_12_linha_invalida_e_informada() {
    let err = read_log("{\"at_ms\":1}\n".as_bytes()).unwrap_err();
    assert!(err.to_string().contains("Linha 1"));
    assert!(read_log("\n\n".as_bytes()).unwrap().is_empty());
}
