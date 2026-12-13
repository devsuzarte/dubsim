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
        (
            HOST,
            Command::MarkFinalReady {
                participant: p(ANA),
            },
        ),
        (ANA, Command::ReadyToWatch),
        (ANA, Command::FinalProgress { progress: 40 }),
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
            "join"
                | "leave"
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
            "join"
                | "leave"
                | "kick"
                | "conclude_review"
                | "play_premiere"
                | "ready_for_results"
                | "mark_final_ready"
                | "ready_to_watch"
                | "final_progress"
                | "close"
        ),
        S::Results => matches!(name, "join" | "leave" | "kick" | "play_premiere" | "close"),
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

// ---------- sala: cena baixada, troca de cena, nova rodada, indicação (01/12/2026) ----------

#[test]
fn rf_lan_14_gravacao_so_comeca_com_todos_com_a_cena() {
    let mut host = two_players_in(SessionState::CharacterSelection);
    ok(&mut host, HOST, claim("capita"));
    ok(&mut host, ANA, claim("piloto"));
    ok(
        &mut host,
        ANA,
        Command::SceneStatus {
            ready: false,
            progress: 40,
        },
    );
    assert_eq!(host.view().scene_status[&p(ANA)].progress, 40);
    let r = rejected(&mut host, HOST, Command::StartRecording);
    assert_eq!(r.code, RejectionCode::SceneNotReady);
    ok(
        &mut host,
        ANA,
        Command::SceneStatus {
            ready: true,
            progress: 0,
        },
    );
    assert_eq!(host.view().scene_status[&p(ANA)].progress, 100);
    ok(&mut host, HOST, Command::StartRecording);
}

#[test]
fn rf_lan_16_trocar_cena_zera_a_rodada_e_pede_a_cena_nova() {
    let mut host = two_players_in(SessionState::Results);
    let mut nova = dubsim_domain::Script::demo();
    nova.scene = dubsim_domain::SceneId::new("outra-cena");
    nova.version = "abc".into();
    let ev = ok(
        &mut host,
        HOST,
        Command::ChangeScene {
            script: nova,
            ready: vec![],
        },
    );
    assert_eq!(
        states_from_events(&ev),
        vec![SessionState::CharacterSelection]
    );
    let v = host.view();
    assert_eq!(v.script.scene.as_str(), "outra-cena");
    assert!(v.assignments.is_empty());
    assert!(
        !v.scene_status[&p(ANA)].ready,
        "Ana precisa baixar a cena nova"
    );
    assert!(v.scene_status[&p(HOST)].ready);
    // nova rodada só nos resultados e só pelo host
    let r = rejected(&mut host, ANA, Command::NewRound);
    assert!(matches!(
        r.code,
        RejectionCode::InvalidState | RejectionCode::NotHost
    ));
}

#[test]
fn rf_lan_16_nova_rodada_volta_para_a_escolha() {
    let mut host = two_players_in(SessionState::Results);
    assert!(!host.view().assignments.is_empty());
    let ev = ok(&mut host, HOST, Command::NewRound);
    assert_eq!(
        states_from_events(&ev),
        vec![SessionState::CharacterSelection]
    );
    let v = host.view();
    assert!(
        v.assignments.is_empty() && v.excluded.is_empty(),
        "de volta ao lobby os personagens ficam livres"
    );
    assert!(v.finished.is_empty() && v.premiere_plays == 0);
}

#[test]
fn rf_lan_15_indicar_cena() {
    let mut host = two_players_in(SessionState::CharacterSelection);
    let indicar = |cena: &str| Command::SuggestScene {
        scene: dubsim_domain::SceneId::new(cena),
        version: "v1".into(),
        name: "Trailer".into(),
        duration_ms: 42_000,
        characters: 2,
        lines: 5,
    };
    ok(&mut host, ANA, indicar("trailer"));
    ok(&mut host, ANA, indicar("trailer")); // repetida não duplica
    let v = host.view();
    assert_eq!(v.suggestions.len(), 1);
    assert_eq!(v.suggestions[0].by, p(ANA));
    let atual = v.script.scene.to_string();
    let mut mesma = indicar(&atual);
    if let Command::SuggestScene { version, .. } = &mut mesma {
        *version = v.script.version.clone();
    }
    let r = rejected(&mut host, ANA, mesma);
    assert_eq!(r.code, RejectionCode::AlreadyCurrentScene);
}

fn assistir(quem: &str, nome: &str) -> Command {
    Command::Watch {
        participant: p(quem),
        name: nome.into(),
        protocol_version: dubsim_session::PROTOCOL_VERSION,
    }
}

#[test]
fn rf_ses_15_espectador_entra_em_qualquer_fase_e_so_assiste() {
    let mut host = two_players_in(SessionState::Recording);
    let ev = ok(&mut host, "eva", assistir("eva", "Eva"));
    assert_eq!(ev.len(), 1);
    let v = host.view();
    assert_eq!(v.spectators.len(), 1);
    assert!(
        v.participants.iter().all(|x| x.id != p("eva")),
        "não vira participante"
    );
    // não dubla, não pega personagem, não pede nota
    let r = rejected(&mut host, "eva", Command::FinishRecording);
    assert_eq!(r.code, dubsim_session::RejectionCode::SpectatorOnly);
    let r = rejected(&mut host, "eva", claim("capita"));
    assert_eq!(r.code, dubsim_session::RejectionCode::SpectatorOnly);
    // entrar de novo é recusado
    let r = rejected(&mut host, "eva", assistir("eva", "Eva"));
    assert_eq!(r.code, dubsim_session::RejectionCode::AlreadyJoined);
    // sai sem mexer na rodada
    let antes = host.view().assignments.clone();
    ok(&mut host, "eva", Command::Leave);
    let v = host.view();
    assert!(v.spectators.is_empty());
    assert_eq!(v.assignments, antes);
}

#[test]
fn rf_ses_15_espectador_nao_segura_a_nota_nem_a_gravacao() {
    let mut host = two_players_in(SessionState::CharacterSelection);
    ok(&mut host, "eva", assistir("eva", "Eva"));
    // "todos prontos" e "todos pediram a nota" contam só quem dubla
    let v = host.view();
    assert!(!v.scene_status.contains_key(&p("eva")));
    host = two_players_in(SessionState::Review);
    ok(&mut host, "eva", assistir("eva", "Eva"));
    ok(&mut host, HOST, Command::ReadyForResults);
    ok(&mut host, ANA, Command::ReadyForResults);
    assert_eq!(host.view().state, SessionState::Results);
    assert_eq!(
        host.view().spectators.len(),
        1,
        "continua assistindo a nota"
    );
    // o host pode remover o espectador
    ok(&mut host, HOST, Command::Kick { target: p("eva") });
    assert!(host.view().spectators.is_empty());
}

#[test]
fn rf_ses_16_no_lobby_cada_um_escolhe_dublar_ou_assistir() {
    let mut host = two_players_in(SessionState::CharacterSelection);
    ok(&mut host, ANA, claim("capita"));
    // Ana passa a assistir: solta o personagem e sai da lista de quem dubla
    ok(&mut host, ANA, Command::SetRole { spectator: true });
    let v = host.view();
    assert!(v.spectators.iter().any(|x| x.id == p(ANA)));
    assert!(v.participants.iter().all(|x| x.id != p(ANA)));
    assert!(!v.assignments.values().any(|d| d == &p(ANA)));
    // volta a dublar: precisa (re)confirmar que tem a cena
    ok(&mut host, ANA, Command::SetRole { spectator: false });
    let v = host.view();
    assert!(v.participants.iter().any(|x| x.id == p(ANA)));
    assert!(v.scene_status.get(&p(ANA)).is_some_and(|s| !s.ready));
    // o host sempre dubla
    let r = rejected(&mut host, HOST, Command::SetRole { spectator: true });
    assert_eq!(r.code, RejectionCode::HostMustDub);
    // durante a gravação não dá para trocar
    let mut gravando = two_players_in(SessionState::Recording);
    let r = rejected(&mut gravando, ANA, Command::SetRole { spectator: true });
    assert_eq!(r.code, RejectionCode::InvalidState);
}

// ------------------------------------------------------- sala na rede (01/12/2026)

fn gravando_ana_e_host() -> dubsim_session::HostSession {
    let mut host = two_players_with(big_script());
    ok(&mut host, HOST, Command::StartCharacterSelection);
    ok(&mut host, HOST, claim("capita"));
    ok(&mut host, ANA, claim("piloto"));
    ok(&mut host, ANA, claim("radio"));
    ok(&mut host, HOST, Command::StartRecording);
    host
}

#[test]
fn rf_ses_15_quem_nao_tem_personagem_nao_segura_a_consolidacao() {
    let mut host = two_players_with(big_script());
    ok(&mut host, BETO, join(BETO, "Beto"));
    ok(&mut host, HOST, Command::StartCharacterSelection);
    ok(&mut host, HOST, claim("capita"));
    ok(&mut host, ANA, claim("piloto"));
    ok(&mut host, ANA, claim("radio"));
    ok(&mut host, HOST, Command::StartRecording);
    // Beto não pegou personagem: só assiste
    ok(&mut host, ANA, Command::FinishRecording);
    ok(&mut host, HOST, Command::FinishRecording);
    assert_eq!(host.state(), SessionState::Review);
}

#[test]
fn rf_ses_16_presenca_quem_cai_continua_na_sala() {
    let mut host = gravando_ana_e_host();
    let ev = ok(
        &mut host,
        HOST,
        Command::SetPresence {
            participant: p(ANA),
            online: false,
        },
    );
    assert_eq!(ev.len(), 1);
    let v = host.view();
    assert!(v.offline.contains(&p(ANA)));
    assert!(v.participants.iter().any(|x| x.id == p(ANA)));
    assert_eq!(v.assignments.get(&c("piloto")), Some(&p(ANA)));
    // repetir não gera evento; só o host informa
    let ev = ok(
        &mut host,
        HOST,
        Command::SetPresence {
            participant: p(ANA),
            online: false,
        },
    );
    assert!(ev.is_empty());
    let r = rejected(
        &mut host,
        ANA,
        Command::SetPresence {
            participant: p(ANA),
            online: true,
        },
    );
    assert_eq!(r.code, RejectionCode::NotHost);
    ok(
        &mut host,
        HOST,
        Command::SetPresence {
            participant: p(ANA),
            online: true,
        },
    );
    assert!(host.view().offline.is_empty());
}

#[test]
fn rf_ses_17_sala_de_espera_final_e_pronto_para_assistir() {
    let mut host = gravando_ana_e_host();
    ok(&mut host, HOST, Command::EndRecording);
    assert_eq!(host.state(), SessionState::Review);
    ok(&mut host, ANA, Command::FinalProgress { progress: 40 });
    assert_eq!(host.view().final_progress.get(&p(ANA)), Some(&40));
    ok(
        &mut host,
        HOST,
        Command::MarkFinalReady {
            participant: p(ANA),
        },
    );
    ok(&mut host, ANA, Command::ReadyToWatch);
    let v = host.view();
    assert!(v.final_ready.contains(&p(ANA)));
    assert!(
        v.final_progress.is_empty(),
        "quem tem tudo sai do progresso"
    );
    assert!(v.ready_to_watch.contains(&p(ANA)));
    // pronto para assistir não muda o estado: quem começa é o host
    assert_eq!(host.state(), SessionState::Review);
    assert!(ok(&mut host, ANA, Command::ReadyToWatch).is_empty());
    ok(&mut host, HOST, Command::ConcludeReview);
    ok(&mut host, HOST, Command::NewRound);
    let v = host.view();
    assert!(v.final_ready.is_empty() && v.ready_to_watch.is_empty());
}

#[test]
fn rf_ses_18_foto_do_jogador() {
    let mut host = two_players();
    let foto = Some("data:image/png;base64,AAAA".to_string());
    ok(
        &mut host,
        ANA,
        Command::SetAvatar {
            avatar: foto.clone(),
        },
    );
    let v = host.view();
    assert_eq!(
        v.participants
            .iter()
            .find(|x| x.id == p(ANA))
            .unwrap()
            .avatar,
        foto
    );
    let r = rejected(
        &mut host,
        ANA,
        Command::SetAvatar {
            avatar: Some("http://x".into()),
        },
    );
    assert_eq!(r.code, RejectionCode::InvalidAvatar);
}
