//! RF-SES-01 e RF-SES-02: modelo único de sessão e single player como sessão de
//! um participante que é o host.

mod common;

use common::*;
use dubsim_domain::Script;
use dubsim_session::{
    new_single_player, read_log, Command, Event, EventLog, HostSession, LogEntry, RejectionCode,
    SessionConfig, SessionState, DEFAULT_MAX_PARTICIPANTS, PROTOCOL_VERSION,
};

#[test]
fn rf_ses_02_single_player_e_sessao_de_um_participante_host() {
    let host = new_single_player(sid(), Script::demo(), p("jogador"), "Jogador");
    let v = host.view();
    assert_eq!(v.state, SessionState::Lobby);
    assert_eq!(v.host, p("jogador"));
    assert_eq!(v.participants.len(), 1);
    assert_eq!(v.participants[0].id, v.host);
    assert_eq!(v.max_participants, 1);
    assert_eq!(v.protocol_version, PROTOCOL_VERSION);
    assert_eq!(host.config(), SessionConfig::single_player());
}

#[test]
fn rf_ses_02_eventos_iniciais_do_single_player() {
    let (host, events) = HostSession::single_player(sid(), Script::demo(), p("jogador"), "Jogador");
    assert_eq!(events.len(), 1);
    assert!(matches!(
        &events[0],
        Event::SessionCreated { host: h, max_participants: 1, protocol_version, .. }
            if h == &p("jogador") && *protocol_version == PROTOCOL_VERSION
    ));
    assert_eq!(host.history(), &events[..]);
    // A função do contrato produz a mesma sessão.
    let same = new_single_player(sid(), Script::demo(), p("jogador"), "Jogador");
    assert_eq!(same.history(), &events[..]);
    assert_eq!(same.view(), host.view());
}

#[test]
fn rf_ses_02_single_player_recusa_segundo_participante() {
    let mut host = new_single_player(sid(), Script::demo(), p(HOST), "Jogador");
    let r = rejected(&mut host, ANA, join(ANA, "Ana"));
    assert_eq!(r.code, RejectionCode::SessionFull);
    assert!(r.message.contains('1'));
}

#[test]
fn rf_ses_01_multiplayer_tem_limite_padrao_de_quatro() {
    assert_eq!(DEFAULT_MAX_PARTICIPANTS, 4);
    assert_eq!(SessionConfig::default(), SessionConfig::multiplayer());
    let (mut host, _) = HostSession::new(
        sid(),
        Script::demo(),
        p(HOST),
        "Host",
        SessionConfig::default(),
    );
    for who in ["a", "b", "c"] {
        ok(&mut host, who, join(who, who));
    }
    assert_eq!(host.view().participants.len(), 4);
    assert_eq!(
        rejected(&mut host, "d", join("d", "d")).code,
        RejectionCode::SessionFull
    );
}

#[test]
fn rf_ses_01_limite_minimo_e_um() {
    let (host, _) = HostSession::new(
        sid(),
        Script::demo(),
        p(HOST),
        "Host",
        SessionConfig {
            max_participants: 0,
        },
    );
    assert_eq!(host.view().max_participants, 1);
}

/// Roda uma cena completa registrando no log e devolve a sequência de estados lida do log.
fn play_to_the_end(two_players: bool) -> Vec<SessionState> {
    let (mut host, initial) = if two_players {
        HostSession::new(
            sid(),
            Script::demo(),
            p(HOST),
            "Host",
            SessionConfig::multiplayer(),
        )
    } else {
        HostSession::single_player(sid(), Script::demo(), p(HOST), "Jogador")
    };
    let mut log = EventLog::new(Vec::new(), sid());
    log.events(0, &initial).unwrap();
    let mut t = 0;
    let mut send = |host: &mut HostSession, from: &str, cmd: Command| {
        t += 10;
        let r = host.handle(&p(from), cmd.clone());
        log.record(t, &p(from), &cmd, &r).unwrap();
        r.unwrap_or_else(|e| panic!("{cmd:?}: {e:?}"));
    };

    if two_players {
        send(&mut host, ANA, join(ANA, "Ana"));
    }
    send(&mut host, HOST, Command::StartCharacterSelection);
    send(&mut host, HOST, claim("capita"));
    let piloto_owner = if two_players { ANA } else { HOST };
    send(&mut host, piloto_owner, claim("piloto"));
    send(&mut host, HOST, Command::StartRecording);
    send(&mut host, HOST, take("f1", "t1", HOST, 1));
    send(&mut host, HOST, take("f2", "t2", piloto_owner, 2));
    send(&mut host, HOST, Command::FinishRecording);
    if two_players {
        send(&mut host, ANA, Command::FinishRecording);
    }
    send(&mut host, HOST, Command::ConcludeReview);
    send(&mut host, HOST, Command::Close);

    let bytes = log.into_inner();
    let records = read_log(&bytes[..]).unwrap();
    states_from_events(records.iter().filter_map(|r| match &r.entry {
        LogEntry::Event { event } => Some(event),
        _ => None,
    }))
}

#[test]
fn rf_ses_02_estados_no_single_player_iguais_ao_multiplayer() {
    let single = play_to_the_end(false);
    let multi = play_to_the_end(true);
    assert_eq!(single, multi);
    assert_eq!(
        single,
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
}
