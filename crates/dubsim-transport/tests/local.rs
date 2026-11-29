//! Testes específicos do transporte local (tarefa 4.2).

use dubsim_transport::{
    FileId, LocalNetwork, LocalTransport, PeerId, Sha256Digest, Transport, TransportError,
    TransportEvent,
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

#[test]
fn rf_ses_06_local_entrega_imediata_e_ordenada() {
    let rede = LocalNetwork::new();
    let mut a = rede.endpoint("a").unwrap();
    let mut b = rede.endpoint("b").unwrap();
    let b_id = PeerId::new("b");
    for i in 0..100u32 {
        a.send(&b_id, i.to_le_bytes().to_vec()).unwrap();
    }
    // Sem nenhum passo de rede: já está na fila do receptor.
    let got = messages(&b.poll());
    let expected: Vec<Vec<u8>> = (0..100u32).map(|i| i.to_le_bytes().to_vec()).collect();
    assert_eq!(got, expected);
    assert!(b.poll().is_empty(), "poll drena a fila");
}

#[test]
fn rf_ses_06_local_eventos_de_conexao_na_criacao() {
    let rede = LocalNetwork::new();
    let mut a = rede.endpoint("a").unwrap();
    let mut b = rede.endpoint("b").unwrap();
    let mut c = rede.endpoint("c").unwrap();
    let conn = |p: &str| TransportEvent::PeerConnected { peer: p.into() };
    assert_eq!(a.poll(), vec![conn("b"), conn("c")]);
    assert_eq!(b.poll(), vec![conn("a"), conn("c")]);
    assert_eq!(c.poll(), vec![conn("a"), conn("b")]);
    assert_eq!(
        a.connected_peers(),
        vec![PeerId::new("b"), PeerId::new("c")]
    );
}

#[test]
fn local_identificador_repetido_e_recusado() {
    let rede = LocalNetwork::new();
    let _a = rede.endpoint("a").unwrap();
    assert!(matches!(
        rede.endpoint("a"),
        Err(TransportError::PeerAlreadyExists(_))
    ));
    assert!(matches!(
        rede.disconnect(&"a".into(), &"x".into()),
        Err(TransportError::UnknownPeer(_))
    ));
}

#[test]
fn rf_ses_08_local_arquivo_corrompido_e_reenviado() {
    let rede = LocalNetwork::new();
    let mut a = rede.endpoint("a").unwrap();
    let mut b = rede.endpoint("b").unwrap();
    let (a_id, b_id) = (PeerId::new("a"), PeerId::new("b"));
    a.poll();
    b.poll();
    rede.corrupt_next_files(&a_id, &b_id, 2).unwrap();
    let data = vec![7u8; 1000];
    a.send_file(&b_id, FileId::new("take"), data.clone())
        .unwrap();

    let eb = b.poll();
    let rejected = eb
        .iter()
        .filter(|e| matches!(e, TransportEvent::FileRejected { .. }))
        .count();
    assert_eq!(rejected, 2, "duas cópias corrompidas recusadas");
    assert!(matches!(
        eb.last(),
        Some(TransportEvent::FileReceived { bytes, sha256, .. })
            if *bytes == data && *sha256 == Sha256Digest::of(&data)
    ));
    let attempts: Vec<u32> = a
        .poll()
        .into_iter()
        .filter_map(|e| match e {
            TransportEvent::FileResent { attempt, .. } => Some(attempt),
            _ => None,
        })
        .collect();
    assert_eq!(attempts, vec![2, 3]);
    assert_eq!(a.pending_files().len(), 1, "ainda não confirmado");
    b.acknowledge_file(&a_id, &FileId::new("take")).unwrap();
    assert_eq!(
        a.poll(),
        vec![TransportEvent::FileAcknowledged {
            to: b_id,
            file_id: FileId::new("take"),
        }]
    );
}

#[test]
fn local_transport_pode_atravessar_threads() {
    fn assert_send<T: Send>() {}
    assert_send::<LocalTransport>();
    assert_send::<LocalNetwork>();
}

#[test]
fn local_transport_como_objeto() {
    let rede = LocalNetwork::new();
    let mut boxed: Vec<Box<dyn Transport>> = vec![
        Box::new(rede.endpoint("a").unwrap()),
        Box::new(rede.endpoint("b").unwrap()),
    ];
    boxed[0].send(&"b".into(), b"x".to_vec()).unwrap();
    assert_eq!(messages(&boxed[1].poll()), vec![b"x".to_vec()]);
}
