//! Regras de sessão executadas sobre o transporte local e o transporte de
//! teste com falhas (tarefa 4.4). Cada cenário roda nos dois transportes.

use dubsim_contract_tests::Cluster;
use dubsim_domain::{CharacterId, LineId, Script, TakeId};
use dubsim_session::{Command, RejectionCode, SessionState};
use dubsim_transport::contract::ContractNetwork;
use dubsim_transport::{Faults, LocalNetwork, TestNetwork};

const SEMENTES: [u64; 5] = [1, 7, 42, 1_234, 98_765];

fn ch(s: &str) -> CharacterId {
    CharacterId::new(s)
}

/// Sessão com dois participantes já dentro e na seleção de personagens.
fn sessao_em_selecao<N: ContractNetwork>(net: N) -> Cluster<N> {
    let mut c = Cluster::new(net, Script::demo(), "host", &["ana", "bia"]);
    c.p(0).join("Ana");
    c.pump();
    c.p(1).join("Bia");
    c.pump();
    c.host
        .command(Command::StartCharacterSelection)
        .expect("host abre a seleção");
    c.pump();
    c
}

/// Fluxo completo: seleção, gravação com entrega de takes, consolidação e resultados.
fn fluxo_completo<N: ContractNetwork>(net: N) -> Cluster<N> {
    let mut c = sessao_em_selecao(net);
    c.p(0).send(Command::ClaimCharacter {
        character: ch("capita"),
    });
    c.p(1).send(Command::ClaimCharacter {
        character: ch("piloto"),
    });
    c.pump();
    c.host
        .command(Command::StartRecording)
        .expect("todos os personagens atribuídos");
    c.pump();
    for (i, linhas) in [(0usize, ["f1", "f3"]), (1, ["f2", "f4"])] {
        for l in linhas {
            let bytes = format!("audio-{l}").repeat(64).into_bytes();
            c.p(i)
                .send_take(&LineId::new(l), &TakeId::new(format!("{l}-t1")), bytes);
        }
    }
    c.pump();
    c.p(0).send(Command::FinishRecording);
    c.p(1).send(Command::FinishRecording);
    c.pump();
    if c.host.session.state() == SessionState::Recording {
        c.host
            .command(Command::EndRecording)
            .expect("host encerra a gravação");
        c.pump();
    }
    assert_eq!(c.host.session.state(), SessionState::Review);
    c.host
        .command(Command::ConcludeReview)
        .expect("host conclui a revisão");
    c.pump();
    c
}

fn redes_de_teste() -> Vec<TestNetwork> {
    SEMENTES
        .iter()
        .map(|s| TestNetwork::with_faults(*s, Faults::hostile()))
        .collect()
}

// ---------------------------------------------------------------- RF-SES-01

fn mesma_regra<N: ContractNetwork>(net: N) -> RejectionCode {
    let mut c = sessao_em_selecao(net);
    c.p(0).send(Command::ClaimCharacter {
        character: ch("capita"),
    });
    c.pump();
    c.p(1).send(Command::ClaimCharacter {
        character: ch("capita"),
    });
    c.pump();
    assert!(c.p(0).rejections.is_empty());
    let code = c
        .p(1)
        .rejections
        .last()
        .expect("segundo pedido recusado")
        .code;
    assert!(c.converged());
    code
}

#[test]
fn rf_ses_01_mesma_regra_no_transporte_local_e_no_de_teste() {
    let local = mesma_regra(LocalNetwork::new());
    assert_eq!(local, RejectionCode::CharacterTaken);
    for net in redes_de_teste() {
        assert_eq!(mesma_regra(net), local);
    }
}

// ---------------------------------------------------------------- RF-SES-04

#[test]
fn rf_ses_04_convergencia_no_transporte_local() {
    let c = fluxo_completo(LocalNetwork::new());
    assert_eq!(c.host.session.state(), SessionState::Results);
    assert!(c.converged());
}

#[test]
fn rf_ses_04_convergencia_com_atraso_perda_duplicacao_e_corrupcao() {
    for net in redes_de_teste() {
        let c = fluxo_completo(net);
        assert_eq!(c.host.session.state(), SessionState::Results);
        assert!(c.converged(), "réplicas divergiram do host");
    }
}

#[test]
fn rf_ses_04_pedidos_concorrentes_pelo_mesmo_personagem() {
    for net in redes_de_teste() {
        let mut c = sessao_em_selecao(net);
        // Os dois pedidos saem antes de qualquer resposta do host.
        c.p(0).send(Command::ClaimCharacter {
            character: ch("capita"),
        });
        c.p(1).send(Command::ClaimCharacter {
            character: ch("capita"),
        });
        c.pump();
        let recusas = c.p(0).rejections.len() + c.p(1).rejections.len();
        assert_eq!(recusas, 1, "exatamente um pedido é aceito");
        assert!(c.converged());
        let dono = c.host.session.view().assignments[&ch("capita")].clone();
        assert!(dono.as_str() == "ana" || dono.as_str() == "bia");
    }
}

// ---------------------------------------------------------------- RF-SES-06/08

fn entrega_de_takes<N: ContractNetwork>(c: &Cluster<N>) {
    for p in &c.participants {
        assert!(p.pending_files().is_empty(), "take sem confirmação do host");
    }
    assert_eq!(c.host.stored_takes.len(), 4);
    for (id, bytes) in &c.host.stored_takes {
        let linha = id.as_str().split('/').next().unwrap();
        assert_eq!(bytes, &format!("audio-{linha}").repeat(64).into_bytes());
    }
}

#[test]
fn rf_ses_08_takes_entregues_integros_no_transporte_local() {
    let c = fluxo_completo(LocalNetwork::new());
    entrega_de_takes(&c);
}

#[test]
fn rf_ses_08_takes_corrompidos_sao_recusados_e_reenviados() {
    for net in redes_de_teste() {
        let c = fluxo_completo(net);
        entrega_de_takes(&c);
    }
}

#[test]
fn rf_ses_08_corrupcao_forcada_no_transporte_local() {
    let mut c = sessao_em_selecao(LocalNetwork::new());
    c.p(0).send(Command::ClaimCharacter {
        character: ch("capita"),
    });
    c.p(1).send(Command::ClaimCharacter {
        character: ch("piloto"),
    });
    c.pump();
    c.host.command(Command::StartRecording).unwrap();
    c.pump();
    assert!(ContractNetwork::corrupt_next_file(
        &mut c.net,
        &"ana".into(),
        &"host".into()
    ));
    c.p(0)
        .send_take(&LineId::new("f1"), &TakeId::new("f1-t1"), vec![9; 512]);
    c.pump();
    assert!(
        c.host.rejected_files >= 1,
        "a cópia corrompida foi recusada"
    );
    assert!(
        c.p(0).pending_files().is_empty(),
        "o reenvio foi confirmado"
    );
    assert_eq!(c.host.stored_takes.len(), 1);
    assert!(c.converged());
}

// ---------------------------------------------------------------- RF-SES-07

#[test]
fn rf_ses_07_participante_com_protocolo_incompativel_e_recusado() {
    let mut c = Cluster::new(LocalNetwork::new(), Script::demo(), "host", &["ana"]);
    c.p(0).protocol_version = dubsim_session::PROTOCOL_VERSION + 1;
    c.p(0).join("Ana");
    c.pump();
    let r = c.p(0).rejections.last().expect("entrada recusada");
    assert_eq!(r.code, RejectionCode::IncompatibleVersion);
    assert!(c
        .host
        .session
        .view()
        .participants
        .iter()
        .all(|p| p.id.as_str() != "ana"));
}

// ---------------------------------------------------------------- RF-SES-11

#[test]
fn rf_ses_11_queda_e_reconexao_durante_a_gravacao_convergem() {
    for net in redes_de_teste() {
        let mut c = sessao_em_selecao(net);
        c.p(0).send(Command::ClaimCharacter {
            character: ch("capita"),
        });
        c.p(1).send(Command::ClaimCharacter {
            character: ch("piloto"),
        });
        c.pump();
        c.host.command(Command::StartRecording).unwrap();
        c.pump();
        assert!(ContractNetwork::disconnect(
            &mut c.net,
            &"bia".into(),
            &"host".into()
        ));
        c.p(0)
            .send_take(&LineId::new("f1"), &TakeId::new("f1-t1"), vec![1; 256]);
        c.p(1)
            .send_take(&LineId::new("f2"), &TakeId::new("f2-t1"), vec![2; 256]);
        c.pump();
        assert!(ContractNetwork::reconnect(
            &mut c.net,
            &"bia".into(),
            &"host".into()
        ));
        c.pump();
        assert!(
            c.p(1).pending_files().is_empty(),
            "take guardado e enviado após reconexão"
        );
        assert_eq!(c.host.stored_takes.len(), 2);
        assert!(c.converged());
    }
}

#[test]
fn rf_ses_11_saida_mantem_takes_entregues_e_libera_personagens() {
    let mut c = sessao_em_selecao(LocalNetwork::new());
    c.p(0).send(Command::ClaimCharacter {
        character: ch("capita"),
    });
    c.p(1).send(Command::ClaimCharacter {
        character: ch("piloto"),
    });
    c.pump();
    c.host.command(Command::StartRecording).unwrap();
    c.pump();
    c.p(1)
        .send_take(&LineId::new("f2"), &TakeId::new("f2-t1"), vec![2; 256]);
    c.pump();
    c.p(1).send(Command::Leave);
    c.pump();
    let v = c.host.session.view();
    assert!(!v.assignments.contains_key(&ch("piloto")));
    assert_eq!(c.host.stored_takes.len(), 1);
    assert!(c.converged());
}

// ---------------------------------------------------------------- RF-SES-06

#[test]
fn rf_ses_06_suite_do_transporte_passa_nos_dois_transportes() {
    dubsim_transport::contract::run_all(LocalNetwork::new).assert_complete();
    for s in SEMENTES {
        dubsim_transport::contract::run_all(|| TestNetwork::with_faults(s, Faults::hostile()))
            .assert_complete();
    }
}

#[test]
fn rede_hostil_realmente_corrompe_arquivos() {
    // Garante que o cenário de corrupção não passa por acaso.
    let total: u32 = redes_de_teste()
        .into_iter()
        .map(|net| fluxo_completo(net).host.rejected_files)
        .sum();
    assert!(
        total > 0,
        "nenhuma cópia corrompida chegou ao host nas sementes usadas"
    );
}
