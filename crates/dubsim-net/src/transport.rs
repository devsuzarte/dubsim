//! [`LanTransport`]: o contrato [`Transport`] sobre TCP.
//!
//! # Modelo
//!
//! - Um estado compartilhado (`Shared`) por ponto, protegido por um único
//!   `Mutex`, guarda os enlaces com cada par, a fila de eventos, os arquivos
//!   pendentes e os recebidos sem confirmação.
//! - Cada conexão TCP tem uma thread leitora e uma escritora. A leitora
//!   processa os quadros e enfileira eventos; a escritora drena a fila de
//!   saída do enlace. [`Transport::poll`] só retira eventos da fila.
//! - Tudo o que `send`, `send_file` e `acknowledge_file` aceitam vira um
//!   quadro numerado (`seq`) na fila de saída do enlace e só sai dela quando
//!   o par confirma (`Ack`) que recebeu **e processou**. Ao reconectar, cada
//!   lado informa até onde recebeu (`Retomar`) e o outro reenvia o resto; o
//!   receptor descarta números repetidos. Assim nada se perde nem se repete
//!   numa queda.
//! - Reações a um quadro (por exemplo, a recusa de uma cópia corrompida) são
//!   enfileiradas antes de confirmar esse quadro.
//! - Quem discou (o participante, em [`LanTransport::join`]) tenta reconectar
//!   sozinho a cada [`RECONNECT_INTERVAL`] até conseguir ou até o transporte
//!   ser descartado. O host apenas aceita.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::hash::{BuildHasher, Hasher};
use std::io::{self, BufReader, BufWriter, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use dubsim_domain::ParticipantId;
use dubsim_transport::{FileId, PeerId, Sha256Digest, Transport, TransportError, TransportEvent};

use crate::wire::{
    parse_sha256, read_frame, write_frame, Chunk, Conteudo, Header, APP_TAG, FILE_CHUNK, MAX_DATA,
    PROTOCOL_VERSION,
};

/// Porta TCP padrão do host (configurável nas opções, RNF-LAN-11).
pub const DEFAULT_PORT: u16 = 47_800;

/// Tempo máximo para abrir a conexão TCP com o host.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Tempo máximo do aperto de mão (cada quadro).
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
/// Intervalo do sinal de vida em enlace ocioso.
pub const PING_INTERVAL: Duration = Duration::from_secs(1);
/// Sem receber nada por este tempo, o enlace é considerado caído.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(5);
/// Tempo máximo de uma escrita bloqueada antes de derrubar o enlace.
pub const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// Intervalo entre tentativas de reconexão de quem discou.
pub const RECONNECT_INTERVAL: Duration = Duration::from_millis(250);

/// Quadros enviados de uma vez pela thread escritora antes de reavaliar.
const WRITE_BATCH: usize = 64;

/// Número aleatório (não criptográfico) a partir da semente aleatória da
/// biblioteca padrão, do relógio e de um contador.
pub(crate) fn random_u64() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    if let Ok(d) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        h.write_u128(d.as_nanos());
    }
    h.finish()
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Quadro confiável na fila de saída de um enlace.
#[derive(Clone)]
struct OutFrame {
    seq: u64,
    conteudo: Conteudo,
    data: Chunk,
}

/// Cópia de arquivo em montagem no receptor.
struct Assembly {
    expected: Option<Sha256Digest>,
    size: u64,
    data: Vec<u8>,
    next_index: u32,
    broken: bool,
}

struct Conn {
    id: u64,
    stream: TcpStream,
}

/// Enlace com um par (sobrevive a quedas e reconexões).
#[derive(Default)]
struct Link {
    remote_instance: Option<u64>,
    /// Último número de sequência atribuído na saída.
    next_seq: u64,
    /// Quadros ainda não confirmados pelo par, em ordem.
    outbox: VecDeque<OutFrame>,
    /// Maior `seq` já entregue à conexão atual.
    sent_upto: u64,
    /// Maior `seq` recebido e processado deste par.
    last_in: u64,
    ack_due: bool,
    assembling: BTreeMap<FileId, Assembly>,
    /// Pedaços de uma mensagem grande ainda incompleta.
    partial_message: Vec<u8>,
    conn: Option<Conn>,
    connected: bool,
    dial_addr: Option<SocketAddr>,
    reconnecting: bool,
}

struct PendingFile {
    bytes: Arc<Vec<u8>>,
    sha256: Sha256Digest,
    attempt: u32,
}

#[derive(Default)]
struct State {
    peers: BTreeMap<PeerId, Link>,
    events: VecDeque<TransportEvent>,
    pending: BTreeMap<(PeerId, FileId), PendingFile>,
    received_unacked: BTreeSet<(PeerId, FileId)>,
    next_conn_id: u64,
    /// Contador de quadros processados (ganchos de teste usam para saber se
    /// a rede assentou).
    activity: u64,
    /// Ganchos de teste: pares com enlace bloqueado.
    blocked: BTreeSet<PeerId>,
    /// Ganchos de teste: próximas cópias de arquivo a corromper, por destino.
    corrupt_next: BTreeMap<PeerId, u32>,
}

impl State {
    fn push(&mut self, e: TransportEvent) {
        self.events.push_back(e);
    }

    fn enqueue(&mut self, to: &PeerId, conteudo: Conteudo, data: Chunk) {
        let link = self.peers.entry(to.clone()).or_default();
        link.next_seq += 1;
        let seq = link.next_seq;
        link.outbox.push_back(OutFrame {
            seq,
            conteudo,
            data,
        });
    }

    /// Enfileira uma cópia completa (início, blocos, fim) do arquivo pendente.
    fn enqueue_file_copy(&mut self, to: &PeerId, file_id: &FileId) {
        let key = (to.clone(), file_id.clone());
        let Some(p) = self.pending.get(&key) else {
            return;
        };
        let (original, sha256, attempt) = (Arc::clone(&p.bytes), p.sha256, p.attempt);
        let mut bytes = original;
        if let Some(n) = self.corrupt_next.get_mut(to) {
            if *n > 0 {
                *n -= 1;
                let mut copy = bytes.as_ref().clone();
                if copy.is_empty() {
                    copy.push(0xFF);
                } else {
                    let i = copy.len() / 2;
                    copy[i] ^= 0xFF;
                }
                bytes = Arc::new(copy);
            }
        }
        let arquivo = file_id.as_str().to_string();
        self.enqueue(
            to,
            Conteudo::ArquivoInicio {
                arquivo: arquivo.clone(),
                tamanho: self.pending[&key].bytes.len() as u64,
                sha256: sha256.to_hex(),
                tentativa: attempt,
            },
            Chunk::empty(),
        );
        let mut start = 0;
        let mut indice = 0u32;
        while start < bytes.len() {
            let end = (start + FILE_CHUNK).min(bytes.len());
            self.enqueue(
                to,
                Conteudo::ArquivoBloco {
                    arquivo: arquivo.clone(),
                    indice,
                },
                Chunk::slice(&bytes, start, end),
            );
            start = end;
            indice += 1;
        }
        self.enqueue(to, Conteudo::ArquivoFim { arquivo }, Chunk::empty());
    }

    /// Processa um conteúdo recebido de `from`, já em ordem e sem repetição.
    fn on_data(&mut self, from: &PeerId, conteudo: Conteudo, data: Vec<u8>) {
        match conteudo {
            Conteudo::MensagemParte => {
                if let Some(link) = self.peers.get_mut(from) {
                    link.partial_message.extend_from_slice(&data);
                }
            }
            Conteudo::Mensagem => {
                let bytes = match self.peers.get_mut(from) {
                    Some(link) if !link.partial_message.is_empty() => {
                        let mut all = std::mem::take(&mut link.partial_message);
                        all.extend_from_slice(&data);
                        all
                    }
                    _ => data,
                };
                self.push(TransportEvent::Message {
                    from: from.clone(),
                    bytes,
                });
            }
            Conteudo::ArquivoInicio {
                arquivo,
                tamanho,
                sha256,
                ..
            } => {
                let expected = parse_sha256(&sha256);
                let capacity = usize::try_from(tamanho).unwrap_or(0).min(64 * 1024 * 1024);
                if let Some(link) = self.peers.get_mut(from) {
                    link.assembling.insert(
                        FileId::new(arquivo),
                        Assembly {
                            expected,
                            size: tamanho,
                            data: Vec::with_capacity(capacity),
                            next_index: 0,
                            broken: expected.is_none(),
                        },
                    );
                }
            }
            Conteudo::ArquivoBloco { arquivo, indice } => {
                let Some(link) = self.peers.get_mut(from) else {
                    return;
                };
                let file_id = FileId::new(arquivo);
                let mut progresso = None;
                if let Some(a) = link.assembling.get_mut(&file_id) {
                    if a.broken || indice != a.next_index {
                        a.broken = true;
                    } else {
                        let antes = a.data.len() as u64 * 100 / a.size.max(1);
                        a.data.extend_from_slice(&data);
                        a.next_index += 1;
                        let agora = a.data.len() as u64 * 100 / a.size.max(1);
                        if agora > antes {
                            progresso = Some((a.data.len() as u64, a.size));
                        }
                    }
                }
                if let Some((received, total)) = progresso {
                    self.push(TransportEvent::FileProgress {
                        from: from.clone(),
                        file_id,
                        received,
                        total,
                    });
                }
            }
            Conteudo::ArquivoFim { arquivo } => {
                let file_id = FileId::new(arquivo);
                let Some(a) = self
                    .peers
                    .get_mut(from)
                    .and_then(|l| l.assembling.remove(&file_id))
                else {
                    return;
                };
                let actual = Sha256Digest::of(&a.data);
                let ok = !a.broken && a.data.len() as u64 == a.size && a.expected == Some(actual);
                if ok {
                    self.received_unacked
                        .insert((from.clone(), file_id.clone()));
                    self.push(TransportEvent::FileReceived {
                        from: from.clone(),
                        file_id,
                        bytes: a.data,
                        sha256: actual,
                    });
                } else {
                    self.push(TransportEvent::FileRejected {
                        from: from.clone(),
                        file_id: file_id.clone(),
                        expected: a.expected.unwrap_or(Sha256Digest([0; 32])),
                        actual,
                    });
                    self.enqueue(
                        from,
                        Conteudo::ArquivoRecusado {
                            arquivo: file_id.as_str().to_string(),
                        },
                        Chunk::empty(),
                    );
                }
            }
            Conteudo::ArquivoConfirmado { arquivo } => {
                let file_id = FileId::new(arquivo);
                if self
                    .pending
                    .remove(&(from.clone(), file_id.clone()))
                    .is_some()
                {
                    self.push(TransportEvent::FileAcknowledged {
                        to: from.clone(),
                        file_id,
                    });
                }
            }
            Conteudo::ArquivoRecusado { arquivo } => {
                let file_id = FileId::new(arquivo);
                let Some(p) = self.pending.get_mut(&(from.clone(), file_id.clone())) else {
                    return;
                };
                p.attempt += 1;
                let attempt = p.attempt;
                self.push(TransportEvent::FileResent {
                    to: from.clone(),
                    file_id: file_id.clone(),
                    attempt,
                });
                self.enqueue_file_copy(from, &file_id);
            }
        }
    }

    /// Marca o enlace como caído se `conn_id` ainda for a conexão atual.
    /// Devolve verdadeiro se quem chama deve iniciar a reconexão.
    fn drop_conn(&mut self, peer: &PeerId, conn_id: u64, closed: bool) -> bool {
        let Some(link) = self.peers.get_mut(peer) else {
            return false;
        };
        if link.conn.as_ref().map(|c| c.id) != Some(conn_id) {
            return false;
        }
        if let Some(c) = link.conn.take() {
            let _ = c.stream.shutdown(Shutdown::Both);
        }
        let was_connected = link.connected;
        link.connected = false;
        link.ack_due = false;
        let reconnect = !closed && link.dial_addr.is_some() && !link.reconnecting;
        if reconnect {
            link.reconnecting = true;
        }
        if was_connected {
            self.activity += 1;
            self.push(TransportEvent::PeerDisconnected { peer: peer.clone() });
        }
        reconnect
    }
}

pub(crate) struct Shared {
    me: PeerId,
    instance: u64,
    closed: AtomicBool,
    state: Mutex<State>,
    cv: Condvar,
}

impl Shared {
    fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }
}

fn other(msg: impl Into<String>) -> io::Error {
    io::Error::other(msg.into())
}

/// Aperto de mão e criação das threads da conexão. Devolve o par.
fn establish(
    shared: &Arc<Shared>,
    stream: TcpStream,
    dial_addr: Option<SocketAddr>,
) -> io::Result<PeerId> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = BufWriter::new(stream.try_clone()?);
    let refuse = |writer: &mut BufWriter<TcpStream>, motivo: String| -> io::Error {
        let _ = write_frame(
            writer,
            &Header::Recusa {
                motivo: motivo.clone(),
            },
            &[],
        );
        let _ = writer.flush();
        let _ = stream.shutdown(Shutdown::Both);
        io::Error::new(io::ErrorKind::InvalidData, motivo)
    };

    write_frame(
        &mut writer,
        &Header::Ola {
            app: APP_TAG.into(),
            protocolo: PROTOCOL_VERSION,
            par: shared.me.as_str().into(),
            instancia: shared.instance,
        },
        &[],
    )?;
    writer.flush()?;

    let (peer, instancia) = match read_frame(&mut reader)?.0 {
        Header::Ola {
            app,
            protocolo,
            par,
            instancia,
        } => {
            if app != APP_TAG {
                return Err(refuse(
                    &mut writer,
                    "o outro lado não é o Simulador de Dublagem".into(),
                ));
            }
            if protocolo != PROTOCOL_VERSION {
                return Err(refuse(
                    &mut writer,
                    format!(
                        "versão de protocolo de rede incompatível: o outro computador usa a \
                         versão {protocolo} e este usa a {PROTOCOL_VERSION}; atualize o aplicativo"
                    ),
                ));
            }
            if par == shared.me.as_str() {
                return Err(refuse(
                    &mut writer,
                    format!("os dois lados usam o mesmo identificador ({par})"),
                ));
            }
            (PeerId::new(par), instancia)
        }
        Header::Recusa { motivo } => {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionRefused,
                format!("conexão recusada: {motivo}"),
            ))
        }
        _ => return Err(refuse(&mut writer, "aperto de mão inválido".into())),
    };

    let recebido_ate = {
        let mut st = shared.state();
        if shared.is_closed() {
            return Err(other("transporte encerrado"));
        }
        if st.blocked.contains(&peer) {
            drop(st);
            return Err(refuse(&mut writer, "enlace bloqueado pelo teste".into()));
        }
        let link = st.peers.entry(peer.clone()).or_default();
        if link.remote_instance != Some(instancia) {
            if link.remote_instance.is_some() {
                // O processo do par reiniciou: o que ele numerava antes não vale mais.
                link.last_in = 0;
                link.assembling.clear();
                link.partial_message.clear();
            }
            link.remote_instance = Some(instancia);
        }
        if dial_addr.is_some() {
            link.dial_addr = dial_addr;
        }
        link.last_in
    };

    write_frame(&mut writer, &Header::Retomar { recebido_ate }, &[])?;
    writer.flush()?;
    let theirs = match read_frame(&mut reader)?.0 {
        Header::Retomar { recebido_ate } => recebido_ate,
        Header::Recusa { motivo } => {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionRefused,
                format!("conexão recusada: {motivo}"),
            ))
        }
        _ => return Err(refuse(&mut writer, "aperto de mão inválido".into())),
    };

    let conn_id = {
        let mut st = shared.state();
        if shared.is_closed() {
            return Err(other("transporte encerrado"));
        }
        if st.blocked.contains(&peer) {
            drop(st);
            return Err(refuse(&mut writer, "enlace bloqueado pelo teste".into()));
        }
        st.next_conn_id += 1;
        let conn_id = st.next_conn_id;
        let conn_stream = stream.try_clone()?;
        let link = st.peers.entry(peer.clone()).or_default();
        let replaced = link.conn.take();
        let was_connected = link.connected;
        if let Some(old) = replaced {
            let _ = old.stream.shutdown(Shutdown::Both);
        }
        while link.outbox.front().is_some_and(|f| f.seq <= theirs) {
            link.outbox.pop_front();
        }
        link.sent_upto = theirs;
        link.ack_due = false;
        link.conn = Some(Conn {
            id: conn_id,
            stream: conn_stream,
        });
        link.connected = true;
        if was_connected {
            st.push(TransportEvent::PeerDisconnected { peer: peer.clone() });
        }
        st.push(TransportEvent::PeerConnected { peer: peer.clone() });
        st.activity += 1;
        conn_id
    };
    shared.cv.notify_all();

    stream.set_read_timeout(Some(IDLE_TIMEOUT))?;
    let (s1, p1) = (Arc::clone(shared), peer.clone());
    thread::Builder::new()
        .name(format!("dubsim-net-leitor-{peer}"))
        .spawn(move || reader_loop(s1, p1, conn_id, reader))?;
    let (s2, p2) = (Arc::clone(shared), peer.clone());
    thread::Builder::new()
        .name(format!("dubsim-net-escritor-{peer}"))
        .spawn(move || writer_loop(s2, p2, conn_id, writer))?;
    Ok(peer)
}

fn reader_loop(shared: Arc<Shared>, peer: PeerId, conn_id: u64, mut reader: BufReader<TcpStream>) {
    while let Ok((header, data)) = read_frame(&mut reader) {
        let mut st = shared.state();
        if shared.is_closed() {
            break;
        }
        let Some(link) = st.peers.get_mut(&peer) else {
            break;
        };
        if link.conn.as_ref().map(|c| c.id) != Some(conn_id) {
            return;
        }
        match header {
            Header::Dados { seq, conteudo } => {
                let fresh = seq > link.last_in;
                if fresh {
                    link.last_in = seq;
                    st.on_data(&peer, conteudo, data);
                    st.activity += 1;
                }
                if let Some(link) = st.peers.get_mut(&peer) {
                    link.ack_due = true;
                }
                drop(st);
                shared.cv.notify_all();
            }
            Header::Ack { ate } => {
                let before = link.outbox.len();
                while link.outbox.front().is_some_and(|f| f.seq <= ate) {
                    link.outbox.pop_front();
                }
                if link.outbox.len() != before {
                    st.activity += 1;
                }
            }
            Header::Ping => {}
            _ => break,
        }
    }
    let reconnect = {
        let mut st = shared.state();
        st.drop_conn(&peer, conn_id, shared.is_closed())
    };
    shared.cv.notify_all();
    if reconnect {
        let s = Arc::clone(&shared);
        let p = peer.clone();
        let _ = thread::Builder::new()
            .name(format!("dubsim-net-reconexao-{peer}"))
            .spawn(move || reconnect_loop(s, p));
    }
}

fn writer_loop(shared: Arc<Shared>, peer: PeerId, conn_id: u64, mut writer: BufWriter<TcpStream>) {
    let mut last_write = Instant::now();
    loop {
        let (ack, frames) = {
            let mut st = shared.state();
            loop {
                if shared.is_closed() {
                    return;
                }
                let Some(link) = st.peers.get(&peer) else {
                    return;
                };
                if link.conn.as_ref().map(|c| c.id) != Some(conn_id) {
                    return;
                }
                let has_data = link.outbox.back().is_some_and(|f| f.seq > link.sent_upto);
                if has_data || link.ack_due {
                    break;
                }
                let elapsed = last_write.elapsed();
                if elapsed >= PING_INTERVAL {
                    break;
                }
                st = shared
                    .cv
                    .wait_timeout(st, PING_INTERVAL - elapsed)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
            let link = st.peers.get_mut(&peer).expect("enlace existe");
            let ack = if link.ack_due {
                link.ack_due = false;
                Some(link.last_in)
            } else {
                None
            };
            let first = link.outbox.front().map(|f| f.seq).unwrap_or(0);
            let skip = (link.sent_upto + 1).saturating_sub(first) as usize;
            let frames: Vec<OutFrame> = link
                .outbox
                .iter()
                .skip(skip)
                .take(WRITE_BATCH)
                .cloned()
                .collect();
            if let Some(last) = frames.last() {
                link.sent_upto = last.seq;
            }
            (ack, frames)
        };

        let result = (|| -> io::Result<()> {
            if let Some(ate) = ack {
                write_frame(&mut writer, &Header::Ack { ate }, &[])?;
            }
            for f in &frames {
                write_frame(
                    &mut writer,
                    &Header::Dados {
                        seq: f.seq,
                        conteudo: f.conteudo.clone(),
                    },
                    f.data.as_slice(),
                )?;
            }
            if ack.is_none() && frames.is_empty() {
                write_frame(&mut writer, &Header::Ping, &[])?;
            }
            writer.flush()
        })();
        last_write = Instant::now();
        if result.is_err() {
            // A leitora percebe o fechamento e marca a queda.
            let _ = writer.get_ref().shutdown(Shutdown::Both);
            return;
        }
    }
}

fn reconnect_loop(shared: Arc<Shared>, peer: PeerId) {
    loop {
        thread::sleep(RECONNECT_INTERVAL);
        let addr = {
            let mut st = shared.state();
            let blocked = st.blocked.contains(&peer);
            let Some(link) = st.peers.get_mut(&peer) else {
                return;
            };
            if shared.is_closed() || link.connected || link.dial_addr.is_none() {
                link.reconnecting = false;
                return;
            }
            if blocked {
                continue;
            }
            link.dial_addr.expect("conferido acima")
        };
        if let Ok(stream) = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            // Sucesso ou falha, a próxima volta confere o estado do enlace.
            let _ = establish(&shared, stream, Some(addr));
        }
    }
}

fn accept_loop(shared: Arc<Shared>, listener: TcpListener) {
    while !shared.is_closed() {
        match listener.accept() {
            Ok((stream, _)) => {
                if stream.set_nonblocking(false).is_err() {
                    continue;
                }
                let s = Arc::clone(&shared);
                let _ = thread::Builder::new()
                    .name("dubsim-net-aperto".into())
                    .spawn(move || {
                        let _ = establish(&s, stream, None);
                    });
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// Transporte LAN: implementa [`Transport`] sobre TCP (CONTRATO §3.6).
///
/// Orientado a `poll`, como os transportes local e de teste: as operações só
/// enfileiram; threads internas de rede fazem o envio e a recepção.
pub struct LanTransport {
    me: PeerId,
    shared: Arc<Shared>,
    local_addr: SocketAddr,
}

impl LanTransport {
    fn new_shared(local: &ParticipantId) -> Arc<Shared> {
        Arc::new(Shared {
            me: PeerId::new(local.as_str()),
            instance: random_u64() | 1,
            closed: AtomicBool::new(false),
            state: Mutex::new(State::default()),
            cv: Condvar::new(),
        })
    }

    /// Host: escuta em todas as interfaces na porta `port` (0 = porta livre
    /// qualquer; padrão do produto: [`DEFAULT_PORT`]).
    ///
    /// # Erros
    /// Falha ao abrir a porta (por exemplo, já em uso).
    pub fn host(local: ParticipantId, port: u16) -> io::Result<Self> {
        Self::bind(local, SocketAddr::from(([0, 0, 0, 0], port)))
    }

    /// Como [`LanTransport::host`], escutando no endereço dado (por exemplo,
    /// `127.0.0.1:0` em testes, para não expor a porta na rede).
    ///
    /// # Erros
    /// Falha ao abrir a porta.
    pub fn bind(local: ParticipantId, addr: SocketAddr) -> io::Result<Self> {
        let shared = Self::new_shared(&local);
        let listener = TcpListener::bind(addr)?;
        listener.set_nonblocking(true)?;
        let local_addr = listener.local_addr()?;
        let s = Arc::clone(&shared);
        thread::Builder::new()
            .name("dubsim-net-escuta".into())
            .spawn(move || accept_loop(s, listener))?;
        Ok(Self {
            me: shared.me.clone(),
            shared,
            local_addr,
        })
    }

    /// Participante: conecta ao host em `host_addr` e faz o aperto de mão.
    /// Se a conexão cair depois, reconecta sozinho.
    ///
    /// # Erros
    /// Host inalcançável, recusa (por exemplo, versão de protocolo diferente,
    /// com mensagem em português) ou tempo esgotado.
    pub fn join(local: ParticipantId, host_addr: SocketAddr) -> io::Result<Self> {
        let shared = Self::new_shared(&local);
        let stream = TcpStream::connect_timeout(&host_addr, CONNECT_TIMEOUT)?;
        let local_addr = stream.local_addr()?;
        let t = Self {
            me: shared.me.clone(),
            shared,
            local_addr,
        };
        establish(&t.shared, stream, Some(host_addr))?;
        Ok(t)
    }

    /// Conecta a mais um ponto (além dos que já conhece), com reconexão
    /// automática. Devolve o identificador do par.
    ///
    /// # Erros
    /// Os de [`LanTransport::join`].
    pub fn connect(&self, addr: SocketAddr) -> io::Result<PeerId> {
        let stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT)?;
        establish(&self.shared, stream, Some(addr))
    }

    /// Endereço local: o de escuta no host (`0.0.0.0:porta` quando escuta em
    /// todas as interfaces) ou o da conexão com o host no participante.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    #[cfg(feature = "ganchos-teste")]
    pub(crate) fn shared(&self) -> Arc<Shared> {
        Arc::clone(&self.shared)
    }
}

impl Drop for LanTransport {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::SeqCst);
        {
            let st = self.shared.state();
            for link in st.peers.values() {
                if let Some(c) = &link.conn {
                    let _ = c.stream.shutdown(Shutdown::Both);
                }
            }
        }
        self.shared.cv.notify_all();
    }
}

impl LanTransport {
    fn check_target(&self, st: &State, to: &PeerId) -> Result<(), TransportError> {
        if *to == self.me {
            return Err(TransportError::SendToSelf(to.clone()));
        }
        if !st.peers.contains_key(to) {
            return Err(TransportError::UnknownPeer(to.clone()));
        }
        Ok(())
    }
}

impl Transport for LanTransport {
    fn local_peer(&self) -> &PeerId {
        &self.me
    }

    fn connected_peers(&self) -> Vec<PeerId> {
        let st = self.shared.state();
        st.peers
            .iter()
            .filter(|(_, l)| l.connected)
            .map(|(p, _)| p.clone())
            .collect()
    }

    fn send(&mut self, to: &PeerId, bytes: Vec<u8>) -> Result<(), TransportError> {
        let mut st = self.shared.state();
        self.check_target(&st, to)?;
        let buf = Arc::new(bytes);
        let mut start = 0;
        while buf.len() - start > MAX_DATA {
            st.enqueue(
                to,
                Conteudo::MensagemParte,
                Chunk::slice(&buf, start, start + MAX_DATA),
            );
            start += MAX_DATA;
        }
        let end = buf.len();
        st.enqueue(to, Conteudo::Mensagem, Chunk::slice(&buf, start, end));
        drop(st);
        self.shared.cv.notify_all();
        Ok(())
    }

    fn send_file(
        &mut self,
        to: &PeerId,
        file_id: FileId,
        bytes: Vec<u8>,
    ) -> Result<(), TransportError> {
        let mut st = self.shared.state();
        self.check_target(&st, to)?;
        let key = (to.clone(), file_id.clone());
        if st.pending.contains_key(&key) {
            return Err(TransportError::FileAlreadyPending {
                to: to.clone(),
                file_id,
            });
        }
        let sha256 = Sha256Digest::of(&bytes);
        st.pending.insert(
            key,
            PendingFile {
                bytes: Arc::new(bytes),
                sha256,
                attempt: 1,
            },
        );
        st.enqueue_file_copy(to, &file_id);
        drop(st);
        self.shared.cv.notify_all();
        Ok(())
    }

    fn acknowledge_file(&mut self, from: &PeerId, file_id: &FileId) -> Result<(), TransportError> {
        let mut st = self.shared.state();
        if !st.received_unacked.remove(&(from.clone(), file_id.clone())) {
            return Err(TransportError::UnknownFile {
                from: from.clone(),
                file_id: file_id.clone(),
            });
        }
        st.enqueue(
            from,
            Conteudo::ArquivoConfirmado {
                arquivo: file_id.as_str().to_string(),
            },
            Chunk::empty(),
        );
        drop(st);
        self.shared.cv.notify_all();
        Ok(())
    }

    fn pending_files(&self) -> Vec<(PeerId, FileId)> {
        self.shared.state().pending.keys().cloned().collect()
    }

    fn poll(&mut self) -> Vec<TransportEvent> {
        self.shared.state().events.drain(..).collect()
    }
}

// ------------------------------------------------------------ ganchos de teste

/// Estado de um enlace visto pelos ganchos de teste.
#[cfg(feature = "ganchos-teste")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkStatus {
    /// Enlace ativo (aperto de mão concluído).
    pub connected: bool,
    /// Quadros na fila de saída ainda sem confirmação do par.
    pub unacked: usize,
}

/// Ganchos de teste de um [`LanTransport`] (só com a feature
/// `ganchos-teste`). Não existem no aplicativo.
#[cfg(feature = "ganchos-teste")]
#[derive(Clone)]
pub struct LanProbe {
    shared: Arc<Shared>,
}

#[cfg(feature = "ganchos-teste")]
impl LanTransport {
    /// Ganchos de teste deste ponto.
    pub fn probe(&self) -> LanProbe {
        LanProbe {
            shared: self.shared(),
        }
    }
}

#[cfg(feature = "ganchos-teste")]
impl LanProbe {
    /// Derruba o enlace com `peer` e impede novas conexões com ele até
    /// [`LanProbe::unblock`].
    pub fn block(&self, peer: &PeerId) {
        let mut st = self.shared.state();
        st.blocked.insert(peer.clone());
        if let Some(c) = st.peers.get(peer).and_then(|l| l.conn.as_ref()) {
            let _ = c.stream.shutdown(Shutdown::Both);
        }
        drop(st);
        self.shared.cv.notify_all();
    }

    /// Volta a permitir conexões com `peer` (quem discou reconecta sozinho).
    pub fn unblock(&self, peer: &PeerId) {
        self.shared.state().blocked.remove(peer);
    }

    /// Faz a próxima cópia de arquivo para `to` sair com um byte alterado.
    pub fn corrupt_next_file(&self, to: &PeerId) {
        *self
            .shared
            .state()
            .corrupt_next
            .entry(to.clone())
            .or_default() += 1;
    }

    /// Estado do enlace com `peer`, se já houve contato.
    pub fn link_status(&self, peer: &PeerId) -> Option<LinkStatus> {
        let st = self.shared.state();
        st.peers.get(peer).map(|l| LinkStatus {
            connected: l.connected,
            unacked: l.outbox.len(),
        })
    }

    /// Contador de quadros processados por este ponto (muda sempre que algo
    /// chega, é confirmado ou o enlace muda de estado).
    pub fn activity(&self) -> u64 {
        self.shared.state().activity
    }
}
