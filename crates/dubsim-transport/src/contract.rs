//! Suíte de contrato genérica do transporte (RF-SES-06, RF-SES-08).
//!
//! Qualquer implementação de [`Transport`] passa pelos mesmos casos. Para
//! isso, a implementação oferece uma "rede de teste" que cria pontos e
//! controla o ambiente: o trait [`ContractNetwork`]. As redes
//! [`LocalNetwork`] e [`TestNetwork`] já o implementam; o transporte LAN da
//! Fase 6 implementará o seu.
//!
//! Cada caso é uma função pública que recebe a rede e entra em pânico (com
//! mensagem em pt-BR) se o contrato for violado, o que serve direto em
//! `#[test]`. [`run_all`] roda todos, criando uma rede nova por caso com a
//! fábrica recebida:
//!
//! ```
//! use dubsim_transport::contract;
//! use dubsim_transport::{Faults, LocalNetwork, TestNetwork};
//!
//! contract::run_all(LocalNetwork::new).assert_complete();
//! contract::run_all(|| TestNetwork::with_faults(7, Faults::hostile())).assert_complete();
//! ```
//!
//! Casos que dependem de uma capacidade que a rede não oferece (derrubar
//! enlace, corromper arquivo) são marcados como pulados no
//! [`ContractReport`]; [`ContractReport::assert_complete`] falha se houver
//! algum pulado.

use crate::{
    FileId, LocalNetwork, PeerId, Sha256Digest, TestNetwork, Transport, TransportError,
    TransportEvent,
};

/// Tempo lógico máximo que [`TestNetwork`] usa para assentar o tráfego em
/// [`ContractNetwork::settle`] (10 minutos simulados).
pub const TEST_NETWORK_SETTLE_LIMIT_MS: u64 = 600_000;

/// Rede controlável sobre a qual a suíte roda.
pub trait ContractNetwork {
    /// Transporte criado por esta rede.
    type Transport: Transport;

    /// Cria um ponto com o identificador dado, ligado aos demais.
    fn create_endpoint(&mut self, peer: &PeerId) -> Self::Transport;

    /// Leva o tráfego pendente até o fim (entregas, confirmações e
    /// retransmissões) nos enlaces ativos. Na rede local não faz nada; na de
    /// teste avança o relógio lógico.
    fn settle(&mut self);

    /// Derruba o enlace entre `a` e `b`. Devolve `false` se a rede não
    /// oferece essa capacidade (o caso é pulado).
    fn disconnect(&mut self, a: &PeerId, b: &PeerId) -> bool;

    /// Restabelece o enlace entre `a` e `b`. Devolve `false` se não oferece.
    fn reconnect(&mut self, a: &PeerId, b: &PeerId) -> bool;

    /// Faz a próxima cópia de arquivo de `from` para `to` chegar corrompida.
    /// Devolve `false` se não oferece.
    fn corrupt_next_file(&mut self, from: &PeerId, to: &PeerId) -> bool;
}

impl ContractNetwork for LocalNetwork {
    type Transport = crate::LocalTransport;

    fn create_endpoint(&mut self, peer: &PeerId) -> Self::Transport {
        self.endpoint(peer.clone())
            .expect("identificador novo na rede local")
    }

    fn settle(&mut self) {}

    fn disconnect(&mut self, a: &PeerId, b: &PeerId) -> bool {
        LocalNetwork::disconnect(self, a, b).expect("pares existentes");
        true
    }

    fn reconnect(&mut self, a: &PeerId, b: &PeerId) -> bool {
        LocalNetwork::reconnect(self, a, b).expect("pares existentes");
        true
    }

    fn corrupt_next_file(&mut self, from: &PeerId, to: &PeerId) -> bool {
        self.corrupt_next_files(from, to, 1)
            .expect("pares existentes");
        true
    }
}

impl ContractNetwork for TestNetwork {
    type Transport = crate::TestTransport;

    fn create_endpoint(&mut self, peer: &PeerId) -> Self::Transport {
        self.endpoint(peer.clone())
            .expect("identificador novo na rede de teste")
    }

    fn settle(&mut self) {
        assert!(
            self.run_until_idle(TEST_NETWORK_SETTLE_LIMIT_MS),
            "a rede de teste não ficou ociosa em {TEST_NETWORK_SETTLE_LIMIT_MS} ms simulados"
        );
    }

    fn disconnect(&mut self, a: &PeerId, b: &PeerId) -> bool {
        TestNetwork::disconnect(self, a, b).expect("pares existentes");
        true
    }

    fn reconnect(&mut self, a: &PeerId, b: &PeerId) -> bool {
        TestNetwork::reconnect(self, a, b).expect("pares existentes");
        true
    }

    fn corrupt_next_file(&mut self, from: &PeerId, to: &PeerId) -> bool {
        self.corrupt_next_files(from, to, 1)
            .expect("pares existentes");
        true
    }
}

/// Resultado de um caso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseOutcome {
    /// O caso passou.
    Passed,
    /// O caso foi pulado porque a rede não oferece a capacidade indicada.
    Skipped(&'static str),
}

/// Relatório de [`run_all`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContractReport {
    /// Nomes dos casos que passaram.
    pub passed: Vec<&'static str>,
    /// Casos pulados, com o motivo.
    pub skipped: Vec<(&'static str, &'static str)>,
}

impl ContractReport {
    /// Entra em pânico se algum caso foi pulado.
    pub fn assert_complete(&self) {
        assert!(
            self.skipped.is_empty(),
            "casos de contrato pulados: {:?}",
            self.skipped
        );
    }
}

/// Assinatura de um caso da suíte.
pub type Case<N> = fn(&mut N) -> CaseOutcome;

/// Lista de casos da suíte, com nome.
pub fn cases<N: ContractNetwork>() -> Vec<(&'static str, Case<N>)> {
    vec![
        ("conexao_e_desconexao", conexao_e_desconexao::<N>),
        ("ordem_por_par", ordem_por_par::<N>),
        (
            "entrega_confiavel_bidirecional",
            entrega_confiavel_bidirecional::<N>,
        ),
        (
            "mensagem_e_arquivo_no_mesmo_fluxo",
            mensagem_e_arquivo_no_mesmo_fluxo::<N>,
        ),
        (
            "arquivo_integro_confirmado",
            arquivo_integro_confirmado::<N>,
        ),
        (
            "arquivo_corrompido_recusado_e_reenviado",
            arquivo_corrompido_recusado_e_reenviado::<N>,
        ),
        ("reconexao_sem_reentrega", reconexao_sem_reentrega::<N>),
        (
            "arquivo_pendente_sobrevive_a_queda",
            arquivo_pendente_sobrevive_a_queda::<N>,
        ),
        ("erros_de_uso", erros_de_uso::<N>),
    ]
}

/// Roda todos os casos, cada um sobre uma rede nova criada por `factory`.
pub fn run_all<N, F>(mut factory: F) -> ContractReport
where
    N: ContractNetwork,
    F: FnMut() -> N,
{
    let mut report = ContractReport::default();
    for (name, case) in cases::<N>() {
        let mut net = factory();
        match case(&mut net) {
            CaseOutcome::Passed => report.passed.push(name),
            CaseOutcome::Skipped(why) => report.skipped.push((name, why)),
        }
    }
    report
}

// ---------------------------------------------------------------- auxiliares

fn pid(s: &str) -> PeerId {
    PeerId::new(s)
}

fn msg(prefix: &str, i: usize) -> Vec<u8> {
    format!("{prefix}-{i}").into_bytes()
}

/// Bytes determinísticos para arquivos de teste.
fn pattern(len: usize, salt: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u8).wrapping_mul(31).wrapping_add(salt))
        .collect()
}

fn messages_from(events: &[TransportEvent], from: &PeerId) -> Vec<Vec<u8>> {
    events
        .iter()
        .filter_map(|e| match e {
            TransportEvent::Message { from: f, bytes } if f == from => Some(bytes.clone()),
            _ => None,
        })
        .collect()
}

fn received_files(events: &[TransportEvent]) -> Vec<(PeerId, FileId, Vec<u8>, Sha256Digest)> {
    events
        .iter()
        .filter_map(|e| match e {
            TransportEvent::FileReceived {
                from,
                file_id,
                bytes,
                sha256,
            } => Some((from.clone(), file_id.clone(), bytes.clone(), *sha256)),
            _ => None,
        })
        .collect()
}

fn acknowledged(events: &[TransportEvent]) -> Vec<(PeerId, FileId)> {
    events
        .iter()
        .filter_map(|e| match e {
            TransportEvent::FileAcknowledged { to, file_id } => Some((to.clone(), file_id.clone())),
            _ => None,
        })
        .collect()
}

fn connection_events(events: &[TransportEvent]) -> Vec<TransportEvent> {
    events
        .iter()
        .filter(|e| e.is_connection_event())
        .cloned()
        .collect()
}

fn connected(peer: &PeerId) -> TransportEvent {
    TransportEvent::PeerConnected { peer: peer.clone() }
}

fn disconnected(peer: &PeerId) -> TransportEvent {
    TransportEvent::PeerDisconnected { peer: peer.clone() }
}

// --------------------------------------------------------------------- casos

/// Pontos novos se veem conectados; queda e reconexão geram um evento de cada
/// lado e atualizam [`Transport::connected_peers`].
pub fn conexao_e_desconexao<N: ContractNetwork>(net: &mut N) -> CaseOutcome {
    let (a, b) = (pid("a"), pid("b"));
    let mut ta = net.create_endpoint(&a);
    let mut tb = net.create_endpoint(&b);
    net.settle();
    assert_eq!(ta.local_peer(), &a, "identificador do ponto a");
    assert_eq!(
        connection_events(&ta.poll()),
        vec![connected(&b)],
        "a deve ver b conectado"
    );
    assert_eq!(
        connection_events(&tb.poll()),
        vec![connected(&a)],
        "b deve ver a conectado"
    );
    assert_eq!(ta.connected_peers(), vec![b.clone()]);
    assert_eq!(tb.connected_peers(), vec![a.clone()]);

    if !net.disconnect(&a, &b) {
        return CaseOutcome::Skipped("rede não derruba enlace");
    }
    net.settle();
    assert_eq!(
        connection_events(&ta.poll()),
        vec![disconnected(&b)],
        "a deve ver b desconectado"
    );
    assert_eq!(
        connection_events(&tb.poll()),
        vec![disconnected(&a)],
        "b deve ver a desconectado"
    );
    assert!(ta.connected_peers().is_empty(), "a sem pares após a queda");
    assert!(tb.connected_peers().is_empty(), "b sem pares após a queda");

    assert!(
        net.reconnect(&a, &b),
        "rede que derruba enlace deve religá-lo"
    );
    net.settle();
    assert_eq!(connection_events(&ta.poll()), vec![connected(&b)]);
    assert_eq!(connection_events(&tb.poll()), vec![connected(&a)]);
    assert_eq!(ta.connected_peers(), vec![b]);
    CaseOutcome::Passed
}

/// Mensagens de cada remetente chegam na ordem de envio, exatamente uma vez,
/// mesmo com vários remetentes intercalados para o mesmo receptor.
pub fn ordem_por_par<N: ContractNetwork>(net: &mut N) -> CaseOutcome {
    let (a, b, c) = (pid("a"), pid("b"), pid("c"));
    let mut ta = net.create_endpoint(&a);
    let mut tb = net.create_endpoint(&b);
    let mut tc = net.create_endpoint(&c);
    let n = 40;
    let mut a_to_b = Vec::new();
    for i in 0..n {
        ta.send(&c, msg("a", i)).expect("a envia a c");
        tb.send(&c, msg("b", i)).expect("b envia a c");
        if i % 4 == 0 {
            ta.send(&b, msg("a-para-b", i)).expect("a envia a b");
            a_to_b.push(msg("a-para-b", i));
        }
    }
    net.settle();
    let ec = tc.poll();
    let expected_a: Vec<_> = (0..n).map(|i| msg("a", i)).collect();
    let expected_b: Vec<_> = (0..n).map(|i| msg("b", i)).collect();
    assert_eq!(messages_from(&ec, &a), expected_a, "ordem de a para c");
    assert_eq!(messages_from(&ec, &b), expected_b, "ordem de b para c");
    let eb = tb.poll();
    assert_eq!(messages_from(&eb, &a), a_to_b, "ordem de a para b");
    assert!(
        messages_from(&ta.poll(), &c).is_empty(),
        "a não recebeu nada de c"
    );
    CaseOutcome::Passed
}

/// Tráfego nos dois sentidos, em rodadas, com mensagens vazias e grandes:
/// tudo chega uma vez e em ordem.
pub fn entrega_confiavel_bidirecional<N: ContractNetwork>(net: &mut N) -> CaseOutcome {
    let (a, b) = (pid("a"), pid("b"));
    let mut ta = net.create_endpoint(&a);
    let mut tb = net.create_endpoint(&b);
    let mut sent_ab = Vec::new();
    let mut sent_ba = Vec::new();
    let mut got_ab = Vec::new();
    let mut got_ba = Vec::new();
    for round in 0..3 {
        for i in 0..50 {
            let m = match i {
                0 => Vec::new(),
                1 => pattern(64 * 1024, round as u8),
                _ => msg(&format!("ab{round}"), i),
            };
            ta.send(&b, m.clone()).expect("a envia a b");
            sent_ab.push(m);
            let m = msg(&format!("ba{round}"), i);
            tb.send(&a, m.clone()).expect("b envia a a");
            sent_ba.push(m);
        }
        net.settle();
        got_ab.extend(messages_from(&tb.poll(), &a));
        got_ba.extend(messages_from(&ta.poll(), &b));
    }
    assert_eq!(got_ab.len(), sent_ab.len(), "quantidade de a para b");
    assert_eq!(got_ab, sent_ab, "conteúdo e ordem de a para b");
    assert_eq!(got_ba, sent_ba, "conteúdo e ordem de b para a");
    CaseOutcome::Passed
}

/// Mensagens e arquivos do mesmo remetente formam um só fluxo ordenado: a
/// mensagem enviada antes do arquivo chega antes da primeira cópia dele, e a
/// enviada depois chega depois da primeira cópia.
pub fn mensagem_e_arquivo_no_mesmo_fluxo<N: ContractNetwork>(net: &mut N) -> CaseOutcome {
    let (a, b) = (pid("a"), pid("b"));
    let mut ta = net.create_endpoint(&a);
    let mut tb = net.create_endpoint(&b);
    ta.send(&b, b"antes".to_vec()).expect("mensagem antes");
    ta.send_file(&b, FileId::new("take-ordem"), pattern(2048, 3))
        .expect("arquivo");
    ta.send(&b, b"depois".to_vec()).expect("mensagem depois");
    net.settle();
    let eb = tb.poll();
    let pos = |pred: &dyn Fn(&TransportEvent) -> bool| eb.iter().position(pred);
    let antes = pos(&|e| matches!(e, TransportEvent::Message { bytes, .. } if bytes == b"antes"))
        .expect("mensagem 'antes' entregue");
    let depois = pos(&|e| matches!(e, TransportEvent::Message { bytes, .. } if bytes == b"depois"))
        .expect("mensagem 'depois' entregue");
    let primeira_copia = pos(&|e| {
        matches!(
            e,
            TransportEvent::FileReceived { .. } | TransportEvent::FileRejected { .. }
        )
    })
    .expect("alguma cópia do arquivo chegou");
    assert!(
        antes < primeira_copia,
        "mensagem anterior chega antes do arquivo"
    );
    assert!(
        primeira_copia < depois,
        "arquivo chega antes da mensagem posterior"
    );
    assert_eq!(
        received_files(&eb).len(),
        1,
        "arquivo entregue íntegro uma vez"
    );
    CaseOutcome::Passed
}

/// RF-SES-08: arquivo íntegro chega com o hash conferido e só conta como
/// entregue para o remetente depois da confirmação do receptor.
pub fn arquivo_integro_confirmado<N: ContractNetwork>(net: &mut N) -> CaseOutcome {
    let (a, b) = (pid("a"), pid("b"));
    let mut ta = net.create_endpoint(&a);
    let mut tb = net.create_endpoint(&b);
    let fid = FileId::new("take-1");
    let data = pattern(10_000, 1);
    ta.send_file(&b, fid.clone(), data.clone())
        .expect("envio do arquivo");
    assert_eq!(ta.pending_files(), vec![(b.clone(), fid.clone())]);
    net.settle();

    let files = received_files(&tb.poll());
    assert_eq!(files.len(), 1, "um único recebimento íntegro");
    let (from, got_id, bytes, sha) = &files[0];
    assert_eq!(from, &a);
    assert_eq!(got_id, &fid);
    assert_eq!(bytes, &data, "conteúdo íntegro");
    assert_eq!(*sha, Sha256Digest::of(&data), "hash conferido");

    assert!(
        acknowledged(&ta.poll()).is_empty(),
        "sem confirmação do receptor o arquivo não conta como entregue"
    );
    assert_eq!(
        ta.pending_files(),
        vec![(b.clone(), fid.clone())],
        "continua pendente antes da confirmação"
    );

    tb.acknowledge_file(&a, &fid).expect("confirmação");
    net.settle();
    assert_eq!(acknowledged(&ta.poll()), vec![(b.clone(), fid.clone())]);
    assert!(
        ta.pending_files().is_empty(),
        "nada pendente após a confirmação"
    );
    assert!(
        matches!(
            tb.acknowledge_file(&a, &fid),
            Err(TransportError::UnknownFile { .. })
        ),
        "confirmar duas vezes é erro"
    );
    CaseOutcome::Passed
}

/// RF-SES-08: cópia corrompida é recusada pelo receptor (sem confirmação), o
/// remetente reenvia e a entrega só se conclui com a cópia íntegra confirmada.
pub fn arquivo_corrompido_recusado_e_reenviado<N: ContractNetwork>(net: &mut N) -> CaseOutcome {
    let (a, b) = (pid("a"), pid("b"));
    let mut ta = net.create_endpoint(&a);
    let mut tb = net.create_endpoint(&b);
    if !net.corrupt_next_file(&a, &b) {
        return CaseOutcome::Skipped("rede não corrompe arquivo");
    }
    let fid = FileId::new("take-corrompido");
    let data = pattern(4096, 9);
    let expected = Sha256Digest::of(&data);
    ta.send_file(&b, fid.clone(), data.clone())
        .expect("envio do arquivo");
    net.settle();

    let eb = tb.poll();
    let file_events: Vec<&TransportEvent> = eb
        .iter()
        .filter(|e| {
            matches!(
                e,
                TransportEvent::FileReceived { .. } | TransportEvent::FileRejected { .. }
            )
        })
        .collect();
    match file_events.first() {
        Some(TransportEvent::FileRejected {
            from,
            file_id,
            expected: exp,
            actual,
        }) => {
            assert_eq!(from, &a);
            assert_eq!(file_id, &fid);
            assert_eq!(*exp, expected, "hash esperado é o do remetente");
            assert_ne!(actual, exp, "hash da cópia corrompida difere");
        }
        other => panic!("a primeira cópia deveria ser recusada, veio {other:?}"),
    }
    let files = received_files(&eb);
    assert_eq!(files.len(), 1, "uma única entrega íntegra após o reenvio");
    assert_eq!(files[0].2, data, "a cópia entregue é a íntegra");

    let ea = ta.poll();
    assert!(
        ea.iter().any(|e| matches!(
            e,
            TransportEvent::FileResent { to, file_id, attempt } if to == &b && file_id == &fid && *attempt >= 2
        )),
        "remetente informado do reenvio"
    );
    assert!(acknowledged(&ea).is_empty(), "recusa não é confirmação");
    assert_eq!(ta.pending_files(), vec![(b.clone(), fid.clone())]);

    tb.acknowledge_file(&a, &fid)
        .expect("confirmação da cópia íntegra");
    net.settle();
    assert_eq!(acknowledged(&ta.poll()), vec![(b, fid)]);
    assert!(ta.pending_files().is_empty());
    CaseOutcome::Passed
}

/// Queda e reconexão: o que foi aceito antes, durante e depois da queda chega
/// uma única vez e em ordem; nada já entregue é entregue de novo.
pub fn reconexao_sem_reentrega<N: ContractNetwork>(net: &mut N) -> CaseOutcome {
    let (a, b) = (pid("a"), pid("b"));
    let mut ta = net.create_endpoint(&a);
    let mut tb = net.create_endpoint(&b);
    let mut got_b = Vec::new();
    let mut got_a = Vec::new();
    for i in 0..10 {
        ta.send(&b, msg("m", i)).expect("envio antes da queda");
    }
    for i in 0..5 {
        tb.send(&a, msg("n", i)).expect("envio antes da queda");
    }
    net.settle();
    got_b.extend(messages_from(&tb.poll(), &a));
    got_a.extend(messages_from(&ta.poll(), &b));
    assert_eq!(got_b, (0..10).map(|i| msg("m", i)).collect::<Vec<_>>());

    for i in 10..15 {
        ta.send(&b, msg("m", i)).expect("envio logo antes da queda");
    }
    if !net.disconnect(&a, &b) {
        return CaseOutcome::Skipped("rede não derruba enlace");
    }
    for i in 15..20 {
        ta.send(&b, msg("m", i))
            .expect("envio para par desconectado é aceito");
    }
    for i in 5..10 {
        tb.send(&a, msg("n", i))
            .expect("envio para par desconectado é aceito");
    }
    net.settle();
    got_b.extend(messages_from(&tb.poll(), &a));
    got_a.extend(messages_from(&ta.poll(), &b));

    assert!(
        net.reconnect(&a, &b),
        "rede que derruba enlace deve religá-lo"
    );
    net.settle();
    got_b.extend(messages_from(&tb.poll(), &a));
    got_a.extend(messages_from(&ta.poll(), &b));

    assert_eq!(
        got_b,
        (0..20).map(|i| msg("m", i)).collect::<Vec<_>>(),
        "a para b: tudo uma vez, em ordem"
    );
    assert_eq!(
        got_a,
        (0..10).map(|i| msg("n", i)).collect::<Vec<_>>(),
        "b para a: tudo uma vez, em ordem"
    );

    // Uma segunda reconexão não reentrega nada.
    net.disconnect(&a, &b);
    net.settle();
    net.reconnect(&a, &b);
    net.settle();
    assert!(
        messages_from(&tb.poll(), &a).is_empty(),
        "nada reentregue a b"
    );
    assert!(
        messages_from(&ta.poll(), &b).is_empty(),
        "nada reentregue a a"
    );
    CaseOutcome::Passed
}

/// ADR-0007: envio de arquivo continua após a reconexão, e a confirmação dada
/// durante a queda chega ao remetente depois dela, uma única vez.
pub fn arquivo_pendente_sobrevive_a_queda<N: ContractNetwork>(net: &mut N) -> CaseOutcome {
    let (a, b) = (pid("a"), pid("b"));
    let mut ta = net.create_endpoint(&a);
    let mut tb = net.create_endpoint(&b);
    let (f1, f2) = (FileId::new("take-1"), FileId::new("take-2"));
    let (d1, d2) = (pattern(3000, 1), pattern(5000, 2));

    ta.send_file(&b, f1.clone(), d1.clone()).expect("envio f1");
    if !net.disconnect(&a, &b) {
        return CaseOutcome::Skipped("rede não derruba enlace");
    }
    ta.send_file(&b, f2.clone(), d2.clone())
        .expect("envio de arquivo para par desconectado é aceito");
    net.settle();
    let mut eb = tb.poll();
    assert!(net.reconnect(&a, &b));
    net.settle();
    eb.extend(tb.poll());

    let mut files = received_files(&eb);
    let had_rejection = eb
        .iter()
        .any(|e| matches!(e, TransportEvent::FileRejected { .. }));
    if !had_rejection {
        let ids: Vec<&FileId> = files.iter().map(|f| &f.1).collect();
        assert_eq!(
            ids,
            vec![&f1, &f2],
            "sem recusa, os arquivos chegam em ordem"
        );
    }
    // Um reenvio por hash inválido entra no fim do fluxo e pode inverter a ordem.
    files.sort_by(|x, y| x.1.cmp(&y.1));
    let ids: Vec<&FileId> = files.iter().map(|f| &f.1).collect();
    assert_eq!(ids, vec![&f1, &f2], "cada arquivo recebido uma vez");
    assert_eq!(files[0].2, d1);
    assert_eq!(files[1].2, d2);

    let mut ea = ta.poll();
    assert!(acknowledged(&ea).is_empty(), "nada confirmado ainda");
    tb.acknowledge_file(&a, &f1).expect("confirmação f1");
    net.disconnect(&a, &b);
    tb.acknowledge_file(&a, &f2)
        .expect("confirmação durante a queda é aceita");
    net.settle();
    ea.extend(ta.poll());
    net.reconnect(&a, &b);
    net.settle();
    ea.extend(ta.poll());

    assert_eq!(
        acknowledged(&ea),
        vec![(b.clone(), f1), (b, f2)],
        "cada confirmação chega uma vez, em ordem"
    );
    assert!(ta.pending_files().is_empty());
    CaseOutcome::Passed
}

/// Erros de uso: par desconhecido, envio para si mesmo, arquivo repetido
/// pendente e confirmação de arquivo inexistente.
pub fn erros_de_uso<N: ContractNetwork>(net: &mut N) -> CaseOutcome {
    let (a, b) = (pid("a"), pid("b"));
    let mut ta = net.create_endpoint(&a);
    let mut tb = net.create_endpoint(&b);
    let ninguem = pid("ninguem");
    assert_eq!(
        ta.send(&ninguem, vec![1]),
        Err(TransportError::UnknownPeer(ninguem.clone()))
    );
    assert_eq!(
        ta.send_file(&ninguem, FileId::new("x"), vec![1]),
        Err(TransportError::UnknownPeer(ninguem.clone()))
    );
    assert_eq!(
        ta.send(&a, vec![1]),
        Err(TransportError::SendToSelf(a.clone()))
    );
    let fid = FileId::new("repetido");
    ta.send_file(&b, fid.clone(), vec![1, 2])
        .expect("primeiro envio");
    assert_eq!(
        ta.send_file(&b, fid.clone(), vec![1, 2]),
        Err(TransportError::FileAlreadyPending {
            to: b.clone(),
            file_id: fid.clone(),
        })
    );
    let inexistente = FileId::new("inexistente");
    assert_eq!(
        tb.acknowledge_file(&a, &inexistente),
        Err(TransportError::UnknownFile {
            from: a.clone(),
            file_id: inexistente,
        })
    );
    net.settle();
    assert_eq!(
        received_files(&tb.poll()).len(),
        1,
        "o envio repetido recusado não gera segunda entrega"
    );
    CaseOutcome::Passed
}
