//! RF-SES-08 (entrega confirmada de takes, no nível de sessão) e RF-SES-09
//! (consolidação no host).

mod common;

use common::*;
use dubsim_domain::TakeId;
use dubsim_session::{
    Command, ConsolidationTrigger, DeliveredTake, Event, RejectionCode, SessionState,
};

#[test]
fn rf_ses_08_take_entregue_so_depois_da_confirmacao_do_host() {
    let mut host = two_players_in(SessionState::Recording);
    assert!(host.view().takes.is_empty());
    let ev = ok(&mut host, HOST, take("f2", "t1", ANA, 7));
    assert_eq!(
        ev,
        vec![Event::TakeDelivered {
            take: DeliveredTake {
                line: l("f2"),
                take: TakeId::new("t1"),
                participant: p(ANA),
                sha256: sha(7)
            }
        }]
    );
    assert_eq!(host.view().takes.len(), 1);
}

#[test]
fn rf_ses_08_arquivo_corrompido_nao_e_confirmado_e_o_reenvio_e_aceito() {
    let mut host = two_players_in(SessionState::Recording);
    // A verificação do arquivo é do transporte; aqui o host recusa registrar um hash inválido.
    for bad in ["", "abc", &"zz".repeat(32), &"a".repeat(63)] {
        let r = rejected(
            &mut host,
            HOST,
            Command::RecordTakeDelivered {
                line: l("f2"),
                take: TakeId::new("t1"),
                participant: p(ANA),
                sha256: bad.to_string(),
            },
        );
        assert_eq!(r.code, RejectionCode::InvalidSha256);
    }
    assert!(host.view().takes.is_empty(), "nada confirmado");
    ok(&mut host, HOST, take("f2", "t1", ANA, 1));
    assert_eq!(host.view().takes.len(), 1);
}

#[test]
fn rf_ses_08_hash_e_guardado_em_minusculas() {
    let mut host = two_players_in(SessionState::Recording);
    let upper = "AB".repeat(32);
    ok(
        &mut host,
        HOST,
        Command::RecordTakeDelivered {
            line: l("f1"),
            take: TakeId::new("t1"),
            participant: p(HOST),
            sha256: upper,
        },
    );
    assert_eq!(host.view().takes[0].sha256, "ab".repeat(32));
}

#[test]
fn rf_ses_08_so_o_host_registra_entrega() {
    let mut host = two_players_in(SessionState::Recording);
    assert_eq!(
        rejected(&mut host, ANA, take("f2", "t1", ANA, 1)).code,
        RejectionCode::NotHost
    );
}

#[test]
fn rf_ses_08_take_de_fala_invalida_ou_de_outro_dono() {
    let mut host = two_players_in(SessionState::Recording);
    assert_eq!(
        rejected(&mut host, HOST, take("f9", "t1", ANA, 1)).code,
        RejectionCode::UnknownLine
    );
    // f1 é da «capita», que é do host.
    let r = rejected(&mut host, HOST, take("f1", "t1", ANA, 1));
    assert_eq!(r.code, RejectionCode::NotCharacterOwner);
    assert_eq!(
        rejected(&mut host, HOST, take("f2", "t1", "ninguem", 1)).code,
        RejectionCode::UnknownParticipant
    );
}

#[test]
fn rf_ses_08_take_repetido_e_recusado() {
    let mut host = two_players_in(SessionState::Recording);
    ok(&mut host, HOST, take("f2", "t1", ANA, 1));
    assert_eq!(
        rejected(&mut host, HOST, take("f2", "t1", ANA, 1)).code,
        RejectionCode::DuplicateTake
    );
}

#[test]
fn rf_ses_09_host_encerra_com_fala_pendente() {
    let mut host = two_players_in(SessionState::Recording);
    ok(&mut host, HOST, take("f1", "t1", HOST, 1));
    ok(&mut host, HOST, take("f2", "t2", ANA, 2));
    ok(&mut host, HOST, take("f3", "t3", HOST, 3));
    let ev = ok(&mut host, HOST, Command::EndRecording);
    assert_eq!(ev.len(), 3);
    assert_eq!(
        ev[0],
        Event::StateChanged {
            from: SessionState::Recording,
            to: SessionState::Consolidation
        }
    );
    let Event::SessionConsolidated { report } = &ev[1] else {
        panic!("esperado relatório: {:?}", ev[1])
    };
    assert_eq!(
        ev[2],
        Event::StateChanged {
            from: SessionState::Consolidation,
            to: SessionState::Review
        }
    );
    assert_eq!(report.trigger, ConsolidationTrigger::HostEnded);
    assert_eq!(report.empty, vec![l("f4")], "fala sem take fica vazia");
    let filled: Vec<_> = report.filled.iter().map(|f| f.line.as_str()).collect();
    assert_eq!(filled, vec!["f1", "f2", "f3"]);
    assert!(report.excluded.is_empty());
    assert_eq!(
        host.state(),
        SessionState::Review,
        "a sessão segue para revisão"
    );
    assert_eq!(host.view().consolidation.as_ref(), Some(report));
}

#[test]
fn rf_ses_09_todos_terminam_e_a_sessao_consolida() {
    let mut host = two_players_in(SessionState::Recording);
    ok(&mut host, HOST, take("f2", "t2", ANA, 2));
    let ev = ok(&mut host, ANA, Command::FinishRecording);
    assert_eq!(
        ev,
        vec![Event::ParticipantFinished {
            participant: p(ANA)
        }]
    );
    assert_eq!(host.state(), SessionState::Recording);
    assert_eq!(
        rejected(&mut host, ANA, Command::FinishRecording).code,
        RejectionCode::AlreadyFinished
    );

    let ev = ok(&mut host, HOST, Command::FinishRecording);
    assert_eq!(
        ev[0],
        Event::ParticipantFinished {
            participant: p(HOST)
        }
    );
    assert_eq!(
        states_from_events(&ev),
        vec![SessionState::Consolidation, SessionState::Review]
    );
    let report = host.view().consolidation.unwrap();
    assert_eq!(report.trigger, ConsolidationTrigger::AllFinished);
    assert_eq!(report.empty, vec![l("f1"), l("f3"), l("f4")]);
}

#[test]
fn rf_ses_09_take_ativo_e_o_ultimo_entregue_e_nenhum_se_perde() {
    let mut host = two_players_in(SessionState::Recording);
    ok(&mut host, HOST, take("f2", "t-a", ANA, 1));
    ok(&mut host, HOST, take("f2", "t-b", ANA, 2));
    ok(&mut host, HOST, Command::EndRecording);
    let v = host.view();
    assert_eq!(v.takes.len(), 2, "os dois takes continuam registrados");
    let report = v.consolidation.unwrap();
    assert_eq!(report.filled.len(), 1);
    assert_eq!(report.filled[0].take, TakeId::new("t-b"));
    assert_eq!(report.filled[0].sha256, sha(2));
}

#[test]
fn rf_ses_09_falas_de_personagem_fora_da_sessao() {
    let mut host = two_players();
    ok(&mut host, HOST, Command::StartCharacterSelection);
    ok(&mut host, HOST, claim("capita"));
    ok(
        &mut host,
        HOST,
        Command::ExcludeCharacter {
            character: c("piloto"),
        },
    );
    ok(&mut host, HOST, Command::StartRecording);
    ok(&mut host, HOST, take("f1", "t1", HOST, 1));
    ok(&mut host, HOST, Command::EndRecording);
    let report = host.view().consolidation.unwrap();
    assert_eq!(report.excluded, vec![l("f2"), l("f4")]);
    assert_eq!(report.empty, vec![l("f3")]);
}
