//! O transporte LAN em loopback passa na suíte de contrato do transporte
//! (RF-SES-06, RF-SES-08) e nos cenários próprios da LAN.

use std::net::{SocketAddr, TcpListener};
use std::thread;
use std::time::{Duration, Instant};

use dubsim_domain::ParticipantId;
use dubsim_net::teste::LoopbackNetwork;
use dubsim_net::{discovery, room_code, LanTransport};
use dubsim_transport::contract::{self, ContractNetwork};
use dubsim_transport::{FileId, PeerId, Sha256Digest, Transport, TransportEvent};

fn pid(s: &str) -> PeerId {
    PeerId::new(s)
}

fn loopback() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 0))
}

/// Junta eventos de `t` até `pred` valer (ou falha após 20 s).
fn wait_for(
    t: &mut LanTransport,
    acc: &mut Vec<TransportEvent>,
    what: &str,
    pred: impl Fn(&[TransportEvent]) -> bool,
) {
    let start = Instant::now();
    loop {
        acc.extend(t.poll());
        if pred(acc) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "tempo esgotado: {what}"
        );
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn rf_ses_06_suite_de_contrato_do_transporte_lan() {
    let report = contract::run_all(LoopbackNetwork::new);
    report.assert_complete();
    assert_eq!(
        report.passed.len(),
        contract::cases::<LoopbackNetwork>().len()
    );
}

#[test]
fn rf_lan_06_take_grande_em_blocos_chega_integro() {
    let mut net = LoopbackNetwork::new();
    let mut host = net.create_endpoint(&pid("host"));
    let mut ana = net.create_endpoint(&pid("ana"));
    // 10 s, 48 kHz, 24 bits, mono (como o take da V7): vários blocos.
    let take: Vec<u8> = (0..1_440_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    let fid = FileId::new("f1/f1-t1");
    ana.send_file(&pid("host"), fid.clone(), take.clone())
        .unwrap();
    net.settle();
    let recebido = host
        .poll()
        .into_iter()
        .find_map(|e| match e {
            TransportEvent::FileReceived { bytes, sha256, .. } => Some((bytes, sha256)),
            _ => None,
        })
        .expect("take recebido");
    assert_eq!(recebido.0, take);
    assert_eq!(recebido.1, Sha256Digest::of(&take));
    host.acknowledge_file(&pid("ana"), &fid).unwrap();
    net.settle();
    assert!(ana.pending_files().is_empty());
}

#[test]
fn rf_lan_08_participante_que_cai_reconecta_sozinho() {
    let mut host = LanTransport::bind(ParticipantId::new("host"), loopback()).unwrap();
    let addr = host.local_addr();
    let mut ana = LanTransport::join(ParticipantId::new("ana"), addr).unwrap();
    let (mut eh, mut ea) = (Vec::new(), Vec::new());
    wait_for(&mut host, &mut eh, "host vê ana", |e| {
        e.contains(&TransportEvent::PeerConnected { peer: pid("ana") })
    });

    // Queda vista dos dois lados; o participante disca de novo sozinho.
    let probe = ana.probe();
    probe.block(&pid("host"));
    ana.send(&pid("host"), b"durante a queda".to_vec()).unwrap();
    wait_for(&mut ana, &mut ea, "ana vê a queda", |e| {
        e.contains(&TransportEvent::PeerDisconnected { peer: pid("host") })
    });
    probe.unblock(&pid("host"));
    wait_for(&mut host, &mut eh, "mensagem após reconexão", |e| {
        e.iter().any(
            |x| matches!(x, TransportEvent::Message { bytes, .. } if bytes == b"durante a queda"),
        )
    });
    let conexoes = eh
        .iter()
        .filter(|e| matches!(e, TransportEvent::PeerConnected { .. }))
        .count();
    assert_eq!(conexoes, 2, "conexão inicial e reconexão: {eh:?}");
}

#[test]
fn rf_lan_08_reentrada_de_processo_novo_gera_peer_connected() {
    let mut host = LanTransport::bind(ParticipantId::new("host"), loopback()).unwrap();
    let addr = host.local_addr();
    let mut eh = Vec::new();
    {
        let mut ana = LanTransport::join(ParticipantId::new("ana"), addr).unwrap();
        ana.send(&pid("host"), b"primeira".to_vec()).unwrap();
        wait_for(&mut host, &mut eh, "primeira mensagem", |e| {
            e.iter()
                .any(|x| matches!(x, TransportEvent::Message { .. }))
        });
    } // o "aplicativo" da Ana fecha
    wait_for(&mut host, &mut eh, "queda percebida", |e| {
        e.contains(&TransportEvent::PeerDisconnected { peer: pid("ana") })
    });
    let mut ana = LanTransport::join(ParticipantId::new("ana"), addr).unwrap();
    ana.send(&pid("host"), b"segunda".to_vec()).unwrap();
    wait_for(&mut host, &mut eh, "segunda mensagem", |e| {
        e.iter()
            .any(|x| matches!(x, TransportEvent::Message { bytes, .. } if bytes == b"segunda"))
    });
    let mensagens: Vec<&[u8]> = eh
        .iter()
        .filter_map(|e| match e {
            TransportEvent::Message { bytes, .. } => Some(bytes.as_slice()),
            _ => None,
        })
        .collect();
    assert_eq!(mensagens, vec![&b"primeira"[..], &b"segunda"[..]]);
    assert_eq!(host.connected_peers(), vec![pid("ana")]);
}

#[test]
fn rf_lan_08_host_que_fecha_e_percebido_pelo_participante() {
    let host = LanTransport::bind(ParticipantId::new("host"), loopback()).unwrap();
    let mut ana = LanTransport::join(ParticipantId::new("ana"), host.local_addr()).unwrap();
    let mut ea = Vec::new();
    drop(host);
    wait_for(&mut ana, &mut ea, "queda do host", |e| {
        e.contains(&TransportEvent::PeerDisconnected { peer: pid("host") })
    });
    // Envio para o host caído fica na fila (não é erro).
    ana.send(&pid("host"), b"x".to_vec()).unwrap();
    ana.send_file(&pid("host"), FileId::new("f1/t1"), vec![1, 2, 3])
        .unwrap();
    assert_eq!(ana.pending_files().len(), 1);
}

#[test]
fn rf_ses_07_versao_de_protocolo_diferente_e_recusada() {
    // Servidor falso que responde com protocolo 99.
    let listener = TcpListener::bind(loopback()).unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        use std::io::{Read, Write};
        let (mut s, _) = listener.accept().unwrap();
        let json = br#"{"tipo":"ola","app":"dubsim","protocolo":99,"par":"host","instancia":5}"#;
        let mut frame = Vec::new();
        frame.extend_from_slice(&(json.len() as u32).to_be_bytes());
        frame.extend_from_slice(json);
        frame.extend_from_slice(&0u32.to_be_bytes());
        s.write_all(&frame).unwrap();
        let mut sink = Vec::new();
        let _ = s.read_to_end(&mut sink);
    });
    let err = match LanTransport::join(ParticipantId::new("ana"), addr) {
        Ok(_) => panic!("conexão com protocolo diferente deveria falhar"),
        Err(e) => e,
    };
    assert!(err.to_string().contains("versão de protocolo"), "{err}");
    server.join().unwrap();
}

#[test]
fn rf_lan_02_host_inalcancavel_da_erro() {
    // Porta que acabou de ser liberada: ninguém escuta.
    let addr = TcpListener::bind(loopback()).unwrap().local_addr().unwrap();
    assert!(LanTransport::join(ParticipantId::new("ana"), addr).is_err());
}

#[test]
fn rf_lan_02_descoberta_por_anuncio_udp() {
    let porta_udp = std::net::UdpSocket::bind(loopback())
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let codigo = room_code();
    let destino = SocketAddr::from(([127, 0, 0, 1], porta_udp));
    let _outra = discovery::announce_to("ZZZZZZ", 1111, destino).unwrap();
    let _anuncio = discovery::announce_to(&codigo, 47_800, destino).unwrap();
    let achado = discovery::find_on_port(&codigo.to_lowercase(), Duration::from_secs(5), porta_udp)
        .unwrap()
        .expect("sala encontrada em até 5 s");
    assert_eq!(achado, SocketAddr::from(([127, 0, 0, 1], 47_800)));
}

#[test]
fn rf_lan_02_codigo_errado_nao_e_encontrado() {
    let porta_udp = std::net::UdpSocket::bind(loopback())
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let destino = SocketAddr::from(([127, 0, 0, 1], porta_udp));
    let _anuncio = discovery::announce_to("ABCDEF", 47_800, destino).unwrap();
    let achado = discovery::find_on_port("XYZ234", Duration::from_millis(1500), porta_udp).unwrap();
    assert_eq!(achado, None);
}

#[test]
fn rf_lan_02_pergunta_e_resposta_sem_porta_de_entrada_no_participante() {
    // o host responde numa porta escolhida; o participante pergunta de uma porta
    // efêmera (como atrás de um firewall que só aceita respostas)
    let porta_udp = std::net::UdpSocket::bind(loopback())
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let codigo = room_code();
    let _resposta = discovery::respond_on_port(&codigo, 47_800, porta_udp).unwrap();
    let alvo = SocketAddr::from(([127, 0, 0, 1], porta_udp));
    // a porta de escuta passiva já está ocupada pelo host (mesmo PC): só a pergunta funciona
    let achado = discovery::find_with(&codigo, Duration::from_secs(5), porta_udp, vec![alvo])
        .unwrap()
        .expect("o host respondeu à pergunta");
    assert_eq!(achado, SocketAddr::from(([127, 0, 0, 1], 47_800)));
    let nada =
        discovery::find_with("XYZ234", Duration::from_millis(800), porta_udp, vec![alvo]).unwrap();
    assert_eq!(nada, None);
}

#[test]
fn rf_lan_02_enderecos_locais_sem_loopback() {
    for a in discovery::local_ipv4s() {
        assert!(!a.ip.is_loopback(), "{a:?}");
    }
    let alvos = discovery::broadcast_targets(47_801);
    assert!(alvos.contains(&SocketAddr::from(([255, 255, 255, 255], 47_801))));
    assert!(alvos.contains(&SocketAddr::from(([127, 0, 0, 1], 47_801))));
}

#[test]
fn rf_ses_06_mensagem_maior_que_um_quadro_chega_inteira() {
    let mut net = LoopbackNetwork::new();
    let mut a = net.create_endpoint(&pid("a"));
    let mut b = net.create_endpoint(&pid("b"));
    let grande: Vec<u8> = (0..dubsim_net::MAX_DATA + 1000)
        .map(|i| (i % 251) as u8)
        .collect();
    a.send(&pid("b"), grande.clone()).unwrap();
    a.send(&pid("b"), b"depois".to_vec()).unwrap();
    net.settle();
    let msgs: Vec<Vec<u8>> = b
        .poll()
        .into_iter()
        .filter_map(|e| match e {
            TransportEvent::Message { bytes, .. } => Some(bytes),
            _ => None,
        })
        .collect();
    assert_eq!(msgs.len(), 2);
    assert!(msgs[0] == grande, "mensagem grande íntegra");
    assert_eq!(msgs[1], b"depois");
}
