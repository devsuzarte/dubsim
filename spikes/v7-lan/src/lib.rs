//! V7 — protótipo descartável de rede local (tarefa 6.7, critério C6 do ADR-0006).
//!
//! - TCP: o participante envia takes (bytes + SHA-256); o host grava em disco, confere o hash e
//!   responde `ack` (íntegro) ou `recusa` (hash não confere). Recusado é reenviado.
//! - UDP: o host anuncia a sala na sub-rede (broadcast); o participante descobre ou entra por
//!   endereço:porta digitado (RF-LAN-02).
//!
//! Formato de quadro: `u32` (big-endian) com o tamanho do cabeçalho JSON, o cabeçalho, `u64` com o
//! tamanho dos dados e os dados. Só para o protótipo; o protocolo do produto é da Fase 6.

use std::fs;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Porta TCP padrão do protótipo.
pub const PORTA_PADRAO: u16 = 47_800;
/// Porta UDP de anúncio de salas.
pub const PORTA_ANUNCIO: u16 = 47_801;
/// Tamanho de um take sintético: 10 s, 48 kHz, 24 bits, mono.
pub const BYTES_POR_TAKE: usize = 48_000 * 3 * 10;

/// Cabeçalho das mensagens TCP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Cabecalho {
    /// Participante → host: um take.
    Take { id: String, sha256: String },
    /// Participante → host: terminou de enviar.
    Fim,
    /// Host → participante: take gravado e íntegro.
    Ack { id: String },
    /// Host → participante: hash não confere; reenviar.
    Recusa { id: String, motivo: String },
}

/// Anúncio de sala por UDP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anuncio {
    pub app: String,
    pub sala: String,
    pub porta: u16,
    pub versao: u32,
}

impl Anuncio {
    pub fn novo(sala: &str, porta: u16) -> Self {
        Self {
            app: "dubsim-v7".into(),
            sala: sala.into(),
            porta,
            versao: 1,
        }
    }
}

/// SHA-256 em hexadecimal.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Gera o take sintético `n` (determinístico).
pub fn take_sintetico(n: u32) -> Vec<u8> {
    let mut x: u32 = 0x9E37_79B9 ^ n.wrapping_mul(2_654_435_761);
    (0..BYTES_POR_TAKE)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 24) as u8
        })
        .collect()
}

/// Escreve um quadro.
pub fn escrever_quadro(w: &mut impl Write, cab: &Cabecalho, dados: &[u8]) -> io::Result<()> {
    let json = serde_json::to_vec(cab).map_err(io::Error::other)?;
    w.write_all(&(json.len() as u32).to_be_bytes())?;
    w.write_all(&json)?;
    w.write_all(&(dados.len() as u64).to_be_bytes())?;
    w.write_all(dados)?;
    w.flush()
}

/// Lê um quadro.
pub fn ler_quadro(r: &mut impl Read) -> io::Result<(Cabecalho, Vec<u8>)> {
    let mut n4 = [0u8; 4];
    r.read_exact(&mut n4)?;
    let n = u32::from_be_bytes(n4) as usize;
    if n > 64 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "cabeçalho grande demais",
        ));
    }
    let mut json = vec![0u8; n];
    r.read_exact(&mut json)?;
    let cab: Cabecalho = serde_json::from_slice(&json).map_err(io::Error::other)?;
    let mut n8 = [0u8; 8];
    r.read_exact(&mut n8)?;
    let m = u64::from_be_bytes(n8) as usize;
    if m > 512 * 1024 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "dados grandes demais",
        ));
    }
    let mut dados = vec![0u8; m];
    r.read_exact(&mut dados)?;
    Ok((cab, dados))
}

/// Resultado do lado do host.
#[derive(Debug, Default, Clone)]
pub struct RelatorioHost {
    pub recebidos_integros: u32,
    pub recusados: u32,
    pub bytes: u64,
    pub duracao: Duration,
}

/// Atende um participante até receber `Fim`. Grava cada take em `pasta` antes do `ack`.
pub fn atender(stream: TcpStream, pasta: &Path) -> io::Result<RelatorioHost> {
    fs::create_dir_all(pasta)?;
    let inicio = Instant::now();
    let mut leitor = BufReader::new(stream.try_clone()?);
    let mut escritor = BufWriter::new(stream);
    let mut rel = RelatorioHost::default();
    loop {
        let (cab, dados) = ler_quadro(&mut leitor)?;
        match cab {
            Cabecalho::Take { id, sha256 } => {
                let real = sha256_hex(&dados);
                if real == sha256 {
                    let caminho = pasta.join(format!("{}.bin", nome_seguro(&id)));
                    let mut f = fs::File::create(&caminho)?;
                    f.write_all(&dados)?;
                    f.sync_all()?; // durável antes de confirmar (RF-SES-08)
                    rel.recebidos_integros += 1;
                    rel.bytes += dados.len() as u64;
                    escrever_quadro(&mut escritor, &Cabecalho::Ack { id }, &[])?;
                } else {
                    rel.recusados += 1;
                    let motivo = format!("hash esperado {sha256}, recebido {real}");
                    escrever_quadro(&mut escritor, &Cabecalho::Recusa { id, motivo }, &[])?;
                }
            }
            Cabecalho::Fim => break,
            _ => {}
        }
    }
    rel.duracao = inicio.elapsed();
    Ok(rel)
}

fn nome_seguro(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Escuta na porta e atende um participante (porta 0 = porta livre qualquer, para testes).
pub fn host(
    porta: u16,
    pasta: PathBuf,
) -> io::Result<(
    SocketAddr,
    std::thread::JoinHandle<io::Result<RelatorioHost>>,
)> {
    let listener = TcpListener::bind(("0.0.0.0", porta))?;
    let addr = listener.local_addr()?;
    let h = std::thread::spawn(move || {
        let (stream, _) = listener.accept()?;
        atender(stream, &pasta)
    });
    Ok((addr, h))
}

/// Resultado do lado do participante.
#[derive(Debug, Default, Clone)]
pub struct RelatorioParticipante {
    pub confirmados: u32,
    pub reenvios: u32,
    pub tempos_ms: Vec<f64>,
    pub duracao: Duration,
}

/// Envia `quantos` takes ao host. `corromper` lista takes cuja primeira cópia sai corrompida
/// (com o hash do original), para exercitar recusa e reenvio.
pub fn participante(
    destino: SocketAddr,
    quantos: u32,
    corromper: &[u32],
) -> io::Result<RelatorioParticipante> {
    let stream = TcpStream::connect_timeout(&destino, Duration::from_secs(10))?;
    stream.set_nodelay(true)?;
    let mut leitor = BufReader::new(stream.try_clone()?);
    let mut escritor = BufWriter::new(stream);
    let mut rel = RelatorioParticipante::default();
    let inicio = Instant::now();
    for n in 1..=quantos {
        let id = format!("take-{n:02}");
        let dados = take_sintetico(n);
        let sha256 = sha256_hex(&dados);
        let mut tentativa = 0u32;
        let t0 = Instant::now();
        loop {
            tentativa += 1;
            let mut envio = dados.clone();
            if tentativa == 1 && corromper.contains(&n) {
                let meio = envio.len() / 2;
                envio[meio] ^= 0xFF;
            }
            escrever_quadro(
                &mut escritor,
                &Cabecalho::Take {
                    id: id.clone(),
                    sha256: sha256.clone(),
                },
                &envio,
            )?;
            match ler_quadro(&mut leitor)?.0 {
                Cabecalho::Ack { id: ack } if ack == id => break,
                Cabecalho::Recusa { .. } => {
                    rel.reenvios += 1;
                    if tentativa >= 5 {
                        return Err(io::Error::other(format!("{id}: recusado 5 vezes")));
                    }
                }
                outro => return Err(io::Error::other(format!("resposta inesperada: {outro:?}"))),
            }
        }
        rel.confirmados += 1;
        rel.tempos_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    escrever_quadro(&mut escritor, &Cabecalho::Fim, &[])?;
    rel.duracao = inicio.elapsed();
    Ok(rel)
}

/// Anuncia a sala por UDP a cada `intervalo`, `vezes` vezes, para `destino`
/// (broadcast `255.255.255.255:47801` no uso normal).
pub fn anunciar(
    anuncio: &Anuncio,
    destino: SocketAddr,
    vezes: u32,
    intervalo: Duration,
) -> io::Result<()> {
    let sock = UdpSocket::bind(("0.0.0.0", 0))?;
    sock.set_broadcast(true)?;
    let bytes = serde_json::to_vec(anuncio).map_err(io::Error::other)?;
    for _ in 0..vezes {
        sock.send_to(&bytes, destino)?;
        std::thread::sleep(intervalo);
    }
    Ok(())
}

/// Escuta anúncios por até `limite`. Devolve o primeiro anúncio válido, o endereço de quem
/// anunciou (com a porta TCP da sala) e o tempo até chegar.
pub fn descobrir(
    porta_udp: u16,
    limite: Duration,
) -> io::Result<Option<(Anuncio, SocketAddr, Duration)>> {
    let sock = UdpSocket::bind(("0.0.0.0", porta_udp))?;
    sock.set_read_timeout(Some(Duration::from_millis(200)))?;
    let inicio = Instant::now();
    let mut buf = [0u8; 2048];
    while inicio.elapsed() < limite {
        match sock.recv_from(&mut buf) {
            Ok((n, origem)) => {
                if let Ok(a) = serde_json::from_slice::<Anuncio>(&buf[..n]) {
                    if a.app == "dubsim-v7" {
                        let addr = SocketAddr::new(origem.ip(), a.porta);
                        return Ok(Some((a, addr, inicio.elapsed())));
                    }
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}
