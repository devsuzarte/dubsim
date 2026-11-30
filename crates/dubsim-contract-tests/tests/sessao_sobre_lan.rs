//! Regras de sessão executadas sobre o transporte LAN real (TCP em
//! `127.0.0.1`, portas livres), o terceiro transporte da suíte (RF-SES-06,
//! contratos-mvp §3.6). Mesmos cenários de `sessao_sobre_transportes.rs`.

use dubsim_contract_tests::Cluster;
use dubsim_domain::{CharacterId, LineId, Script, TakeId};
use dubsim_net::teste::LoopbackNetwork;
use dubsim_session::{Command, RejectionCode, SessionState};
use dubsim_transport::contract::ContractNetwork;
use dubsim_transport::LocalNetwork;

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

/// Seleção feita e gravação iniciada.
fn sessao_gravando<N: ContractNetwork>(net: N) -> Cluster<N> {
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
    c
}

fn audio(linha: &str) -> Vec<u8> {
    format!("audio-{linha}").repeat(64).into_bytes()
}

/// Fluxo completo: seleção, gravação com entrega de takes, consolidação e resultados.
fn fluxo_completo<N: ContractNetwork>(net: N) -> Cluster<N> {
    let mut c = sessao_gravando(net);
    for (i, linhas) in [(0usize, ["f1", "f3"]), (1, ["f2", "f4"])] {
        for l in linhas {
            c.p(i)
                .send_take(&LineId::new(l), &TakeId::new(format!("{l}-t1")), audio(l));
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
fn rf_ses_01_mesma_regra_no_transporte_lan() {
    assert_eq!(
        mesma_regra(LoopbackNetwork::new()),
        mesma_regra(LocalNetwork::new())
    );
}

#[test]
fn rf_ses_04_convergencia_no_transporte_lan() {
    let c = fluxo_completo(LoopbackNetwork::new());
    assert_eq!(c.host.session.state(), SessionState::Results);
    assert!(c.converged(), "réplicas divergiram do host");
}

#[test]
fn rf_ses_04_pedidos_concorrentes_pelo_mesmo_personagem_na_lan() {
    let mut c = sessao_em_selecao(LoopbackNetwork::new());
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
}

#[test]
fn rf_ses_08_takes_entregues_integros_na_lan() {
    let c = fluxo_completo(LoopbackNetwork::new());
    for p in &c.participants {
        assert!(p.pending_files().is_empty(), "take sem confirmação do host");
    }
    assert_eq!(c.host.stored_takes.len(), 4);
    for (id, bytes) in &c.host.stored_takes {
        let linha = id.as_str().split('/').next().unwrap();
        assert_eq!(bytes, &audio(linha));
    }
    assert_eq!(c.host.rejected_files, 0);
}

#[test]
fn rf_ses_08_take_corrompido_na_lan_e_recusado_e_reenviado() {
    let mut c = sessao_gravando(LoopbackNetwork::new());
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
    assert_eq!(c.host.stored_takes.values().next().unwrap(), &vec![9; 512]);
    assert!(c.converged());
}

#[test]
fn rf_ses_11_queda_e_reconexao_durante_a_gravacao_na_lan() {
    let mut c = sessao_gravando(LoopbackNetwork::new());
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
    assert_eq!(c.host.stored_takes.len(), 1, "só o take da Ana chegou");
    assert_eq!(
        c.p(1).pending_files().len(),
        1,
        "take da Bia guardado na fila"
    );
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

#[test]
fn rf_lan_06_apos_reconexao_so_os_takes_pendentes_sao_enviados() {
    let mut c = sessao_gravando(LoopbackNetwork::new());
    // Três takes confirmados antes da queda.
    for (l, t) in [("f2", "t1"), ("f4", "t1"), ("f2", "t2")] {
        c.p(1)
            .send_take(&LineId::new(l), &TakeId::new(format!("{l}-{t}")), audio(l));
    }
    c.pump();
    assert_eq!(c.host.stored_takes.len(), 3);
    assert!(ContractNetwork::disconnect(
        &mut c.net,
        &"bia".into(),
        &"host".into()
    ));
    // Dois takes pendentes durante a queda.
    for (l, t) in [("f4", "t2"), ("f2", "t3")] {
        c.p(1)
            .send_take(&LineId::new(l), &TakeId::new(format!("{l}-{t}")), audio(l));
    }
    c.pump();
    assert_eq!(c.p(1).pending_files().len(), 2);
    assert!(ContractNetwork::reconnect(
        &mut c.net,
        &"bia".into(),
        &"host".into()
    ));
    c.pump();
    assert!(c.p(1).pending_files().is_empty());
    assert_eq!(
        c.host.stored_takes.len(),
        5,
        "nada reenviado em duplicidade"
    );
    assert_eq!(c.host.rejected_files, 0);
    assert!(c.converged());
}
