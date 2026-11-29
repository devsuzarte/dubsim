//! Transporte de teste: rede simulada com relógio lógico, semente e falhas
//! programáveis (atraso, perda com retransmissão, duplicação, queda e
//! reconexão, corrupção de arquivo).
//!
//! Por baixo do contrato, cada sentido de cada enlace é um fluxo com número de
//! sequência: o receptor reordena e descarta duplicatas, e confirma de forma
//! cumulativa; o remetente retransmite o que não foi confirmado depois de
//! [`Faults::retransmit_after_ms`] e, na reconexão, reenvia tudo o que estava
//! pendente. Assim quem usa o [`Transport`] continua vendo entrega confiável,
//! ordenada e sem repetição.
//!
//! O tempo só anda com [`TestNetwork::advance`], [`TestNetwork::tick`] ou
//! [`TestNetwork::run_until_idle`]; [`Transport::poll`] apenas lê a fila de
//! eventos já produzidos. A mesma semente com as mesmas chamadas produz o
//! mesmo roteiro ([`TestNetwork::trace`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::endpoint::{link_key, lock, EndpointState, Payload};
use crate::error::TransportError;
use crate::event::TransportEvent;
use crate::rng::SplitMix64;
use crate::types::{FileId, PeerId};
use crate::Transport;

/// Falhas e tempos da rede simulada.
///
/// Probabilidades vão de `0.0` a `1.0` e são sorteadas por quadro enviado.
/// Para que o tráfego termine, `loss` e `file_corruption` precisam ser menores
/// que `1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Faults {
    /// Atraso mínimo de cada quadro, em ms (o efetivo é no mínimo 1 ms).
    pub min_delay_ms: u64,
    /// Atraso máximo de cada quadro, em ms. Igual a `min_delay_ms` dá atraso
    /// fixo; maior sorteia um atraso uniforme no intervalo (o que pode
    /// reordenar quadros em trânsito).
    pub max_delay_ms: u64,
    /// Probabilidade de um quadro se perder.
    pub loss: f64,
    /// Probabilidade de um quadro chegar duas vezes.
    pub duplication: f64,
    /// Probabilidade de uma cópia de arquivo chegar com um byte alterado.
    pub file_corruption: f64,
    /// Tempo sem confirmação após o qual o remetente retransmite, em ms.
    pub retransmit_after_ms: u64,
}

impl Faults {
    /// Sem falhas, atraso fixo de 1 ms.
    pub fn none() -> Self {
        Self {
            min_delay_ms: 1,
            max_delay_ms: 1,
            loss: 0.0,
            duplication: 0.0,
            file_corruption: 0.0,
            retransmit_after_ms: 10,
        }
    }

    /// Só atraso fixo de `ms` milissegundos, sem perda.
    pub fn fixed_delay(ms: u64) -> Self {
        Self {
            min_delay_ms: ms,
            max_delay_ms: ms,
            retransmit_after_ms: 2 * ms.max(1) + 5,
            ..Self::none()
        }
    }

    /// Rede ruim: atraso de 1 a 40 ms, 20% de perda, 10% de duplicação e 25% de
    /// corrupção de arquivos.
    pub fn hostile() -> Self {
        Self {
            min_delay_ms: 1,
            max_delay_ms: 40,
            loss: 0.2,
            duplication: 0.1,
            file_corruption: 0.25,
            retransmit_after_ms: 100,
        }
    }
}

impl Default for Faults {
    fn default() -> Self {
        Self::none()
    }
}

/// Tipo de quadro registrado no roteiro.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameKind {
    /// Quadro de dados com o número de sequência no fluxo `from → to`.
    Data {
        /// Número de sequência.
        seq: u64,
    },
    /// Confirmação cumulativa: tudo antes de `next_expected` foi recebido.
    Ack {
        /// Próximo número de sequência esperado pelo receptor.
        next_expected: u64,
    },
}

/// O que aconteceu, numa entrada do roteiro.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TraceKind {
    /// Quadro posto em trânsito (primeira vez).
    Sent,
    /// Quadro retransmitido (tempo esgotado ou reconexão).
    Retransmitted,
    /// Quadro perdido.
    Lost,
    /// Quadro duplicado em trânsito.
    Duplicated,
    /// Arquivo corrompido em trânsito.
    Corrupted,
    /// Quadro descartado porque o enlace estava caído.
    DroppedLinkDown,
    /// Quadro chegou ao destino.
    Delivered,
    /// Enlace caiu.
    LinkDown,
    /// Enlace voltou.
    LinkUp,
}

/// Entrada do roteiro da rede simulada.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceEntry {
    /// Instante lógico, em ms.
    pub at_ms: u64,
    /// Origem do quadro (ou primeiro ponto do enlace).
    pub from: PeerId,
    /// Destino do quadro (ou segundo ponto do enlace).
    pub to: PeerId,
    /// O que aconteceu.
    pub kind: TraceKind,
    /// Quadro envolvido (`None` para eventos de enlace).
    pub frame: Option<FrameKind>,
}

/// Contagens derivadas do roteiro.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetworkStats {
    /// Quadros postos em trânsito pela primeira vez.
    pub sent: usize,
    /// Retransmissões.
    pub retransmitted: usize,
    /// Quadros perdidos.
    pub lost: usize,
    /// Quadros duplicados.
    pub duplicated: usize,
    /// Arquivos corrompidos em trânsito.
    pub corrupted: usize,
    /// Quadros descartados por enlace caído.
    pub dropped_link_down: usize,
    /// Quadros entregues (inclui duplicatas, descartadas depois pelo receptor).
    pub delivered: usize,
}

#[derive(Clone)]
enum Frame {
    Data { seq: u64, payload: Payload },
    Ack { next_expected: u64 },
}

impl Frame {
    fn kind(&self) -> FrameKind {
        match self {
            Frame::Data { seq, .. } => FrameKind::Data { seq: *seq },
            Frame::Ack { next_expected } => FrameKind::Ack {
                next_expected: *next_expected,
            },
        }
    }
}

struct InFlight {
    from: PeerId,
    to: PeerId,
    frame: Frame,
}

struct Unacked {
    payload: Payload,
    last_sent: u64,
}

/// Um sentido de um enlace: estado do remetente e do receptor.
#[derive(Default)]
struct Stream {
    next_seq: u64,
    unacked: BTreeMap<u64, Unacked>,
    next_expected: u64,
    reorder: BTreeMap<u64, Payload>,
}

struct SimState {
    now: u64,
    rng: SplitMix64,
    faults: Faults,
    peers: BTreeMap<PeerId, EndpointState>,
    down: BTreeSet<(PeerId, PeerId)>,
    streams: BTreeMap<(PeerId, PeerId), Stream>,
    in_flight: BTreeMap<(u64, u64), InFlight>,
    counter: u64,
    corrupt_next: BTreeMap<(PeerId, PeerId), u32>,
    trace: Vec<TraceEntry>,
}

impl SimState {
    fn link_up(&self, a: &PeerId, b: &PeerId) -> bool {
        !self.down.contains(&link_key(a, b))
    }

    fn check_peers(&self, a: &PeerId, b: &PeerId) -> Result<(), TransportError> {
        for p in [a, b] {
            if !self.peers.contains_key(p) {
                return Err(TransportError::UnknownPeer(p.clone()));
            }
        }
        Ok(())
    }

    fn record(&mut self, from: &PeerId, to: &PeerId, kind: TraceKind, frame: Option<FrameKind>) {
        self.trace.push(TraceEntry {
            at_ms: self.now,
            from: from.clone(),
            to: to.clone(),
            kind,
            frame,
        });
    }

    fn push(&mut self, peer: &PeerId, event: TransportEvent) {
        if let Some(state) = self.peers.get_mut(peer) {
            state.push(event);
        }
    }

    fn delay(&mut self) -> u64 {
        let lo = self.faults.min_delay_ms;
        let hi = self.faults.max_delay_ms.max(lo);
        self.rng.range(lo, hi).max(1)
    }

    fn schedule(&mut self, at: u64, from: &PeerId, to: &PeerId, frame: Frame) {
        self.in_flight.insert(
            (at, self.counter),
            InFlight {
                from: from.clone(),
                to: to.clone(),
                frame,
            },
        );
        self.counter += 1;
    }

    /// Põe um conteúdo no fluxo confiável `from → to`.
    fn enqueue_reliable(&mut self, from: &PeerId, to: &PeerId, payload: Payload) {
        let now = self.now;
        let stream = self.streams.entry((from.clone(), to.clone())).or_default();
        let seq = stream.next_seq;
        stream.next_seq += 1;
        stream.unacked.insert(
            seq,
            Unacked {
                payload: payload.clone(),
                last_sent: now,
            },
        );
        self.transmit(from, to, Frame::Data { seq, payload }, TraceKind::Sent);
    }

    /// Põe um quadro em trânsito, sorteando as falhas.
    fn transmit(&mut self, from: &PeerId, to: &PeerId, frame: Frame, kind: TraceKind) {
        let info = Some(frame.kind());
        if !self.link_up(from, to) {
            self.record(from, to, TraceKind::DroppedLinkDown, info);
            return;
        }
        self.record(from, to, kind, info);
        if self.rng.chance(self.faults.loss) {
            self.record(from, to, TraceKind::Lost, info);
            return;
        }
        let mut frame = frame;
        if let Frame::Data { payload, .. } = &mut frame {
            if payload.is_file() && self.rng.chance(self.faults.file_corruption) {
                *payload = payload.corrupted();
                self.record(from, to, TraceKind::Corrupted, info);
            }
        }
        let at = self.now + self.delay();
        self.schedule(at, from, to, frame.clone());
        if self.rng.chance(self.faults.duplication) {
            let at = self.now + self.delay();
            self.schedule(at, from, to, frame);
            self.record(from, to, TraceKind::Duplicated, info);
        }
    }

    fn deliver(&mut self, f: InFlight) {
        let InFlight { from, to, frame } = f;
        let info = Some(frame.kind());
        if !self.link_up(&from, &to) {
            self.record(&from, &to, TraceKind::DroppedLinkDown, info);
            return;
        }
        self.record(&from, &to, TraceKind::Delivered, info);
        match frame {
            Frame::Data { seq, payload } => {
                let stream = self.streams.entry((from.clone(), to.clone())).or_default();
                if seq >= stream.next_expected && !stream.reorder.contains_key(&seq) {
                    // Corrupção forçada vale para a próxima cópia de arquivo que o
                    // receptor aceita (não para uma duplicata descartada).
                    let mut payload = payload;
                    if payload.is_file() {
                        if let Some(n) = self.corrupt_next.get_mut(&(from.clone(), to.clone())) {
                            if *n > 0 {
                                *n -= 1;
                                payload = payload.corrupted();
                                self.trace.push(TraceEntry {
                                    at_ms: self.now,
                                    from: from.clone(),
                                    to: to.clone(),
                                    kind: TraceKind::Corrupted,
                                    frame: info,
                                });
                            }
                        }
                    }
                    stream.reorder.insert(seq, payload);
                }
                let mut ready = Vec::new();
                while let Some(p) = stream.reorder.remove(&stream.next_expected) {
                    ready.push(p);
                    stream.next_expected += 1;
                }
                let next_expected = stream.next_expected;
                for p in ready {
                    let reply = self
                        .peers
                        .get_mut(&to)
                        .and_then(|state| state.receive(&from, p));
                    if let Some(reply) = reply {
                        self.enqueue_reliable(&to, &from, reply);
                    }
                }
                self.transmit(&to, &from, Frame::Ack { next_expected }, TraceKind::Sent);
            }
            Frame::Ack { next_expected } => {
                // A confirmação vem do receptor (`from`) para o remetente (`to`).
                if let Some(stream) = self.streams.get_mut(&(to.clone(), from.clone())) {
                    stream.unacked.retain(|seq, _| *seq >= next_expected);
                }
            }
        }
    }

    /// Retransmite o que estiver pendente no fluxo `from → to`; com
    /// `only_due`, só o que passou do tempo de retransmissão.
    fn retransmit(&mut self, from: &PeerId, to: &PeerId, only_due: bool) {
        let now = self.now;
        let rto = self.faults.retransmit_after_ms.max(1);
        let Some(stream) = self.streams.get_mut(&(from.clone(), to.clone())) else {
            return;
        };
        let mut due = Vec::new();
        for (seq, u) in stream.unacked.iter_mut() {
            if !only_due || now.saturating_sub(u.last_sent) >= rto {
                u.last_sent = now;
                due.push((*seq, u.payload.clone()));
            }
        }
        for (seq, payload) in due {
            self.transmit(
                from,
                to,
                Frame::Data { seq, payload },
                TraceKind::Retransmitted,
            );
        }
    }

    fn tick(&mut self) {
        self.now += 1;
        while let Some((&key, _)) = self.in_flight.first_key_value() {
            if key.0 > self.now {
                break;
            }
            if let Some(f) = self.in_flight.remove(&key) {
                self.deliver(f);
            }
        }
        let keys: Vec<(PeerId, PeerId)> = self
            .streams
            .iter()
            .filter(|(_, s)| !s.unacked.is_empty())
            .map(|(k, _)| k.clone())
            .collect();
        for (from, to) in keys {
            if self.link_up(&from, &to) {
                self.retransmit(&from, &to, true);
            }
        }
    }

    fn is_idle(&self) -> bool {
        self.in_flight.is_empty()
            && self
                .streams
                .iter()
                .all(|((from, to), s)| s.unacked.is_empty() || !self.link_up(from, to))
    }
}

/// Rede simulada determinística (relógio lógico + semente).
///
/// Os clones compartilham o mesmo estado. Não há threads nem relógio real.
///
/// ```
/// use dubsim_transport::{Faults, TestNetwork, Transport, TransportEvent};
///
/// let rede = TestNetwork::with_faults(42, Faults::hostile());
/// let mut host = rede.endpoint("host").unwrap();
/// let mut jogador = rede.endpoint("jogador").unwrap();
/// for i in 0..20u8 {
///     jogador.send(&"host".into(), vec![i]).unwrap();
/// }
/// assert!(rede.run_until_idle(60_000));
/// let recebidas: Vec<Vec<u8>> = host
///     .poll()
///     .into_iter()
///     .filter_map(|e| match e {
///         TransportEvent::Message { bytes, .. } => Some(bytes),
///         _ => None,
///     })
///     .collect();
/// assert_eq!(recebidas, (0..20u8).map(|i| vec![i]).collect::<Vec<_>>());
/// ```
#[derive(Clone)]
pub struct TestNetwork {
    state: Arc<Mutex<SimState>>,
}

impl TestNetwork {
    /// Rede sem falhas (atraso fixo de 1 ms) com a semente dada.
    pub fn new(seed: u64) -> Self {
        Self::with_faults(seed, Faults::none())
    }

    /// Rede com a semente e as falhas dadas.
    pub fn with_faults(seed: u64, faults: Faults) -> Self {
        Self {
            state: Arc::new(Mutex::new(SimState {
                now: 0,
                rng: SplitMix64::new(seed),
                faults,
                peers: BTreeMap::new(),
                down: BTreeSet::new(),
                streams: BTreeMap::new(),
                in_flight: BTreeMap::new(),
                counter: 0,
                corrupt_next: BTreeMap::new(),
                trace: Vec::new(),
            })),
        }
    }

    /// Troca as falhas a partir do instante atual.
    pub fn set_faults(&self, faults: Faults) {
        lock(&self.state).faults = faults;
    }

    /// Falhas em vigor.
    pub fn faults(&self) -> Faults {
        lock(&self.state).faults
    }

    /// Cria um ponto ligado a todos os já existentes; cada lado recebe
    /// [`TransportEvent::PeerConnected`] do outro imediatamente.
    pub fn endpoint(&self, peer: impl Into<PeerId>) -> Result<TestTransport, TransportError> {
        let peer = peer.into();
        let mut st = lock(&self.state);
        if st.peers.contains_key(&peer) {
            return Err(TransportError::PeerAlreadyExists(peer));
        }
        let others: Vec<PeerId> = st.peers.keys().cloned().collect();
        let mut state = EndpointState::default();
        for other in &others {
            state.push(TransportEvent::PeerConnected {
                peer: other.clone(),
            });
        }
        st.peers.insert(peer.clone(), state);
        for other in &others {
            st.push(other, TransportEvent::PeerConnected { peer: peer.clone() });
        }
        Ok(TestTransport {
            peer,
            state: Arc::clone(&self.state),
        })
    }

    /// Instante lógico atual, em ms.
    pub fn now_ms(&self) -> u64 {
        lock(&self.state).now
    }

    /// Avança o relógio em 1 ms: entrega os quadros vencidos e retransmite o
    /// que passou do tempo sem confirmação.
    pub fn tick(&self) {
        lock(&self.state).tick();
    }

    /// Avança o relógio em `ms` milissegundos (equivale a `ms` chamadas de
    /// [`TestNetwork::tick`]).
    pub fn advance(&self, ms: u64) {
        let mut st = lock(&self.state);
        for _ in 0..ms {
            st.tick();
        }
    }

    /// Verdadeiro se não há quadros em trânsito nem dados sem confirmação em
    /// enlaces ativos.
    pub fn is_idle(&self) -> bool {
        lock(&self.state).is_idle()
    }

    /// Avança o relógio até a rede ficar ociosa ([`TestNetwork::is_idle`]) ou
    /// até passar `max_ms`. Devolve se ficou ociosa.
    pub fn run_until_idle(&self, max_ms: u64) -> bool {
        let mut st = lock(&self.state);
        let limit = st.now + max_ms;
        loop {
            if st.is_idle() {
                return true;
            }
            if st.now >= limit {
                return false;
            }
            st.tick();
        }
    }

    /// Derruba o enlace entre `a` e `b`: quadros em trânsito nesse enlace se
    /// perdem e os dois lados recebem [`TransportEvent::PeerDisconnected`].
    /// O que não foi confirmado fica guardado para a reconexão.
    pub fn disconnect(&self, a: &PeerId, b: &PeerId) -> Result<(), TransportError> {
        let mut st = lock(&self.state);
        st.check_peers(a, b)?;
        if !st.down.insert(link_key(a, b)) {
            return Ok(());
        }
        st.in_flight
            .retain(|_, f| !((f.from == *a && f.to == *b) || (f.from == *b && f.to == *a)));
        st.record(a, b, TraceKind::LinkDown, None);
        st.push(a, TransportEvent::PeerDisconnected { peer: b.clone() });
        st.push(b, TransportEvent::PeerDisconnected { peer: a.clone() });
        Ok(())
    }

    /// Restabelece o enlace entre `a` e `b`: os dois recebem
    /// [`TransportEvent::PeerConnected`] e tudo o que estava sem confirmação é
    /// retransmitido (o receptor descarta o que já tinha recebido).
    pub fn reconnect(&self, a: &PeerId, b: &PeerId) -> Result<(), TransportError> {
        let mut st = lock(&self.state);
        st.check_peers(a, b)?;
        if !st.down.remove(&link_key(a, b)) {
            return Ok(());
        }
        st.record(a, b, TraceKind::LinkUp, None);
        st.push(a, TransportEvent::PeerConnected { peer: b.clone() });
        st.push(b, TransportEvent::PeerConnected { peer: a.clone() });
        st.retransmit(a, b, false);
        st.retransmit(b, a, false);
        Ok(())
    }

    /// Derruba todos os enlaces de `peer` (queda do par).
    pub fn disconnect_peer(&self, peer: &PeerId) -> Result<(), TransportError> {
        for other in self.others(peer)? {
            self.disconnect(peer, &other)?;
        }
        Ok(())
    }

    /// Restabelece todos os enlaces de `peer`.
    pub fn reconnect_peer(&self, peer: &PeerId) -> Result<(), TransportError> {
        for other in self.others(peer)? {
            self.reconnect(peer, &other)?;
        }
        Ok(())
    }

    fn others(&self, peer: &PeerId) -> Result<Vec<PeerId>, TransportError> {
        let st = lock(&self.state);
        if !st.peers.contains_key(peer) {
            return Err(TransportError::UnknownPeer(peer.clone()));
        }
        Ok(st.peers.keys().filter(|p| *p != peer).cloned().collect())
    }

    /// Faz as próximas `count` cópias de arquivo de `from` para `to` aceitas
    /// pelo receptor chegarem corrompidas (duplicatas descartadas não contam),
    /// além da corrupção aleatória de [`Faults::file_corruption`].
    pub fn corrupt_next_files(
        &self,
        from: &PeerId,
        to: &PeerId,
        count: u32,
    ) -> Result<(), TransportError> {
        let mut st = lock(&self.state);
        st.check_peers(from, to)?;
        *st.corrupt_next
            .entry((from.clone(), to.clone()))
            .or_default() += count;
        Ok(())
    }

    /// Roteiro completo do que aconteceu na rede até agora.
    pub fn trace(&self) -> Vec<TraceEntry> {
        lock(&self.state).trace.clone()
    }

    /// Contagens do roteiro.
    pub fn stats(&self) -> NetworkStats {
        let st = lock(&self.state);
        let mut s = NetworkStats::default();
        for e in &st.trace {
            match e.kind {
                TraceKind::Sent => s.sent += 1,
                TraceKind::Retransmitted => s.retransmitted += 1,
                TraceKind::Lost => s.lost += 1,
                TraceKind::Duplicated => s.duplicated += 1,
                TraceKind::Corrupted => s.corrupted += 1,
                TraceKind::DroppedLinkDown => s.dropped_link_down += 1,
                TraceKind::Delivered => s.delivered += 1,
                TraceKind::LinkDown | TraceKind::LinkUp => {}
            }
        }
        s
    }
}

/// Ponto de uma [`TestNetwork`]. Implementa [`Transport`].
pub struct TestTransport {
    peer: PeerId,
    state: Arc<Mutex<SimState>>,
}

impl TestTransport {
    fn check_target(st: &SimState, me: &PeerId, to: &PeerId) -> Result<(), TransportError> {
        if to == me {
            return Err(TransportError::SendToSelf(to.clone()));
        }
        if !st.peers.contains_key(to) {
            return Err(TransportError::UnknownPeer(to.clone()));
        }
        Ok(())
    }

    fn me<'a>(st: &'a mut SimState, peer: &PeerId) -> &'a mut EndpointState {
        st.peers
            .get_mut(peer)
            .expect("o ponto simulado existe enquanto o TestTransport existir")
    }
}

impl Transport for TestTransport {
    fn local_peer(&self) -> &PeerId {
        &self.peer
    }

    fn connected_peers(&self) -> Vec<PeerId> {
        let st = lock(&self.state);
        st.peers
            .keys()
            .filter(|p| **p != self.peer && st.link_up(&self.peer, p))
            .cloned()
            .collect()
    }

    fn send(&mut self, to: &PeerId, bytes: Vec<u8>) -> Result<(), TransportError> {
        let mut st = lock(&self.state);
        Self::check_target(&st, &self.peer, to)?;
        st.enqueue_reliable(&self.peer, to, Payload::Message(bytes));
        Ok(())
    }

    fn send_file(
        &mut self,
        to: &PeerId,
        file_id: FileId,
        bytes: Vec<u8>,
    ) -> Result<(), TransportError> {
        let mut st = lock(&self.state);
        Self::check_target(&st, &self.peer, to)?;
        let payload = Self::me(&mut st, &self.peer).start_file(to, file_id, bytes)?;
        st.enqueue_reliable(&self.peer, to, payload);
        Ok(())
    }

    fn acknowledge_file(&mut self, from: &PeerId, file_id: &FileId) -> Result<(), TransportError> {
        let mut st = lock(&self.state);
        let payload = Self::me(&mut st, &self.peer).acknowledge(from, file_id)?;
        st.enqueue_reliable(&self.peer, from, payload);
        Ok(())
    }

    fn pending_files(&self) -> Vec<(PeerId, FileId)> {
        let mut st = lock(&self.state);
        Self::me(&mut st, &self.peer).pending_files()
    }

    fn poll(&mut self) -> Vec<TransportEvent> {
        let mut st = lock(&self.state);
        Self::me(&mut st, &self.peer).drain()
    }
}
