//! Descoberta de salas por UDP broadcast na sub-rede (RF-LAN-01, RF-LAN-02).
//!
//! O host anuncia `{"app":"dubsim","protocolo":1,"codigo":"K7M2QX","porta":47800}`
//! a cada [`ANNOUNCE_INTERVAL`] para `255.255.255.255:`[`DISCOVERY_PORT`]. O
//! participante escuta nessa porta e devolve o endereço de quem anunciou o
//! código procurado, com a porta TCP anunciada.
//!
//! **[A verificar]** no Windows: se o Firewall deixa passar o broadcast UDP
//! (entrada na porta [`DISCOVERY_PORT`]) sem regra explícita, se o broadcast
//! limitado (`255.255.255.255`) sai por todas as interfaces em computadores
//! com mais de um adaptador e se roteadores com isolamento de clientes Wi-Fi
//! entregam o anúncio. Quando a descoberta não funciona, o participante
//! entra por endereço e porta digitados (RF-LAN-02).

use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::room::normalize_room_code;
use crate::wire::{APP_TAG, PROTOCOL_VERSION};

/// Porta UDP fixa do anúncio de salas.
pub const DISCOVERY_PORT: u16 = 47_801;

/// Intervalo entre anúncios.
pub const ANNOUNCE_INTERVAL: Duration = Duration::from_secs(1);

/// Conteúdo do anúncio (JSON em um datagrama).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Announcement {
    /// Sempre `"dubsim"`.
    pub app: String,
    /// Versão do protocolo de rede do host.
    pub protocolo: u32,
    /// Código da sala.
    pub codigo: String,
    /// Porta TCP do host.
    pub porta: u16,
}

/// Anúncio em andamento; para ao ser descartado.
pub struct AnnounceHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl AnnounceHandle {
    /// Para de anunciar (o mesmo que descartar).
    pub fn stop(self) {}
}

impl Drop for AnnounceHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Anuncia a sala `code` (porta TCP `tcp_port`) na sub-rede, por broadcast
/// para a porta [`DISCOVERY_PORT`], até o [`AnnounceHandle`] ser descartado.
///
/// # Erros
/// Falha ao abrir o soquete UDP ou ao habilitar broadcast. Falhas de envio
/// depois disso (rede ausente) são ignoradas e o anúncio continua tentando.
pub fn announce(code: &str, tcp_port: u16) -> io::Result<AnnounceHandle> {
    announce_to(
        code,
        tcp_port,
        SocketAddr::from(([255, 255, 255, 255], DISCOVERY_PORT)),
    )
}

/// Como [`announce`], para um destino escolhido (outra porta configurada ou
/// `127.0.0.1` em testes).
///
/// # Erros
/// Os de [`announce`].
pub fn announce_to(code: &str, tcp_port: u16, dest: SocketAddr) -> io::Result<AnnounceHandle> {
    let sock = UdpSocket::bind(("0.0.0.0", 0))?;
    sock.set_broadcast(true)?;
    let msg = Announcement {
        app: APP_TAG.into(),
        protocolo: PROTOCOL_VERSION,
        codigo: normalize_room_code(code).unwrap_or_else(|| code.trim().to_uppercase()),
        porta: tcp_port,
    };
    let bytes = serde_json::to_vec(&msg).map_err(io::Error::other)?;
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let thread = thread::Builder::new()
        .name("dubsim-net-anuncio".into())
        .spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                let _ = sock.send_to(&bytes, dest);
                let t0 = Instant::now();
                while t0.elapsed() < ANNOUNCE_INTERVAL && !flag.load(Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(20));
                }
            }
        })?;
    Ok(AnnounceHandle {
        stop,
        thread: Some(thread),
    })
}

/// Procura a sala `code` por até `timeout` na porta [`DISCOVERY_PORT`].
/// Devolve o endereço TCP do host (IP de quem anunciou + porta anunciada).
///
/// # Erros
/// Falha ao abrir a porta UDP (por exemplo, outra busca aberta no mesmo
/// computador).
pub fn find(code: &str, timeout: Duration) -> io::Result<Option<SocketAddr>> {
    find_on_port(code, timeout, DISCOVERY_PORT)
}

/// Como [`find`], escutando na porta UDP dada.
///
/// # Erros
/// Os de [`find`].
pub fn find_on_port(
    code: &str,
    timeout: Duration,
    udp_port: u16,
) -> io::Result<Option<SocketAddr>> {
    let wanted = normalize_room_code(code).unwrap_or_else(|| code.trim().to_uppercase());
    let sock = UdpSocket::bind(("0.0.0.0", udp_port))?;
    sock.set_read_timeout(Some(Duration::from_millis(100)))?;
    let deadline = Instant::now() + timeout;
    let mut buf = [0u8; 2048];
    while Instant::now() < deadline {
        match sock.recv_from(&mut buf) {
            Ok((n, from)) => {
                let Ok(a) = serde_json::from_slice::<Announcement>(&buf[..n]) else {
                    continue;
                };
                if a.app == APP_TAG && a.protocolo == PROTOCOL_VERSION && a.codigo == wanted {
                    return Ok(Some(SocketAddr::new(from.ip(), a.porta)));
                }
            }
            // ConnectionReset: no Windows, um ICMP "porta inalcançável" pode
            // aparecer como erro no recv de UDP; não é fatal para a busca.
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}
