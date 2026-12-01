//! Descoberta de salas por UDP broadcast na sub-rede (RF-LAN-01, RF-LAN-02).
//!
//! O host anuncia `{"app":"dubsim","protocolo":1,"codigo":"K7M2QX","porta":47800}`
//! a cada [`ANNOUNCE_INTERVAL`] para `255.255.255.255:`[`DISCOVERY_PORT`]. O
//! participante escuta nessa porta e devolve o endereço de quem anunciou o
//! código procurado, com a porta TCP anunciada.
//!
//! Além do anúncio, o host **responde a perguntas** ([`respond`]): o
//! participante pergunta por broadcast `{"app":"dubsim","protocolo":1,
//! "procuro":"K7M2QX"}` e o host devolve o anúncio direto para ele. Assim o
//! participante não precisa de porta de entrada liberada no firewall (a
//! resposta unicast a um broadcast que ele mesmo enviou é aceita pelo Windows
//! por padrão); só o host precisa (UDP [`DISCOVERY_PORT`] e a porta TCP).
//!
//! Anúncios e perguntas saem para o broadcast de **cada interface IPv4**
//! ([`broadcast_targets`]), além de `255.255.255.255` e `127.0.0.1`: no
//! Windows o broadcast limitado sai por uma interface só, que pode ser um
//! adaptador virtual (Hyper-V, WSL, VPN). Quando nada disso funciona (rede com
//! isolamento de clientes Wi-Fi), o participante entra por endereço e porta
//! digitados (RF-LAN-02).

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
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

/// Pergunta do participante: "quem tem a sala `procuro`?".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Query {
    /// Sempre `"dubsim"`.
    pub app: String,
    /// Versão do protocolo de rede do participante.
    pub protocolo: u32,
    /// Código procurado.
    pub procuro: String,
}

/// Endereço IPv4 deste computador numa interface de rede.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalAddr {
    /// Nome da interface (no Windows, o nome amigável: "Wi-Fi", "Ethernet").
    pub interface: String,
    /// Endereço IPv4.
    pub ip: Ipv4Addr,
    /// Broadcast da sub-rede, se houver.
    pub broadcast: Option<Ipv4Addr>,
    /// Parece adaptador virtual (Hyper-V, WSL, VirtualBox, VMware, VPN...).
    pub virtual_hint: bool,
}

const VIRTUAIS: [&str; 14] = [
    "vethernet",
    "hyper-v",
    "wsl",
    "virtualbox",
    "vmware",
    "vbox",
    "docker",
    "loopback",
    "bluetooth",
    "tailscale",
    "zerotier",
    "hamachi",
    "vpn",
    "tap",
];

fn eh_virtual(nome: &str) -> bool {
    let n = nome.to_lowercase();
    VIRTUAIS.iter().any(|v| n.contains(v))
}

/// Endereços IPv4 deste computador (sem loopback), os mais prováveis primeiro:
/// interfaces reais antes das virtuais, redes domésticas (`192.168.x`) antes
/// de `10.x` e `172.16–31.x`, e o resto depois.
pub fn local_ipv4s() -> Vec<LocalAddr> {
    let mut v: Vec<LocalAddr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(a) if !a.ip.is_loopback() && !a.ip.is_link_local() => {
                Some(LocalAddr {
                    virtual_hint: eh_virtual(&i.name),
                    interface: i.name,
                    ip: a.ip,
                    broadcast: a.broadcast.or_else(|| {
                        (a.prefixlen > 0 && a.prefixlen < 31)
                            .then(|| Ipv4Addr::from(u32::from(a.ip) | (u32::MAX >> a.prefixlen)))
                    }),
                })
            }
            _ => None,
        })
        .collect();
    let peso = |a: &LocalAddr| {
        let o = a.ip.octets();
        let rede = if o[0] == 192 && o[1] == 168 {
            0
        } else if o[0] == 10 {
            1
        } else if o[0] == 172 && (16..32).contains(&o[1]) {
            2
        } else {
            3
        };
        (u8::from(a.virtual_hint), rede)
    };
    v.sort_by_key(peso);
    v
}

/// Destinos de broadcast para a porta `port`: o broadcast de cada interface,
/// o broadcast limitado e `127.0.0.1` (host e participante no mesmo PC).
pub fn broadcast_targets(port: u16) -> Vec<SocketAddr> {
    let mut alvos: Vec<SocketAddr> = local_ipv4s()
        .into_iter()
        .filter_map(|a| a.broadcast)
        .map(|b| SocketAddr::new(IpAddr::V4(b), port))
        .collect();
    for extra in [Ipv4Addr::BROADCAST, Ipv4Addr::LOCALHOST] {
        let a = SocketAddr::new(IpAddr::V4(extra), port);
        if !alvos.contains(&a) {
            alvos.push(a);
        }
    }
    alvos.dedup();
    alvos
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
    announce_each(code, tcp_port, || broadcast_targets(DISCOVERY_PORT))
}

/// Como [`announce`], para um destino escolhido (outra porta configurada ou
/// `127.0.0.1` em testes).
///
/// # Erros
/// Os de [`announce`].
pub fn announce_to(code: &str, tcp_port: u16, dest: SocketAddr) -> io::Result<AnnounceHandle> {
    announce_each(code, tcp_port, move || vec![dest])
}

fn announcement(code: &str, tcp_port: u16) -> Announcement {
    Announcement {
        app: APP_TAG.into(),
        protocolo: PROTOCOL_VERSION,
        codigo: normalize_room_code(code).unwrap_or_else(|| code.trim().to_uppercase()),
        porta: tcp_port,
    }
}

fn announce_each(
    code: &str,
    tcp_port: u16,
    targets: impl Fn() -> Vec<SocketAddr> + Send + 'static,
) -> io::Result<AnnounceHandle> {
    let sock = UdpSocket::bind(("0.0.0.0", 0))?;
    sock.set_broadcast(true)?;
    let bytes = serde_json::to_vec(&announcement(code, tcp_port)).map_err(io::Error::other)?;
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let thread = thread::Builder::new()
        .name("dubsim-net-anuncio".into())
        .spawn(move || {
            let mut destinos = targets();
            let mut desde = Instant::now();
            while !flag.load(Ordering::SeqCst) {
                // interfaces mudam (Wi-Fi reconecta): recalcula a cada 10 s
                if desde.elapsed() > Duration::from_secs(10) {
                    destinos = targets();
                    desde = Instant::now();
                }
                for d in &destinos {
                    let _ = sock.send_to(&bytes, d);
                }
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
    find_with(
        code,
        timeout,
        DISCOVERY_PORT,
        broadcast_targets(DISCOVERY_PORT),
    )
}

/// Busca ativa e passiva ao mesmo tempo: pergunta pela sala nos `targets` a cada
/// 300 ms (o host responde direto, ver [`respond`]) e, se a porta `udp_port`
/// estiver livre neste computador, também escuta os anúncios.
///
/// # Erros
/// Falha ao abrir o soquete da pergunta.
pub fn find_with(
    code: &str,
    timeout: Duration,
    udp_port: u16,
    targets: Vec<SocketAddr>,
) -> io::Result<Option<SocketAddr>> {
    let wanted = normalize_room_code(code).unwrap_or_else(|| code.trim().to_uppercase());
    let pergunta = UdpSocket::bind(("0.0.0.0", 0))?;
    pergunta.set_broadcast(true)?;
    pergunta.set_read_timeout(Some(Duration::from_millis(50)))?;
    // no mesmo PC do host a porta já está ocupada pelo host: só a pergunta basta
    let escuta = UdpSocket::bind(("0.0.0.0", udp_port)).ok();
    if let Some(e) = &escuta {
        e.set_read_timeout(Some(Duration::from_millis(50)))?;
    }
    let q = serde_json::to_vec(&Query {
        app: APP_TAG.into(),
        protocolo: PROTOCOL_VERSION,
        procuro: wanted.clone(),
    })
    .map_err(io::Error::other)?;
    let deadline = Instant::now() + timeout;
    let mut ultima: Option<Instant> = None;
    let mut buf = [0u8; 2048];
    while Instant::now() < deadline {
        if ultima.is_none_or(|t| t.elapsed() >= Duration::from_millis(300)) {
            for t in &targets {
                let _ = pergunta.send_to(&q, t);
            }
            ultima = Some(Instant::now());
        }
        for sock in std::iter::once(&pergunta).chain(escuta.iter()) {
            match sock.recv_from(&mut buf) {
                Ok((n, from)) => {
                    if let Some(a) = parse_announcement(&buf[..n], &wanted) {
                        return Ok(Some(SocketAddr::new(from.ip(), a.porta)));
                    }
                }
                Err(e) if transitorio(&e) => {}
                Err(e) => return Err(e),
            }
        }
    }
    Ok(None)
}

fn parse_announcement(bytes: &[u8], wanted: &str) -> Option<Announcement> {
    let a = serde_json::from_slice::<Announcement>(bytes).ok()?;
    (a.app == APP_TAG && a.protocolo == PROTOCOL_VERSION && a.codigo == wanted).then_some(a)
}

// ConnectionReset: no Windows, um ICMP "porta inalcançável" pode aparecer como
// erro no recv de UDP; não é fatal para a busca.
fn transitorio(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock
            | io::ErrorKind::TimedOut
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::Interrupted
    )
}

/// O host responde às perguntas pela sala `code` na porta [`DISCOVERY_PORT`]
/// até o handle ser descartado.
///
/// # Erros
/// A porta UDP já está em uso (outra sala aberta neste computador).
pub fn respond(code: &str, tcp_port: u16) -> io::Result<AnnounceHandle> {
    respond_on_port(code, tcp_port, DISCOVERY_PORT)
}

/// Como [`respond`], numa porta UDP escolhida.
///
/// # Erros
/// Os de [`respond`].
pub fn respond_on_port(code: &str, tcp_port: u16, udp_port: u16) -> io::Result<AnnounceHandle> {
    let sock = UdpSocket::bind(("0.0.0.0", udp_port))?;
    sock.set_read_timeout(Some(Duration::from_millis(100)))?;
    let msg = announcement(code, tcp_port);
    let resposta = serde_json::to_vec(&msg).map_err(io::Error::other)?;
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let thread = thread::Builder::new()
        .name("dubsim-net-resposta".into())
        .spawn(move || {
            let mut buf = [0u8; 2048];
            while !flag.load(Ordering::SeqCst) {
                if let Ok((n, from)) = sock.recv_from(&mut buf) {
                    let Ok(q) = serde_json::from_slice::<Query>(&buf[..n]) else {
                        continue;
                    };
                    if q.app == APP_TAG
                        && q.protocolo == PROTOCOL_VERSION
                        && q.procuro == msg.codigo
                    {
                        let _ = sock.send_to(&resposta, from);
                    }
                }
            }
        })?;
    Ok(AnnounceHandle {
        stop,
        thread: Some(thread),
    })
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
                if let Some(a) = parse_announcement(&buf[..n], &wanted) {
                    return Ok(Some(SocketAddr::new(from.ip(), a.porta)));
                }
            }
            Err(e) if transitorio(&e) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}
