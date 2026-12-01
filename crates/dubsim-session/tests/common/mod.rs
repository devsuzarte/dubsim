//! Utilitários compartilhados pelos testes de integração de `dubsim-session`.
#![allow(dead_code)]

use dubsim_domain::{
    Character, CharacterId, Line, LineId, ParticipantId, Script, SessionId, TakeId,
};
use dubsim_session::{
    Command, Event, HostSession, Rejection, SessionConfig, SessionState, PROTOCOL_VERSION,
};

pub const HOST: &str = "host";
pub const ANA: &str = "ana";
pub const BETO: &str = "beto";

pub fn p(s: &str) -> ParticipantId {
    ParticipantId::new(s)
}

pub fn c(s: &str) -> CharacterId {
    CharacterId::new(s)
}

pub fn l(s: &str) -> LineId {
    LineId::new(s)
}

pub fn sid() -> SessionId {
    SessionId::new("sessao-teste")
}

/// SHA-256 fictício (64 dígitos hexadecimais) derivado de `n`.
pub fn sha(n: u8) -> String {
    format!("{n:02x}").repeat(32)
}

pub fn join(who: &str, name: &str) -> Command {
    Command::Join {
        participant: p(who),
        name: name.into(),
        protocol_version: PROTOCOL_VERSION,
    }
}

pub fn claim(ch: &str) -> Command {
    Command::ClaimCharacter { character: c(ch) }
}

pub fn assign(ch: &str, who: &str) -> Command {
    Command::AssignCharacter {
        character: c(ch),
        participant: p(who),
    }
}

pub fn take(line: &str, take: &str, who: &str, n: u8) -> Command {
    Command::RecordTakeDelivered {
        line: l(line),
        take: TakeId::new(take),
        participant: p(who),
        sha256: sha(n),
    }
}

/// Executa e exige aceitação.
#[track_caller]
pub fn ok(host: &mut HostSession, from: &str, cmd: Command) -> Vec<Event> {
    match host.handle(&p(from), cmd.clone()) {
        Ok(events) => events,
        Err(r) => panic!("comando {cmd:?} de {from} recusado: {r:?}"),
    }
}

/// Executa, exige recusa e confere que o estado (view e histórico) não mudou.
#[track_caller]
pub fn rejected(host: &mut HostSession, from: &str, cmd: Command) -> Rejection {
    let before = host.view();
    let history_len = host.history().len();
    let r = match host.handle(&p(from), cmd.clone()) {
        Ok(events) => panic!("comando {cmd:?} de {from} deveria ser recusado; eventos: {events:?}"),
        Err(r) => r,
    };
    assert_eq!(host.view(), before, "recusa não pode alterar o estado");
    assert_eq!(host.history().len(), history_len, "recusa não gera eventos");
    assert!(!r.message.is_empty());
    r
}

/// Sessão multiplayer (limite padrão) com host e Ana, roteiro demo, no lobby.
pub fn two_players() -> HostSession {
    two_players_with(Script::demo())
}

pub fn two_players_with(script: Script) -> HostSession {
    let (mut host, _) =
        HostSession::new(sid(), script, p(HOST), "Host", SessionConfig::multiplayer());
    ok(&mut host, ANA, join(ANA, "Ana"));
    host
}

/// Sessão demo de dois jogadores levada até `state`
/// (host com «capita», Ana com «piloto»). `Consolidation` é transitório: não há
/// como parar nele, então não é aceito aqui.
pub fn two_players_in(state: SessionState) -> HostSession {
    let mut host = two_players();
    let steps: &[SessionState] = &[
        SessionState::Lobby,
        SessionState::CharacterSelection,
        SessionState::Recording,
        SessionState::Review,
        SessionState::Results,
        SessionState::Closed,
    ];
    assert!(steps.contains(&state), "estado {state:?} não é estável");
    for &s in steps {
        if host.state() == state {
            break;
        }
        match s {
            SessionState::Lobby => {
                ok(&mut host, HOST, Command::StartCharacterSelection);
            }
            SessionState::CharacterSelection => {
                ok(&mut host, HOST, claim("capita"));
                ok(&mut host, ANA, claim("piloto"));
                ok(&mut host, HOST, Command::StartRecording);
            }
            SessionState::Recording => {
                ok(&mut host, HOST, Command::EndRecording);
            }
            SessionState::Review => {
                ok(&mut host, HOST, Command::ConcludeReview);
            }
            SessionState::Results => {
                ok(&mut host, HOST, Command::Close);
            }
            _ => unreachable!(),
        }
    }
    assert_eq!(host.state(), state);
    host
}

/// Roteiro maior: «capita» (f1, f3), «piloto» (f2, f4, f5, f6, f7), «radio» (f8).
pub fn big_script() -> Script {
    let ch = |id: &str, name: &str| Character {
        id: c(id),
        name: name.into(),
    };
    let line = |id: &str, who: &str, s: u64| Line {
        id: l(id),
        character: c(who),
        start_ms: s,
        end_ms: s + 1_500,
        text: format!("Texto de {id}"),
    };
    Script {
        scene: dubsim_domain::SceneId::new("teste-grande"),
        version: "1".into(),
        name: String::new(),
        duration_ms: 60_000,
        characters: vec![
            ch("capita", "Capitã"),
            ch("piloto", "Piloto"),
            ch("radio", "Rádio"),
        ],
        lines: vec![
            line("f1", "capita", 1_000),
            line("f2", "piloto", 4_000),
            line("f3", "capita", 7_000),
            line("f4", "piloto", 10_000),
            line("f5", "piloto", 13_000),
            line("f6", "piloto", 16_000),
            line("f7", "piloto", 19_000),
            line("f8", "radio", 22_000),
        ],
    }
}

/// Estados atravessados segundo os eventos (o primeiro é `lobby`, criado por `SessionCreated`).
pub fn states_from_events<'a>(events: impl IntoIterator<Item = &'a Event>) -> Vec<SessionState> {
    let mut out = Vec::new();
    for e in events {
        match e {
            Event::SessionCreated { .. } => out.push(SessionState::Lobby),
            Event::StateChanged { to, .. } => out.push(*to),
            _ => {}
        }
    }
    out
}
