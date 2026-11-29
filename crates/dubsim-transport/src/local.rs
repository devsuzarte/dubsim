//! Transporte local: rede em memória no mesmo processo, com entrega imediata
//! e ordenada (single player e multiplayer local).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};

use crate::endpoint::{link_key, lock, EndpointState, Payload};
use crate::error::TransportError;
use crate::event::TransportEvent;
use crate::types::{FileId, PeerId};
use crate::Transport;

#[derive(Default)]
struct LocalState {
    peers: BTreeMap<PeerId, EndpointState>,
    down: BTreeSet<(PeerId, PeerId)>,
    queued: BTreeMap<(PeerId, PeerId), VecDeque<Payload>>,
    corrupt_next: BTreeMap<(PeerId, PeerId), u32>,
}

impl LocalState {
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

    /// Entrega imediata se o enlace estiver ativo; senão guarda em fila.
    fn transmit(&mut self, from: &PeerId, to: &PeerId, payload: Payload) {
        if !self.link_up(from, to) {
            self.queued
                .entry((from.clone(), to.clone()))
                .or_default()
                .push_back(payload);
            return;
        }
        let payload = if payload.is_file() {
            match self.corrupt_next.get_mut(&(from.clone(), to.clone())) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    payload.corrupted()
                }
                _ => payload,
            }
        } else {
            payload
        };
        let reply = self
            .peers
            .get_mut(to)
            .and_then(|state| state.receive(from, payload));
        if let Some(reply) = reply {
            self.transmit(to, from, reply);
        }
    }

    fn push(&mut self, peer: &PeerId, event: TransportEvent) {
        if let Some(state) = self.peers.get_mut(peer) {
            state.push(event);
        }
    }
}

/// Rede em memória no mesmo processo.
///
/// Todos os pontos criados com [`LocalNetwork::endpoint`] ficam ligados entre
/// si. A entrega é imediata: ao voltar de `send`, o evento já está na fila do
/// receptor. Não há threads nem relógio; a rede pode ser clonada (os clones
/// compartilham o mesmo estado).
///
/// ```
/// use dubsim_transport::{LocalNetwork, Transport, TransportEvent};
///
/// let rede = LocalNetwork::new();
/// let mut host = rede.endpoint("host").unwrap();
/// let mut jogador = rede.endpoint("jogador").unwrap();
/// jogador.send(&"host".into(), b"oi".to_vec()).unwrap();
/// let eventos = host.poll();
/// assert!(eventos.contains(&TransportEvent::Message {
///     from: "jogador".into(),
///     bytes: b"oi".to_vec(),
/// }));
/// ```
#[derive(Clone, Default)]
pub struct LocalNetwork {
    state: Arc<Mutex<LocalState>>,
}

impl LocalNetwork {
    /// Cria uma rede vazia.
    pub fn new() -> Self {
        Self::default()
    }

    /// Cria um ponto ligado a todos os pontos já existentes. Cada lado recebe
    /// [`TransportEvent::PeerConnected`] do outro.
    pub fn endpoint(&self, peer: impl Into<PeerId>) -> Result<LocalTransport, TransportError> {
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
        Ok(LocalTransport {
            peer,
            state: Arc::clone(&self.state),
        })
    }

    /// Derruba o enlace entre `a` e `b` (os dois recebem
    /// [`TransportEvent::PeerDisconnected`]). Enquanto estiver caído, o que for
    /// enviado fica em fila. Sem efeito se já estiver caído.
    pub fn disconnect(&self, a: &PeerId, b: &PeerId) -> Result<(), TransportError> {
        let mut st = lock(&self.state);
        st.check_peers(a, b)?;
        if st.down.insert(link_key(a, b)) {
            st.push(a, TransportEvent::PeerDisconnected { peer: b.clone() });
            st.push(b, TransportEvent::PeerDisconnected { peer: a.clone() });
        }
        Ok(())
    }

    /// Restabelece o enlace entre `a` e `b`: os dois recebem
    /// [`TransportEvent::PeerConnected`] e as filas acumuladas são entregues em
    /// ordem. Sem efeito se o enlace já estiver ativo.
    pub fn reconnect(&self, a: &PeerId, b: &PeerId) -> Result<(), TransportError> {
        let mut st = lock(&self.state);
        st.check_peers(a, b)?;
        if !st.down.remove(&link_key(a, b)) {
            return Ok(());
        }
        st.push(a, TransportEvent::PeerConnected { peer: b.clone() });
        st.push(b, TransportEvent::PeerConnected { peer: a.clone() });
        for (from, to) in [(a, b), (b, a)] {
            let queue = st
                .queued
                .remove(&(from.clone(), to.clone()))
                .unwrap_or_default();
            for payload in queue {
                st.transmit(from, to, payload);
            }
        }
        Ok(())
    }

    /// Faz as próximas `count` cópias de arquivo de `from` para `to` chegarem
    /// corrompidas (um byte alterado), para testar a recusa por hash.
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
}

/// Ponto de uma [`LocalNetwork`]. Implementa [`Transport`].
pub struct LocalTransport {
    peer: PeerId,
    state: Arc<Mutex<LocalState>>,
}

impl LocalTransport {
    fn check_target(st: &LocalState, me: &PeerId, to: &PeerId) -> Result<(), TransportError> {
        if to == me {
            return Err(TransportError::SendToSelf(to.clone()));
        }
        if !st.peers.contains_key(to) {
            return Err(TransportError::UnknownPeer(to.clone()));
        }
        Ok(())
    }

    fn me<'a>(st: &'a mut LocalState, peer: &PeerId) -> &'a mut EndpointState {
        st.peers
            .get_mut(peer)
            .expect("o ponto local existe enquanto o LocalTransport existir")
    }
}

impl Transport for LocalTransport {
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
        st.transmit(&self.peer, to, Payload::Message(bytes));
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
        st.transmit(&self.peer, to, payload);
        Ok(())
    }

    fn acknowledge_file(&mut self, from: &PeerId, file_id: &FileId) -> Result<(), TransportError> {
        let mut st = lock(&self.state);
        let payload = Self::me(&mut st, &self.peer).acknowledge(from, file_id)?;
        st.transmit(&self.peer, from, payload);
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
