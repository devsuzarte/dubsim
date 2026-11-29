//! Testes automáticos da V7 em loopback (sem rede real).

use std::net::SocketAddr;
use std::time::Duration;

use v7_lan::*;

fn pasta(nome: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("v7-lan-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

#[test]
fn c6_vinte_takes_integros_em_loopback() {
    let dir = pasta("integros");
    let (addr, h) = host(0, dir.clone()).unwrap();
    let destino: SocketAddr = ([127, 0, 0, 1], addr.port()).into();
    let p = participante(destino, 20, &[]).unwrap();
    let r = h.join().unwrap().unwrap();
    assert_eq!(p.confirmados, 20);
    assert_eq!(r.recebidos_integros, 20);
    assert_eq!(r.recusados, 0);
    for n in 1..=20u32 {
        let gravado = std::fs::read(dir.join(format!("take-{n:02}.bin"))).unwrap();
        assert_eq!(sha256_hex(&gravado), sha256_hex(&take_sintetico(n)));
    }
}

#[test]
fn rf_ses_08_copia_corrompida_e_recusada_e_reenviada() {
    let (addr, h) = host(0, pasta("corrompido")).unwrap();
    let destino: SocketAddr = ([127, 0, 0, 1], addr.port()).into();
    let p = participante(destino, 20, &[3, 7, 20]).unwrap();
    let r = h.join().unwrap().unwrap();
    assert_eq!(p.confirmados, 20);
    assert_eq!(p.reenvios, 3);
    assert_eq!(r.recusados, 3);
    assert_eq!(r.recebidos_integros, 20);
}

#[test]
fn rf_lan_02_anuncio_e_descoberta() {
    // Porta UDP livre só para o teste; o anúncio vai em unicast para 127.0.0.1.
    let porta = {
        let s = std::net::UdpSocket::bind(("127.0.0.1", 0)).unwrap();
        s.local_addr().unwrap().port()
    };
    let escuta = std::thread::spawn(move || descobrir(porta, Duration::from_secs(5)).unwrap());
    std::thread::sleep(Duration::from_millis(200));
    let destino: SocketAddr = ([127, 0, 0, 1], porta).into();
    anunciar(
        &Anuncio::novo("Sala do teste", 47_800),
        destino,
        5,
        Duration::from_millis(100),
    )
    .unwrap();
    let (a, addr, t) = escuta.join().unwrap().expect("anúncio recebido");
    assert_eq!(a.sala, "Sala do teste");
    assert_eq!(addr.port(), 47_800);
    assert!(t < Duration::from_secs(5));
}

#[test]
fn quadro_ida_e_volta() {
    let mut buf = Vec::new();
    let cab = Cabecalho::Take {
        id: "take-01".into(),
        sha256: "ab".into(),
    };
    escrever_quadro(&mut buf, &cab, &[1, 2, 3]).unwrap();
    let (c, d) = ler_quadro(&mut buf.as_slice()).unwrap();
    assert_eq!(c, cab);
    assert_eq!(d, vec![1, 2, 3]);
}
