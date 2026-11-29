//! Testes específicos do transporte de teste (tarefa 4.3): relógio lógico,
//! semente e falhas programáveis.

use dubsim_transport::{
    Faults, FileId, PeerId, TestNetwork, TestTransport, TraceEntry, Transport, TransportEvent,
};

fn messages(events: &[TransportEvent]) -> Vec<Vec<u8>> {
    events
        .iter()
        .filter_map(|e| match e {
            TransportEvent::Message { bytes, .. } => Some(bytes.clone()),
            _ => None,
        })
        .collect()
}

fn ids() -> (PeerId, PeerId) {
    (PeerId::new("a"), PeerId::new("b"))
}

/// Roteiro com falhas variadas; devolve o roteiro da rede e os eventos vistos
/// por cada ponto, com o instante em que foram lidos.
fn roteiro(seed: u64) -> (Vec<TraceEntry>, Vec<(u64, TransportEvent)>) {
    let rede = TestNetwork::with_faults(seed, Faults::hostile());
    let mut a = rede.endpoint("a").unwrap();
    let mut b = rede.endpoint("b").unwrap();
    let (a_id, b_id) = ids();
    let mut seen = Vec::new();
    let mut collect = |t: &mut TestTransport, now: u64| {
        for e in t.poll() {
            seen.push((now, e));
        }
    };
    for i in 0..30u8 {
        a.send(&b_id, vec![i]).unwrap();
        b.send(&a_id, vec![100 + i]).unwrap();
        rede.advance(3);
        collect(&mut a, rede.now_ms());
        collect(&mut b, rede.now_ms());
    }
    a.send_file(&b_id, FileId::new("take"), vec![9; 500])
        .unwrap();
    rede.advance(20);
    rede.disconnect(&a_id, &b_id).unwrap();
    a.send(&b_id, b"durante".to_vec()).unwrap();
    rede.advance(50);
    rede.reconnect(&a_id, &b_id).unwrap();
    assert!(rede.run_until_idle(600_000));
    collect(&mut a, rede.now_ms());
    collect(&mut b, rede.now_ms());
    (rede.trace(), seen)
}

#[test]
fn rf_ses_06_mesma_semente_mesmo_roteiro() {
    let (trace1, events1) = roteiro(42);
    let (trace2, events2) = roteiro(42);
    assert!(!trace1.is_empty());
    assert_eq!(trace1, trace2, "mesmo roteiro de rede");
    assert_eq!(events1, events2, "mesmos eventos nos mesmos instantes");
}

#[test]
fn rf_ses_06_semente_diferente_muda_o_roteiro() {
    let (trace1, _) = roteiro(42);
    let (trace2, _) = roteiro(43);
    assert_ne!(trace1, trace2);
}

#[test]
fn rf_ses_06_atraso_fixo_respeitado() {
    let rede = TestNetwork::with_faults(0, Faults::fixed_delay(30));
    let mut a = rede.endpoint("a").unwrap();
    let mut b = rede.endpoint("b").unwrap();
    a.poll();
    b.poll();
    a.send(&"b".into(), b"oi".to_vec()).unwrap();
    rede.advance(29);
    assert!(b.poll().is_empty(), "nada antes do atraso");
    rede.advance(1);
    assert_eq!(messages(&b.poll()), vec![b"oi".to_vec()]);
    assert_eq!(rede.now_ms(), 30);
}

#[test]
fn rf_ses_06_atraso_aleatorio_dentro_do_intervalo_e_ordem_preservada() {
    let faults = Faults {
        min_delay_ms: 10,
        max_delay_ms: 50,
        retransmit_after_ms: 200,
        ..Faults::none()
    };
    let rede = TestNetwork::with_faults(11, faults);
    let mut a = rede.endpoint("a").unwrap();
    let mut b = rede.endpoint("b").unwrap();
    for i in 0..50u8 {
        a.send(&"b".into(), vec![i]).unwrap();
    }
    rede.advance(9);
    assert!(
        messages(&b.poll()).is_empty(),
        "nada antes do atraso mínimo"
    );
    rede.advance(41);
    assert_eq!(
        messages(&b.poll()),
        (0..50u8).map(|i| vec![i]).collect::<Vec<_>>(),
        "tudo até o atraso máximo, em ordem apesar de reordenado em trânsito"
    );
    let _ = a.poll();
}

#[test]
fn rf_ses_06_perda_com_retransmissao() {
    let faults = Faults {
        loss: 0.4,
        ..Faults::fixed_delay(5)
    };
    let rede = TestNetwork::with_faults(21, faults);
    let mut a = rede.endpoint("a").unwrap();
    let mut b = rede.endpoint("b").unwrap();
    for i in 0..100u8 {
        a.send(&"b".into(), vec![i]).unwrap();
    }
    assert!(rede.run_until_idle(600_000));
    let stats = rede.stats();
    assert!(stats.lost > 0, "houve perda: {stats:?}");
    assert!(stats.retransmitted > 0, "houve retransmissão: {stats:?}");
    assert_eq!(
        messages(&b.poll()),
        (0..100u8).map(|i| vec![i]).collect::<Vec<_>>()
    );
    let _ = a.poll();
}

#[test]
fn rf_ses_06_duplicacao_deduplicada_pelo_receptor() {
    let faults = Faults {
        duplication: 0.9,
        ..Faults::fixed_delay(2)
    };
    let rede = TestNetwork::with_faults(31, faults);
    let mut a = rede.endpoint("a").unwrap();
    let mut b = rede.endpoint("b").unwrap();
    for i in 0..50u8 {
        a.send(&"b".into(), vec![i]).unwrap();
    }
    assert!(rede.run_until_idle(600_000));
    assert!(rede.stats().duplicated > 0);
    assert_eq!(
        messages(&b.poll()),
        (0..50u8).map(|i| vec![i]).collect::<Vec<_>>()
    );
    let _ = a.poll();
}

#[test]
fn rf_ses_06_queda_do_par_e_reconexao() {
    let rede = TestNetwork::with_faults(5, Faults::fixed_delay(10));
    let mut host = rede.endpoint("host").unwrap();
    let mut j1 = rede.endpoint("j1").unwrap();
    let mut j2 = rede.endpoint("j2").unwrap();
    host.poll();
    j1.poll();
    j2.poll();
    let h = PeerId::new("host");
    // Em trânsito no momento da queda.
    j1.send(&h, b"j1-1".to_vec()).unwrap();
    rede.advance(5);
    rede.disconnect_peer(&"j1".into()).unwrap();
    assert_eq!(
        host.poll(),
        vec![TransportEvent::PeerDisconnected { peer: "j1".into() }]
    );
    assert_eq!(host.connected_peers(), vec![PeerId::new("j2")]);
    j1.send(&h, b"j1-2".to_vec()).unwrap();
    rede.advance(100);
    assert!(
        messages(&host.poll()).is_empty(),
        "nada passa com o par caído"
    );
    rede.reconnect_peer(&"j1".into()).unwrap();
    assert!(rede.run_until_idle(10_000));
    let eh = host.poll();
    assert_eq!(eh[0], TransportEvent::PeerConnected { peer: "j1".into() });
    assert_eq!(messages(&eh), vec![b"j1-1".to_vec(), b"j1-2".to_vec()]);
    assert!(rede.stats().dropped_link_down > 0);
    let _ = j2.poll();
}

#[test]
fn rf_ses_08_arquivo_corrompido_e_reenviado() {
    let rede = TestNetwork::with_faults(8, Faults::fixed_delay(4));
    let mut a = rede.endpoint("a").unwrap();
    let mut b = rede.endpoint("b").unwrap();
    let (a_id, b_id) = ids();
    a.poll();
    b.poll();
    rede.corrupt_next_files(&a_id, &b_id, 2).unwrap();
    let data = (0..=255u8).collect::<Vec<_>>();
    let fid = FileId::new("take-7");
    a.send_file(&b_id, fid.clone(), data.clone()).unwrap();
    assert!(rede.run_until_idle(10_000));

    let eb = b.poll();
    let kinds: Vec<&str> = eb
        .iter()
        .map(|e| match e {
            TransportEvent::FileRejected { .. } => "recusado",
            TransportEvent::FileReceived { .. } => "recebido",
            _ => "outro",
        })
        .collect();
    assert_eq!(kinds, vec!["recusado", "recusado", "recebido"]);
    assert!(matches!(&eb[2], TransportEvent::FileReceived { bytes, .. } if *bytes == data));
    assert_eq!(rede.stats().corrupted, 2);

    let ea = a.poll();
    assert_eq!(
        ea,
        vec![
            TransportEvent::FileResent {
                to: b_id.clone(),
                file_id: fid.clone(),
                attempt: 2
            },
            TransportEvent::FileResent {
                to: b_id.clone(),
                file_id: fid.clone(),
                attempt: 3
            },
        ]
    );
    b.acknowledge_file(&a_id, &fid).unwrap();
    assert!(rede.run_until_idle(10_000));
    assert_eq!(
        a.poll(),
        vec![TransportEvent::FileAcknowledged {
            to: b_id,
            file_id: fid
        }]
    );
    assert!(a.pending_files().is_empty());
}

#[test]
fn rf_ses_08_sem_confirmacao_o_arquivo_continua_pendente() {
    let rede = TestNetwork::with_faults(13, Faults::hostile());
    let mut a = rede.endpoint("a").unwrap();
    let mut b = rede.endpoint("b").unwrap();
    let (_, b_id) = ids();
    a.send_file(&b_id, FileId::new("take"), vec![1; 100])
        .unwrap();
    assert!(rede.run_until_idle(600_000));
    rede.advance(60_000);
    assert!(b
        .poll()
        .iter()
        .any(|e| matches!(e, TransportEvent::FileReceived { .. })));
    assert!(!a
        .poll()
        .iter()
        .any(|e| matches!(e, TransportEvent::FileAcknowledged { .. })));
    assert_eq!(a.pending_files(), vec![(b_id, FileId::new("take"))]);
}

#[test]
fn rede_de_teste_sem_threads_nem_relogio_real() {
    // O tempo só anda quando pedido.
    let rede = TestNetwork::new(0);
    let mut a = rede.endpoint("a").unwrap();
    let mut b = rede.endpoint("b").unwrap();
    a.send(&"b".into(), b"x".to_vec()).unwrap();
    assert_eq!(rede.now_ms(), 0);
    assert!(messages(&b.poll()).is_empty());
    rede.tick();
    assert_eq!(rede.now_ms(), 1);
    assert_eq!(messages(&b.poll()), vec![b"x".to_vec()]);
    fn assert_send<T: Send>() {}
    assert_send::<TestTransport>();
    assert_send::<TestNetwork>();
    let _ = a.poll();
}
