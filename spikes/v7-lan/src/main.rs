//! V7 — CLI. Uso:
//!   v7-lan host [--porta 47800] [--sala "Estúdio"] [--pasta out/recebidos]
//!   v7-lan participante --descobrir [--takes 20] [--corromper 3,7]
//!   v7-lan participante --endereco 192.168.0.10:47800 [--takes 20] [--corromper 3,7]
//! Resultados também em `out/v7-resultado.txt`.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{SocketAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::time::Duration;

use v7_lan::*;

fn arg(v: &[String], nome: &str) -> Option<String> {
    v.iter()
        .position(|a| a == nome)
        .and_then(|i| v.get(i + 1).cloned())
}

fn registrar(texto: &str) {
    println!("{texto}");
    let _ = fs::create_dir_all("out");
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open("out/v7-resultado.txt")
    {
        let _ = writeln!(f, "{texto}");
    }
}

fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    match v.first().map(String::as_str) {
        Some("host") => {
            let porta: u16 = arg(&v, "--porta")
                .and_then(|p| p.parse().ok())
                .unwrap_or(PORTA_PADRAO);
            let sala = arg(&v, "--sala").unwrap_or_else(|| "Estúdio de teste".into());
            let pasta = PathBuf::from(arg(&v, "--pasta").unwrap_or_else(|| "out/recebidos".into()));
            let (addr, h) = host(porta, pasta).unwrap_or_else(|e| {
                eprintln!("erro ao escutar na porta {porta}: {e}");
                std::process::exit(1)
            });
            println!("Host escutando em {addr} (TCP). Anunciando a sala \"{sala}\" por UDP na porta {PORTA_ANUNCIO}.");
            println!("Na primeira vez, o Windows pode perguntar se permite o acesso à rede: anote o que apareceu.");
            let anuncio = Anuncio::novo(&sala, addr.port());
            std::thread::spawn(move || {
                let destino: SocketAddr = ([255, 255, 255, 255], PORTA_ANUNCIO).into();
                let _ = anunciar(&anuncio, destino, 600, Duration::from_secs(1));
            });
            match h.join().expect("thread do host") {
                Ok(r) => registrar(&format!(
                    "HOST: {} takes íntegros gravados, {} cópias recusadas, {:.1} MB em {:.2} s ({:.1} MB/s) -> C6 {}",
                    r.recebidos_integros,
                    r.recusados,
                    r.bytes as f64 / 1e6,
                    r.duracao.as_secs_f64(),
                    r.bytes as f64 / 1e6 / r.duracao.as_secs_f64().max(1e-9),
                    if r.recebidos_integros == 20 { "APROVADO" } else { "REPROVADO" }
                )),
                Err(e) => registrar(&format!("HOST: erro {e}")),
            }
        }
        Some("participante") => {
            let takes: u32 = arg(&v, "--takes")
                .and_then(|p| p.parse().ok())
                .unwrap_or(20);
            let corromper: Vec<u32> = arg(&v, "--corromper")
                .map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect())
                .unwrap_or_default();
            let destino = if v.iter().any(|a| a == "--descobrir") {
                println!("Procurando salas na rede local por até 5 s...");
                match descobrir(PORTA_ANUNCIO, Duration::from_secs(5)) {
                    Ok(Some((a, addr, t))) => {
                        registrar(&format!(
                            "DESCOBERTA: sala \"{}\" em {addr} após {:.2} s (RF-LAN-02: ≤ 5 s)",
                            a.sala,
                            t.as_secs_f64()
                        ));
                        addr
                    }
                    Ok(None) => {
                        registrar("DESCOBERTA: nenhuma sala em 5 s. Tente --endereco IP:porta.");
                        std::process::exit(1)
                    }
                    Err(e) => {
                        eprintln!("erro na descoberta: {e}");
                        std::process::exit(1)
                    }
                }
            } else {
                let txt = arg(&v, "--endereco").unwrap_or_else(|| {
                    eprintln!("informe --descobrir ou --endereco IP:porta");
                    std::process::exit(2)
                });
                txt.to_socket_addrs()
                    .ok()
                    .and_then(|mut i| i.next())
                    .unwrap_or_else(|| {
                        eprintln!("endereço inválido: {txt}");
                        std::process::exit(2)
                    })
            };
            match participante(destino, takes, &corromper) {
                Ok(r) => {
                    let mut t = r.tempos_ms.clone();
                    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    let med = t.get(t.len() / 2).copied().unwrap_or(0.0);
                    let max = t.last().copied().unwrap_or(0.0);
                    registrar(&format!(
                        "PARTICIPANTE: {}/{} takes confirmados íntegros, {} reenvios, mediana {:.0} ms e pior {:.0} ms por take, total {:.2} s",
                        r.confirmados, takes, r.reenvios, med, max, r.duracao.as_secs_f64()
                    ));
                }
                Err(e) => registrar(&format!("PARTICIPANTE: erro {e}")),
            }
        }
        _ => {
            eprintln!("uso: v7-lan host [--porta 47800] [--sala NOME] | participante (--descobrir | --endereco IP:porta) [--takes 20] [--corromper 3,7]");
            std::process::exit(2);
        }
    }
}
