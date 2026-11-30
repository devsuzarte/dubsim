//! RF-SES-03: estados e transições da sessão.

mod common;

use common::*;
use dubsim_domain::{ParticipantId, TakeId};
use dubsim_session::{Command, Event, RejectionCode, SessionState};

/// Um exemplar de cada comando, com argumentos plausíveis para a sessão demo.
fn sample_commands() -> Vec<(&'static str, Command)> {
    vec![
        (BETO, join(BETO, "Beto")),
        (ANA, Command::Leave),
        (HOST, Command::Kick { target: p(ANA) }),
        (HOST, Command::StartCharacterSelection),
        (ANA, claim("piloto")),
        (
            ANA,
            Command::ReleaseCharacter {
                character: c("piloto"),
            },
        ),
        (HOST, assign("piloto", ANA)),
        (
            HOST,
            Command::ExcludeCharacter {
                character: c("piloto"),
            },
        ),
        (
            HOST,
            Command::IncludeCharacter {
                character: c("piloto"),
            },
        ),
        (HOST, Command::StartRecording),
        (HOST, take("f2", "t-x", ANA, 9)),
        (ANA, Command::FinishRecording),
        (HOST, Command::EndRecording),
        (HOST, Command::ConcludeReview),
        (ANA, Command::PlayPremiere),
        (ANA, Command::ReadyForResults),
        (HOST, Command::Close),
    ]
}

/// Tabela esperada de comandos permitidos por estado (RF-SES-03).
fn expected_allowed(state: SessionState, cmd: &Command) -> bool {
    use SessionState as S;
    let name = cmd.name();
    match state {
        S::Lobby => matches!(
            name,
            "join" | "leave" | "kick" | "start_character_selection" | "close"
        ),
        S::CharacterSelection => matches!(
            name,
            "join"
                | "leave"
                | "kick"
                | "claim_character"
                | "release_character"
                | "assign_character"
                | "exclude_character"
                | "include_character"
                | "start_recording"
                | "close"
        ),
        S::Recording => matches!(
            name,
            "leave"
                | "kick"
                | "claim_character"
                | "release_character"
                | "assign_character"
                | "exclude_character"
                | "include_character"
                | "record_take_delivered"
                | "finish_recording"
                | "end_recording"
                | "close"
        ),
        S::Consolidation => matches!(name, "leave" | "kick" | "close"),
        S::Review => matches!(
            name,
            "leave" | "kick" | "conclude_review" | "play_premiere" | "ready_for_results" | "close"
        ),
        S::Results => matches!(name, "leave" | "kick" | "play_premiere" | "close"),
        S::Closed => false,
    }
}

#[test]
fn rf_ses_03_gravar_no_lobby() {
    let mut host = two_players();
    assert_eq!(host.state(), SessionState::Lobby);
    for (from, cmd) in [
        (HOST, Command::StartRecording),
        (HOST, take("f1", "t1", HOST, 1)),
        (ANA, Command::FinishRecording),
        (ANA, Command::StartRecording),
    ] {
        let r = rejected(&mut host, from, cmd);
        assert_eq!(r.code, RejectionCode::InvalidState);
        assert!(
            r.message.contains("lobby"),
            "motivo cita o estado: {}",
            r.message
        );
        assert_eq!(host.state(), SessionState::Lobby);
    }
}

#[test]
fn rf_ses_03_tabela_de_comandos_por_estado_bate_com_is_allowed_in() {
    let states = [
        SessionState::Lobby,
        SessionState::CharacterSelection,
        SessionState::Recording,
        SessionState::Consolidation,
        SessionState::Review,
        SessionState::Results,
        SessionState::Closed,
    ];
    for state in states {
        for (_, cmd) in sample_commands() {
            assert_eq!(
                cmd.is_allowed_in(state),
                expected_allowed(state, &cmd),
                "{} em {state:?}",
                cmd.name()
            );
        }
    }
}

#[test]
fn rf_ses_03_comandos_invalidos_por_estado_sao_recusados_sem_mudar_estado() {
    let stable = [
        SessionState::Lobby,
        SessionState::CharacterSelection,
        SessionState::Recording,
        SessionState::Review,
        SessionState::Results,
        SessionState::Closed,
    ];
    let mut checked = 0;
    for state in stable {
        for (from, cmd) in sample_commands() {
            if expected_allowed(state, &cmd) {
                continue;
            }
            let mut host = two_players_in(state);
            let r = rejected(&mut host, from, cmd.clone());
            assert_eq!(
                r.code,
                RejectionCode::InvalidState,
                "{} em {state:?}: {r:?}",
                cmd.name()
            );
            assert!(r.message.contains(state.label_pt()), "{}", r.message);
            assert_eq!(host.state(), state);
            checked += 1;
        }
    }
    assert!(
        checked > 40,
        "matriz cobre os comandos inválidos ({checked})"
    );
}

#[test]
fn rf_ses_03_transicoes_validas_em_ordem() {
    let mut host = two_players();
    let ev = ok(&mut host, HOST, Command::StartCharacterSelection);
    assert_eq!(
        ev,
        vec![Event::StateChanged {
            from: SessionState::Lobby,
            to: SessionState::CharacterSelection
        }]
    );
    ok(&mut host, HOST, claim("capita"));
    ok(&mut host, ANA, claim("piloto"));
    let ev = ok(&mut host, HOST, Command::StartRecording);
    assert_eq!(
        ev,
        vec![Event::StateChanged {
            from: SessionState::CharacterSelection,
            to: SessionState::Recording
        }]
    );
    let ev = ok(&mut host, HOST, Command::EndRecording);
    assert_eq!(
        states_from_events(&ev),
        vec![SessionState::Consolidation, SessionState::Review]
    );
    assert_eq!(host.state(), SessionState::Review);
    let ev = ok(&mut host, HOST, Command::ConcludeReview);
    assert_eq!(
        ev,
        vec![Event::StateChanged {
            from: SessionState::Review,
            to: SessionState::Results
        }]
    );
    let ev = ok(&mut host, HOST, Command::Close);
    assert_eq!(
        ev,
        vec![Event::StateChanged {
            from: SessionState::Results,
            to: SessionState::Closed
        }]
    );

    assert_eq!(
        states_from_events(host.history()),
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

#[test]
fn rf_ses_03_host_encerra_de_qualquer_estado() {
    for state in [
        SessionState::Lobby,
        SessionState::CharacterSelection,
        SessionState::Recording,
        SessionState::Review,
        SessionState::Results,
    ] {
        let mut host = two_players_in(state);
        let ev = ok(&mut host, HOST, Command::Close);
        assert_eq!(
            ev,
            vec![Event::StateChanged {
                from: state,
                to: SessionState::Closed
            }]
        );
    }
}

#[test]
fn rf_ses_03_sessao_encerrada_recusa_todos_os_comandos() {
    let mut host = two_players_in(SessionState::Closed);
    for (from, cmd) in sample_commands() {
        let r = rejected(&mut host, from, cmd);
        assert_eq!(r.code, RejectionCode::InvalidState);
    }
}

#[test]
fn rf_ses_03_remetente_desconhecido_e_recusado() {
    let mut host = two_players();
    let r = rejected(&mut host, "intruso", Command::StartCharacterSelection);
    assert_eq!(r.code, RejectionCode::UnknownParticipant);
}

#[test]
fn rf_ses_03_comando_de_host_por_participante_e_recusado() {
    let mut host = two_players();
    for cmd in [
        Command::StartCharacterSelection,
        Command::Close,
        Command::Kick {
            target: ParticipantId::new(HOST),
        },
    ] {
        let r = rejected(&mut host, ANA, cmd);
        assert_eq!(r.code, RejectionCode::NotHost);
        assert!(r.message.starts_with("Só o host"));
    }
    let mut host = two_players_in(SessionState::Recording);
    let r = rejected(
        &mut host,
        ANA,
        Command::RecordTakeDelivered {
            line: l("f2"),
            take: TakeId::new("t1"),
            participant: p(ANA),
            sha256: sha(1),
        },
    );
    assert_eq!(r.code, RejectionCode::NotHost);
}

// ---------- estreia antes da nota (RF-EXP-08) ----------

#[test]
fn rf_exp_08_estreia_para_todos_e_nota_quando_todos_pedem() {
    let mut host = two_players_in(SessionState::Review);
    // qualquer um toca a estreia para todos; o contador sobe a cada vez
    ok(&mut host, ANA, Command::PlayPremiere);
    ok(&mut host, HOST, Command::PlayPremiere);
    assert_eq!(host.view().premiere_plays, 2);
    // a nota só aparece quando todos pedem
    let ev = ok(&mut host, ANA, Command::ReadyForResults);
    assert_eq!(states_from_events(&ev), Vec::<SessionState>::new());
    assert_eq!(host.state(), SessionState::Review);
    assert!(host.view().ready_for_results.contains(&p(ANA)));
    let r = rejected(&mut host, ANA, Command::ReadyForResults);
    assert_eq!(r.code, RejectionCode::AlreadyReady);
    let ev = ok(&mut host, HOST, Command::ReadyForResults);
    assert_eq!(states_from_events(&ev), vec![SessionState::Results]);
    // nos resultados ainda dá para rever a estreia
    ok(&mut host, ANA, Command::PlayPremiere);
    assert_eq!(host.view().premiere_plays, 3);
}

#[test]
fn rf_exp_08_quem_sai_nao_trava_a_nota() {
    let mut host = two_players_in(SessionState::Review);
    ok(&mut host, HOST, Command::ReadyForResults);
    let ev = ok(&mut host, ANA, Command::Leave);
    assert_eq!(states_from_events(&ev), vec![SessionState::Results]);
}
