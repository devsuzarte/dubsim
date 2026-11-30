//! Rede LAN em loopback para a suíte de contrato (só com a feature
//! `ganchos-teste`).
//!
//! Cada ponto escuta em `127.0.0.1` numa porta livre e disca para todos os
//! pontos criados antes dele (malha completa, como a `LocalNetwork`). Os
//! ganchos de [`LanProbe`] derrubam e religam enlaces e corrompem cópias de
//! arquivo; [`ContractNetwork::settle`] espera, em tempo real, até todas as
//! filas de saída dos enlaces ativos ficarem vazias.

use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::thread;
use std::time::{Duration, Instant};

use dubsim_domain::ParticipantId;
use dubsim_transport::contract::ContractNetwork;
use dubsim_transport::PeerId;

use crate::transport::{LanProbe, LanTransport};

/// Tempo máximo de espera de [`ContractNetwork::settle`] e da criação de um
/// ponto antes de o teste falhar.
pub const SETTLE_TIMEOUT: Duration = Duration::from_secs(30);

struct Node {
    peer: PeerId,
    addr: SocketAddr,
    probe: LanProbe,
}

/// Rede de pontos [`LanTransport`] em `127.0.0.1`.
#[derive(Default)]
pub struct LoopbackNetwork {
    nodes: Vec<Node>,
    down: BTreeSet<(PeerId, PeerId)>,
}

fn key(a: &PeerId, b: &PeerId) -> (PeerId, PeerId) {
    if a <= b {
        (a.clone(), b.clone())
    } else {
        (b.clone(), a.clone())
    }
}

impl LoopbackNetwork {
    /// Rede vazia.
    pub fn new() -> Self {
        Self::default()
    }

    fn probe(&self, peer: &PeerId) -> &LanProbe {
        &self
            .nodes
            .iter()
            .find(|n| &n.peer == peer)
            .unwrap_or_else(|| panic!("ponto {peer} não existe na rede de loopback"))
            .probe
    }

    /// Verdadeiro se todos os enlaces estão no estado pedido (ativos ou
    /// derrubados) e os ativos não têm nada sem confirmação.
    fn quiet(&self) -> bool {
        for (i, a) in self.nodes.iter().enumerate() {
            for b in self.nodes.iter().skip(i + 1) {
                let up = !self.down.contains(&key(&a.peer, &b.peer));
                let sa = a.probe.link_status(&b.peer);
                let sb = b.probe.link_status(&a.peer);
                let ok = match (up, sa, sb) {
                    (true, Some(x), Some(y)) => {
                        x.connected && y.connected && x.unacked == 0 && y.unacked == 0
                    }
                    (true, _, _) => false,
                    (false, x, y) => {
                        !x.is_some_and(|s| s.connected) && !y.is_some_and(|s| s.connected)
                    }
                };
                if !ok {
                    return false;
                }
            }
        }
        true
    }

    fn activity(&self) -> Vec<u64> {
        self.nodes.iter().map(|n| n.probe.activity()).collect()
    }

    fn wait_quiet(&self, what: &str) {
        let start = Instant::now();
        loop {
            let before = self.activity();
            if self.quiet() {
                thread::sleep(Duration::from_millis(2));
                if self.quiet() && self.activity() == before {
                    return;
                }
            } else {
                thread::sleep(Duration::from_millis(1));
            }
            assert!(
                start.elapsed() < SETTLE_TIMEOUT,
                "a rede de loopback não assentou em {SETTLE_TIMEOUT:?} ({what})"
            );
        }
    }
}

impl ContractNetwork for LoopbackNetwork {
    type Transport = LanTransport;

    fn create_endpoint(&mut self, peer: &PeerId) -> LanTransport {
        let t = LanTransport::bind(
            ParticipantId::new(peer.as_str()),
            SocketAddr::from(([127, 0, 0, 1], 0)),
        )
        .expect("porta livre em 127.0.0.1");
        for n in &self.nodes {
            let got = t.connect(n.addr).expect("conexão em loopback");
            assert_eq!(got, n.peer, "par inesperado em {}", n.addr);
        }
        self.nodes.push(Node {
            peer: peer.clone(),
            addr: t.local_addr(),
            probe: t.probe(),
        });
        self.wait_quiet("criação do ponto");
        t
    }

    fn settle(&mut self) {
        self.wait_quiet("settle");
    }

    fn disconnect(&mut self, a: &PeerId, b: &PeerId) -> bool {
        self.probe(a).block(b);
        self.probe(b).block(a);
        self.down.insert(key(a, b));
        true
    }

    fn reconnect(&mut self, a: &PeerId, b: &PeerId) -> bool {
        self.probe(a).unblock(b);
        self.probe(b).unblock(a);
        self.down.remove(&key(a, b));
        true
    }

    fn corrupt_next_file(&mut self, from: &PeerId, to: &PeerId) -> bool {
        self.probe(from).corrupt_next_file(to);
        true
    }
}
