//! RF-SES-07 (versão na entrada) e RF-SES-11 (saída de participante).

mod common;

use common::*;
use dubsim_domain::{SessionId, TakeId};
use dubsim_session::{
    Command, ConsolidationTrigger, Envelope, Event, LeaveReason, RejectionCode, SessionState,
    PROTOCOL_VERSION,
};

#[test]
fn rf_ses_07_versoes_diferentes_na_entrada() {
    let mut host = two_players();
    let other = PROTOCOL_VERSION + 1;
    let r = rejected(
        &mut host,
        BETO,
        Command::Join {
            participant: p(BETO),
            name: "Beto".into(),
            protocol_version: other,
        },
    );
    assert_eq!(r.code, RejectionCode::IncompatibleVersion);
    assert!(
        r.message
            .contains(&format!("host usa a versão {PROTOCOL_VERSION}")),
        "versão do host: {}",
        r.message
    );
    assert!(
        r.message
            .contains(&format!("participante usa a versão {other}")),
        "versão do participante: {}",
        r.message
    );
}

#[test]
fn rf_ses_07_envelope_de_comando_com_versao_ou_sessao_errada() {
    let mut host = two_players();
    let mut env = Envelope::new(sid(), 1, join(BETO, "Beto"));
    env.protocol_version = PROTOCOL_VERSION + 5;
    let r = host.handle_envelope(&p(BETO), env).unwrap_err();
    assert_eq!(r.code, RejectionCode::IncompatibleVersion);

    let env = Envelope::new(SessionId::new("outra"), 1, join(BETO, "Beto"));
    assert_eq!(
        host.handle_envelope(&p(BETO), env).unwrap_err().code,
        RejectionCode::WrongSession
    );

    let env = Envelope::new(sid(), 1, join(BETO, "Beto"));
    let ev = host.handle_envelope(&p(BETO), env).unwrap();
    assert_eq!(
        ev,
        vec![Event::ParticipantJoined {
            participant: p(BETO),
            name: "Beto".into()
        }]
    );
}

#[test]
fn rf_ses_07_entrada_com_versao_igual_e_aceita() {
    let mut host = two_players();
    let ev = ok(&mut host, BETO, join(BETO, "  Beto  "));
    assert_eq!(
        ev,
        vec![Event::ParticipantJoined {
            participant: p(BETO),
            name: "Beto".into()
        }]
    );
    assert_eq!(host.view().participants.len(), 3);
}

#[test]
fn rf_ses_07_entrada_invalida() {
    let mut host = two_players();
    assert_eq!(
        rejected(&mut host, ANA, join(BETO, "Beto")).code,
        RejectionCode::IdentityMismatch
    );
    assert_eq!(
        rejected(&mut host, ANA, join(ANA, "Ana")).code,
        RejectionCode::AlreadyJoined
    );
    assert_eq!(
        rejected(&mut host, BETO, join(BETO, "  ")).code,
        RejectionCode::InvalidName
    );
    let mut closed = two_players_in(SessionState::Recording);
    ok(&mut closed, HOST, Command::Close);
    assert_eq!(
        rejected(&mut closed, BETO, join(BETO, "Beto")).code,
        RejectionCode::InvalidState
    );
}

#[test]
fn rf_ses_15_quem_chega_na_gravacao_entra_assistindo() {
    let mut recording = two_players_in(SessionState::Recording);
    ok(&mut recording, BETO, join(BETO, "Beto"));
    let v = recording.view();
    assert!(v.participants.iter().any(|x| x.id == p(BETO)));
    assert!(!v.dubbers().iter().any(|x| x.id == p(BETO)));
}

#[test]
fn rf_ses_11_participante_sai_na_gravacao() {
    let mut host = two_players_with(big_script());
    ok(&mut host, HOST, Command::StartCharacterSelection);
    ok(&mut host, HOST, claim("capita"));
    ok(&mut host, ANA, claim("piloto")); // 5 falas: f2, f4, f5, f6, f7
    ok(&mut host, ANA, claim("radio")); // 1 fala: f8
    ok(&mut host, HOST, Command::StartRecording);
    ok(&mut host, HOST, take("f2", "t-ana-1", ANA, 1));
    ok(&mut host, HOST, take("f4", "t-ana-2", ANA, 2));

    // Ana sai com dois takes entregues e três falas de «piloto» pendentes.
    let ev = ok(&mut host, ANA, Command::Leave);
    assert_eq!(
        ev,
        vec![
            Event::CharacterReleased {
                character: c("piloto"),
                participant: p(ANA)
            },
            Event::CharacterReleased {
                character: c("radio"),
                participant: p(ANA)
            },
            Event::ParticipantLeft {
                participant: p(ANA),
                reason: LeaveReason::Left
            },
        ]
    );
    let v = host.view();
    assert_eq!(v.state, SessionState::Recording, "a sessão continua");
    assert!(v.participants.iter().all(|x| x.id != p(ANA)));
    let takes: Vec<_> = v.takes.iter().map(|t| t.take.as_str()).collect();
    assert_eq!(
        takes,
        vec!["t-ana-1", "t-ana-2"],
        "takes entregues continuam no projeto"
    );
    assert!(!v.assignments.contains_key(&c("piloto")));
    assert!(!v.assignments.contains_key(&c("radio")));

    // Personagens disponíveis para reatribuição.
    ok(&mut host, HOST, claim("piloto"));
    ok(&mut host, HOST, take("f5", "t-host-1", HOST, 3));
    ok(&mut host, HOST, Command::EndRecording);
    let report = host.view().consolidation.expect("consolidado");
    let filled: Vec<_> = report
        .filled
        .iter()
        .map(|f| (f.line.as_str(), f.take.as_str()))
        .collect();
    assert_eq!(
        filled,
        vec![("f2", "t-ana-1"), ("f4", "t-ana-2"), ("f5", "t-host-1")]
    );
    assert_eq!(
        report.empty,
        vec![l("f1"), l("f3"), l("f6"), l("f7"), l("f8")]
    );
}

#[test]
fn rf_ses_11_quem_saiu_nao_envia_mais_comandos() {
    let mut host = two_players_in(SessionState::CharacterSelection);
    ok(&mut host, ANA, Command::Leave);
    assert_eq!(
        rejected(&mut host, ANA, claim("piloto")).code,
        RejectionCode::UnknownParticipant
    );
    // Pode voltar a entrar (seleção de personagens ainda aceita entrada).
    ok(&mut host, ANA, join(ANA, "Ana"));
}

#[test]
fn rf_ses_11_host_remove_participante() {
    let mut host = two_players_in(SessionState::Recording);
    ok(&mut host, HOST, take("f2", "t1", ANA, 1));
    let ev = ok(&mut host, HOST, Command::Kick { target: p(ANA) });
    assert_eq!(
        ev,
        vec![
            Event::CharacterReleased {
                character: c("piloto"),
                participant: p(ANA)
            },
            Event::ParticipantLeft {
                participant: p(ANA),
                reason: LeaveReason::Kicked
            },
        ]
    );
    assert_eq!(host.view().takes.len(), 1);
    assert_eq!(
        rejected(&mut host, HOST, Command::Kick { target: p(ANA) }).code,
        RejectionCode::UnknownParticipant
    );
    assert_eq!(
        rejected(&mut host, HOST, Command::Kick { target: p(HOST) }).code,
        RejectionCode::CannotKickHost
    );
}

#[test]
fn rf_ses_11_host_nao_sai_encerra() {
    let mut host = two_players();
    assert_eq!(
        rejected(&mut host, HOST, Command::Leave).code,
        RejectionCode::HostCannotLeave
    );
}

#[test]
fn rf_ses_11_saida_do_ultimo_pendente_consolida() {
    let mut host = two_players_in(SessionState::Recording);
    ok(&mut host, HOST, take("f1", "t1", HOST, 1));
    ok(&mut host, HOST, Command::FinishRecording);
    assert_eq!(
        host.state(),
        SessionState::Recording,
        "Ana ainda não terminou"
    );
    let ev = ok(&mut host, ANA, Command::Leave);
    assert_eq!(
        states_from_events(&ev),
        vec![SessionState::Consolidation, SessionState::Review]
    );
    let report = host.view().consolidation.unwrap();
    assert_eq!(report.trigger, ConsolidationTrigger::AllFinished);
    assert_eq!(report.filled.len(), 1);
    assert_eq!(report.empty, vec![l("f2"), l("f3"), l("f4")]);
}

#[test]
fn rf_ses_11_take_de_quem_saiu_nao_e_mais_aceito() {
    let mut host = two_players_in(SessionState::Recording);
    ok(&mut host, ANA, Command::Leave);
    let r = rejected(
        &mut host,
        HOST,
        Command::RecordTakeDelivered {
            line: l("f2"),
            take: TakeId::new("t-tarde"),
            participant: p(ANA),
            sha256: sha(1),
        },
    );
    assert_eq!(r.code, RejectionCode::UnknownParticipant);
}
