//! RF-SES-01, RF-SES-04 e RF-SES-05: modelo único, host autoritativo e
//! atribuição de personagens.

mod common;

use common::*;
use dubsim_domain::Script;
use dubsim_session::{
    Command, Event, HostSession, RejectionCode, ReplicaSession, SessionConfig, SessionState,
};

fn in_selection() -> HostSession {
    let mut host = two_players();
    ok(&mut host, HOST, Command::StartCharacterSelection);
    host
}

#[test]
fn rf_ses_05_personagem_sem_dono_bloqueia_gravacao() {
    let mut host = in_selection();
    ok(&mut host, HOST, claim("capita"));
    let r = rejected(&mut host, HOST, Command::StartRecording);
    assert_eq!(r.code, RejectionCode::NotAllAssigned);
    assert!(
        r.message.contains("Piloto"),
        "host vê qual personagem falta: {}",
        r.message
    );
    assert!(r.message.contains("piloto"));
    assert!(
        !r.message.contains("Capitã"),
        "só o que falta aparece: {}",
        r.message
    );
    assert_eq!(host.state(), SessionState::CharacterSelection);
}

#[test]
fn rf_ses_05_lista_todos_os_personagens_que_faltam() {
    let mut host = two_players_with(big_script());
    ok(&mut host, HOST, Command::StartCharacterSelection);
    ok(&mut host, ANA, claim("piloto"));
    let r = rejected(&mut host, HOST, Command::StartRecording);
    assert_eq!(r.code, RejectionCode::NotAllAssigned);
    assert!(
        r.message.contains("Capitã") && r.message.contains("Rádio"),
        "{}",
        r.message
    );
}

#[test]
fn rf_ses_05_personagem_fora_da_sessao_libera_gravacao() {
    let mut host = in_selection();
    ok(&mut host, HOST, claim("capita"));
    let ev = ok(
        &mut host,
        HOST,
        Command::ExcludeCharacter {
            character: c("piloto"),
        },
    );
    assert_eq!(
        ev,
        vec![Event::CharacterExcluded {
            character: c("piloto")
        }]
    );
    assert!(host.view().excluded.contains(&c("piloto")));
    ok(&mut host, HOST, Command::StartRecording);
    assert_eq!(host.state(), SessionState::Recording);
}

#[test]
fn rf_ses_05_personagem_excluido_nao_pode_ser_escolhido_ate_ser_incluido() {
    let mut host = in_selection();
    ok(
        &mut host,
        HOST,
        Command::ExcludeCharacter {
            character: c("piloto"),
        },
    );
    assert_eq!(
        rejected(&mut host, ANA, claim("piloto")).code,
        RejectionCode::CharacterExcluded
    );
    assert_eq!(
        rejected(
            &mut host,
            HOST,
            Command::ExcludeCharacter {
                character: c("piloto")
            }
        )
        .code,
        RejectionCode::CharacterExcluded
    );
    ok(
        &mut host,
        HOST,
        Command::IncludeCharacter {
            character: c("piloto"),
        },
    );
    assert_eq!(
        rejected(
            &mut host,
            HOST,
            Command::IncludeCharacter {
                character: c("piloto")
            }
        )
        .code,
        RejectionCode::CharacterNotExcluded
    );
    ok(&mut host, ANA, claim("piloto"));
}

#[test]
fn rf_ses_05_nao_exclui_personagem_com_dono() {
    let mut host = in_selection();
    ok(&mut host, ANA, claim("piloto"));
    let r = rejected(
        &mut host,
        HOST,
        Command::ExcludeCharacter {
            character: c("piloto"),
        },
    );
    assert_eq!(r.code, RejectionCode::CharacterTaken);
    assert!(r.message.contains("Ana"));
}

#[test]
fn rf_ses_05_todos_os_personagens_excluidos_nao_inicia_gravacao() {
    let mut host = in_selection();
    ok(
        &mut host,
        HOST,
        Command::ExcludeCharacter {
            character: c("capita"),
        },
    );
    ok(
        &mut host,
        HOST,
        Command::ExcludeCharacter {
            character: c("piloto"),
        },
    );
    assert_eq!(
        rejected(&mut host, HOST, Command::StartRecording).code,
        RejectionCode::NoCharacterAssigned
    );
}

#[test]
fn rf_ses_05_personagem_com_no_maximo_um_dono() {
    let mut host = in_selection();
    ok(&mut host, ANA, claim("piloto"));
    let r = rejected(&mut host, HOST, claim("piloto"));
    assert_eq!(r.code, RejectionCode::CharacterTaken);
    assert!(
        r.message.contains("Piloto") && r.message.contains("Ana"),
        "{}",
        r.message
    );
    // Nem o host atribui por cima de outro dono: precisa liberar antes.
    assert_eq!(
        rejected(&mut host, HOST, assign("piloto", HOST)).code,
        RejectionCode::CharacterTaken
    );
    assert_eq!(
        rejected(&mut host, ANA, claim("piloto")).code,
        RejectionCode::AlreadyOwner
    );
    assert_eq!(host.view().assignments.get(&c("piloto")), Some(&p(ANA)));
}

#[test]
fn rf_ses_05_jogador_com_varios_personagens() {
    let mut host = in_selection();
    ok(&mut host, ANA, claim("capita"));
    ok(&mut host, ANA, claim("piloto"));
    let v = host.view();
    assert_eq!(v.assignments.get(&c("capita")), Some(&p(ANA)));
    assert_eq!(v.assignments.get(&c("piloto")), Some(&p(ANA)));
    ok(&mut host, HOST, Command::StartRecording);
}

#[test]
fn rf_ses_05_host_atribui_personagem() {
    let mut host = in_selection();
    let ev = ok(&mut host, HOST, assign("capita", ANA));
    assert_eq!(
        ev,
        vec![Event::CharacterAssigned {
            character: c("capita"),
            participant: p(ANA)
        }]
    );
    assert_eq!(
        rejected(&mut host, ANA, assign("piloto", ANA)).code,
        RejectionCode::NotHost
    );
    assert_eq!(
        rejected(&mut host, HOST, assign("piloto", "ninguem")).code,
        RejectionCode::UnknownParticipant
    );
    assert_eq!(
        rejected(&mut host, HOST, assign("fantasma", ANA)).code,
        RejectionCode::UnknownCharacter
    );
}

#[test]
fn rf_ses_05_liberar_e_reatribuir() {
    let mut host = in_selection();
    ok(&mut host, ANA, claim("piloto"));
    // Só o dono ou o host liberam.
    ok(&mut host, BETO, join(BETO, "Beto"));
    assert_eq!(
        rejected(
            &mut host,
            BETO,
            Command::ReleaseCharacter {
                character: c("piloto")
            }
        )
        .code,
        RejectionCode::NotCharacterOwner
    );
    let ev = ok(
        &mut host,
        ANA,
        Command::ReleaseCharacter {
            character: c("piloto"),
        },
    );
    assert_eq!(
        ev,
        vec![Event::CharacterReleased {
            character: c("piloto"),
            participant: p(ANA)
        }]
    );
    assert_eq!(
        rejected(
            &mut host,
            ANA,
            Command::ReleaseCharacter {
                character: c("piloto")
            }
        )
        .code,
        RejectionCode::CharacterNotAssigned
    );
    ok(&mut host, BETO, claim("piloto"));
    // O host libera o personagem de outro participante.
    let ev = ok(
        &mut host,
        HOST,
        Command::ReleaseCharacter {
            character: c("piloto"),
        },
    );
    assert_eq!(
        ev,
        vec![Event::CharacterReleased {
            character: c("piloto"),
            participant: p(BETO)
        }]
    );
    ok(&mut host, HOST, assign("piloto", ANA));
    assert_eq!(host.view().assignments.get(&c("piloto")), Some(&p(ANA)));
}

#[test]
fn rf_ses_05_personagem_inexistente() {
    let mut host = in_selection();
    let r = rejected(&mut host, ANA, claim("fantasma"));
    assert_eq!(r.code, RejectionCode::UnknownCharacter);
    assert!(r.message.contains("fantasma"));
}

#[test]
fn rf_ses_04_comandos_concorrentes() {
    let (mut host, created) = HostSession::new(
        sid(),
        Script::demo(),
        p(HOST),
        "Host",
        SessionConfig::multiplayer(),
    );
    let mut replica_ana = ReplicaSession::new(&created[0]).unwrap();
    let mut replica_beto = ReplicaSession::new(&created[0]).unwrap();
    let mut deliver = |events: &[Event]| {
        for e in events {
            replica_ana.apply(e).unwrap();
            replica_beto.apply(e).unwrap();
        }
    };
    deliver(&ok(&mut host, ANA, join(ANA, "Ana")));
    deliver(&ok(&mut host, BETO, join(BETO, "Beto")));
    deliver(&ok(&mut host, HOST, Command::StartCharacterSelection));

    // Os dois pedidos chegam "ao mesmo tempo"; o host os serializa na ordem de chegada.
    let first = host.handle(&p(BETO), claim("capita"));
    let second = host.handle(&p(ANA), claim("capita"));
    let accepted = first.expect("primeiro pedido aceito");
    let refused = second.expect_err("segundo pedido recusado");
    assert_eq!(refused.code, RejectionCode::CharacterTaken);
    deliver(&accepted);

    for v in [host.view(), replica_ana.view(), replica_beto.view()] {
        assert_eq!(v.assignments.get(&c("capita")), Some(&p(BETO)));
    }
    assert_eq!(replica_ana.view(), host.view());
    assert_eq!(replica_beto.view(), host.view());
}

#[test]
fn rf_ses_01_mesma_regra_nos_dois_modos() {
    // Local (mesmo computador, 2 jogadores) e LAN (limite padrão) usam o mesmo núcleo;
    // só a configuração e o transporte mudam.
    let run = |config: SessionConfig| {
        let (mut host, _) = HostSession::new(sid(), Script::demo(), p(HOST), "Host", config);
        ok(&mut host, ANA, join(ANA, "Ana"));
        ok(&mut host, HOST, Command::StartCharacterSelection);
        ok(&mut host, ANA, claim("piloto"));
        rejected(&mut host, HOST, claim("piloto"))
    };
    let local = run(SessionConfig {
        max_participants: 2,
    });
    let lan = run(SessionConfig::multiplayer());
    assert_eq!(local.code, RejectionCode::CharacterTaken);
    assert_eq!(local, lan, "mesmo motivo nos dois modos");
}
