//! RF-SES-04: réplicas aplicam somente eventos do host e convergem para o estado dele.

mod common;

use common::*;
use dubsim_domain::{Script, SessionId};
use dubsim_session::{
    ApplyOutcome, Command, Envelope, Event, HostSession, ReplicaError, ReplicaSession,
    SessionConfig, SessionState,
};

/// Roteiro de comandos com aceitos e recusados misturados.
fn scripted_commands() -> Vec<(&'static str, Command)> {
    vec![
        (ANA, join(ANA, "Ana")),
        (BETO, join(BETO, "Beto")),
        (ANA, Command::StartRecording), // recusado: estado
        (HOST, Command::StartCharacterSelection),
        (ANA, claim("capita")),
        (BETO, claim("capita")), // recusado: já tem dono
        (BETO, claim("radio")),
        (HOST, Command::StartRecording), // recusado: piloto sem dono
        (HOST, assign("piloto", BETO)),
        (HOST, Command::StartRecording),
        (HOST, take("f1", "t1", ANA, 1)),
        (HOST, take("f2", "t2", BETO, 2)),
        (HOST, take("f2", "t3", BETO, 3)),
        (ANA, Command::FinishRecording),
        // o host não dubla: com Beto fora, todos os dubladores terminaram e a sessão
        // consolida; os dois comandos seguintes são recusados pelo estado
        (BETO, Command::Leave),
        (HOST, claim("piloto")),          // recusado: estado
        (HOST, Command::FinishRecording), // recusado: estado
        (HOST, Command::ConcludeReview),
        (HOST, Command::Close),
    ]
}

#[test]
fn rf_ses_04_replica_converge_para_o_host_a_cada_passo() {
    let (mut host, created) = HostSession::new(
        sid(),
        big_script(),
        p(HOST),
        "Host",
        SessionConfig::multiplayer(),
    );
    let mut replica = ReplicaSession::new(&created[0]).unwrap();
    assert_eq!(replica.view(), host.view());
    let mut rejections = 0;
    for (from, cmd) in scripted_commands() {
        match host.handle(&p(from), cmd) {
            Ok(events) => {
                for e in &events {
                    replica.apply(e).unwrap();
                }
            }
            Err(_) => rejections += 1,
        }
        assert_eq!(replica.view(), host.view());
    }
    assert_eq!(rejections, 5);
    assert_eq!(host.state(), SessionState::Closed);
    assert_eq!(replica.script(), host.script());
    assert_eq!(replica.applied_events(), host.history().len() as u64);
    assert_eq!(host.view().applied_events, host.history().len() as u64);
}

#[test]
fn rf_ses_04_quem_entra_depois_monta_a_replica_pelo_historico() {
    let (mut host, _) = HostSession::new(
        sid(),
        Script::demo(),
        p(HOST),
        "Host",
        SessionConfig::multiplayer(),
    );
    ok(&mut host, ANA, join(ANA, "Ana"));
    ok(&mut host, HOST, Command::StartCharacterSelection);
    ok(&mut host, ANA, claim("piloto"));
    ok(&mut host, BETO, join(BETO, "Beto"));
    let replica = ReplicaSession::from_events(host.history()).unwrap();
    assert_eq!(replica.view(), host.view());
}

#[test]
fn rf_ses_04_envelopes_duplicados_sao_ignorados_e_lacunas_detectadas() {
    let (mut host, _) = HostSession::new(
        sid(),
        Script::demo(),
        p(HOST),
        "Host",
        SessionConfig::multiplayer(),
    );
    ok(&mut host, ANA, join(ANA, "Ana"));
    ok(&mut host, HOST, Command::StartCharacterSelection);
    ok(&mut host, ANA, claim("piloto"));

    let envs = host.event_envelopes_since(0);
    assert_eq!(
        envs.iter().map(|e| e.seq).collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
    let mut replica = ReplicaSession::new(&envs[0].payload).unwrap();
    assert_eq!(
        replica.apply_envelope(&envs[0]).unwrap(),
        ApplyOutcome::Duplicate
    );
    assert_eq!(
        replica.apply_envelope(&envs[2]).unwrap_err(),
        ReplicaError::SequenceGap {
            expected: 2,
            received: 3
        }
    );
    for env in &envs[1..] {
        assert_eq!(replica.apply_envelope(env).unwrap(), ApplyOutcome::Applied);
        assert_eq!(
            replica.apply_envelope(env).unwrap(),
            ApplyOutcome::Duplicate
        );
    }
    assert_eq!(replica.view(), host.view());
    assert!(host.event_envelopes_since(4).is_empty());
    assert_eq!(host.event_envelopes_since(3).len(), 1);

    let mut foreign = envs[3].clone();
    foreign.session_id = SessionId::new("outra");
    assert!(matches!(
        replica.apply_envelope(&foreign),
        Err(ReplicaError::WrongSession { .. })
    ));
    let mut future = Envelope::new(sid(), 5, envs[3].payload.clone());
    future.protocol_version += 1;
    assert!(matches!(
        replica.apply_envelope(&future),
        Err(ReplicaError::IncompatibleVersion { .. })
    ));
}

#[test]
fn rf_ses_04_replica_recusa_evento_incoerente_sem_mudar() {
    let (_, created) = HostSession::single_player(sid(), Script::demo(), p(HOST), "Jogador");
    assert!(matches!(
        ReplicaSession::new(&Event::ParticipantFinished {
            participant: p(HOST)
        }),
        Err(ReplicaError::MissingSessionCreated { .. })
    ));
    assert!(matches!(
        ReplicaSession::from_events(std::iter::empty()),
        Err(ReplicaError::MissingSessionCreated { .. })
    ));
    let mut replica = ReplicaSession::new(&created[0]).unwrap();
    let before = replica.view();
    assert_eq!(
        replica.apply(&created[0]),
        Err(ReplicaError::UnexpectedSessionCreated)
    );
    let wrong = Event::StateChanged {
        from: SessionState::Recording,
        to: SessionState::Review,
    };
    assert!(matches!(
        replica.apply(&wrong),
        Err(ReplicaError::Inconsistent { .. })
    ));
    let ghost = Event::CharacterAssigned {
        character: c("capita"),
        participant: p("fantasma"),
    };
    assert!(matches!(
        replica.apply(&ghost),
        Err(ReplicaError::Inconsistent { .. })
    ));
    assert_eq!(replica.view(), before);
}
