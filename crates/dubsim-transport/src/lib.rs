//! Contrato de transporte da sessão (ADR-0004, ADR-0007) e suas implementações
//! local e de teste.
//!
//! O núcleo de sessão depende apenas de um canal de mensagens ordenadas e
//! confiáveis e de um canal de arquivos com verificação de integridade e
//! confirmação (RF-SES-06). Este crate define esse contrato no trait
//! [`Transport`] e oferece:
//!
//! - [`LocalNetwork`] / [`LocalTransport`]: rede em memória no mesmo processo,
//!   com entrega imediata (single player e multiplayer local);
//! - [`TestNetwork`] / [`TestTransport`]: rede simulada com relógio lógico e
//!   semente, com atraso, perda com retransmissão, duplicação, queda e
//!   reconexão e corrupção de arquivos programáveis;
//! - [`contract`]: suíte de contrato genérica que qualquer implementação
//!   (inclusive o futuro transporte LAN) precisa passar.
//!
//! O transporte leva bytes opacos: não conhece comandos, eventos nem o
//! envelope versionado da sessão, e não depende de `dubsim-session` nem de
//! `dubsim-domain`.
//!
//! # Modelo de uso
//!
//! Tudo é síncrono e orientado a `poll`: as operações apenas enfileiram, e a
//! aplicação chama [`Transport::poll`] para obter os [`TransportEvent`]s. Os
//! transportes local e de teste não criam threads nem leem o relógio do
//! sistema.
//!
//! # Envio de arquivo (takes, RF-SES-08)
//!
//! 1. O remetente chama [`Transport::send_file`]; o transporte calcula o
//!    SHA-256 e guarda o arquivo como pendente ([`Transport::pending_files`]).
//! 2. O receptor recalcula o hash. Se não conferir, recebe
//!    [`TransportEvent::FileRejected`], o remetente recebe
//!    [`TransportEvent::FileResent`] e o arquivo é reenviado automaticamente,
//!    quantas vezes for preciso.
//! 3. Se conferir, o receptor recebe [`TransportEvent::FileReceived`], guarda
//!    o arquivo de forma durável e chama [`Transport::acknowledge_file`].
//! 4. O remetente recebe [`TransportEvent::FileAcknowledged`]; só então o
//!    arquivo conta como entregue e sai de [`Transport::pending_files`].
//!
//! ```
//! use dubsim_transport::{LocalNetwork, Transport, TransportEvent};
//!
//! let rede = LocalNetwork::new();
//! let mut host = rede.endpoint("host").unwrap();
//! let mut jogador = rede.endpoint("jogador").unwrap();
//! let host_id = host.local_peer().clone();
//!
//! jogador.send_file(&host_id, "take-1".into(), vec![1, 2, 3]).unwrap();
//! assert_eq!(jogador.pending_files().len(), 1);
//!
//! for evento in host.poll() {
//!     if let TransportEvent::FileReceived { from, file_id, .. } = evento {
//!         // ... gravar em disco antes de confirmar ...
//!         host.acknowledge_file(&from, &file_id).unwrap();
//!     }
//! }
//! assert!(jogador
//!     .poll()
//!     .iter()
//!     .any(|e| matches!(e, TransportEvent::FileAcknowledged { .. })));
//! assert!(jogador.pending_files().is_empty());
//! ```

#![warn(missing_docs)]

pub mod contract;
mod endpoint;
mod error;
mod event;
mod local;
mod rng;
mod simulated;
mod types;

pub use error::TransportError;
pub use event::TransportEvent;
pub use local::{LocalNetwork, LocalTransport};
pub use simulated::{
    Faults, FrameKind, NetworkStats, TestNetwork, TestTransport, TraceEntry, TraceKind,
};
pub use types::{FileId, PeerId, Sha256Digest};

/// Contrato de transporte usado pelo núcleo de sessão (RF-SES-06).
///
/// Garantias que toda implementação MUST cumprir (verificadas por
/// [`contract`]):
///
/// - **Ordem e confiabilidade por par**: tudo o que `send`, `send_file` e
///   `acknowledge_file` aceitaram (`Ok`) para um par chega a ele exatamente
///   uma vez e na ordem de envio, mesmo com perda, duplicação, atraso ou queda
///   e reconexão do enlace no meio do caminho. Não há garantia de ordem entre
///   remetentes diferentes.
/// - **Queda**: enviar para um par conhecido mas desconectado não é erro; o
///   conteúdo fica guardado e segue na reconexão, sem reentregar o que já
///   tinha sido entregue. **[A verificar]** no transporte LAN: limite de
///   memória dessas filas e o que fazer com um par que nunca volta (por
///   exemplo, o processo do par reiniciou).
/// - **Arquivos**: SHA-256 calculado pelo remetente e conferido pelo receptor;
///   cópia que não confere é recusada e reenviada automaticamente; o arquivo
///   só conta como entregue para o remetente após a confirmação do receptor
///   ([`TransportEvent::FileAcknowledged`]). Os transportes local e de teste
///   levam o arquivo inteiro em memória; **[A verificar]** fatiamento de
///   arquivos grandes no transporte LAN.
/// - **Conexão**: [`TransportEvent::PeerConnected`] e
///   [`TransportEvent::PeerDisconnected`] informam as mudanças do enlace.
///
/// O trait é usável como objeto (`dyn Transport`).
pub trait Transport {
    /// Identificador deste ponto.
    fn local_peer(&self) -> &PeerId;

    /// Pares com enlace ativo neste momento, em ordem crescente de
    /// identificador.
    fn connected_peers(&self) -> Vec<PeerId>;

    /// Envia uma mensagem a `to`.
    ///
    /// # Erros
    /// [`TransportError::UnknownPeer`] se `to` nunca se conectou;
    /// [`TransportError::SendToSelf`] se `to` é este ponto.
    fn send(&mut self, to: &PeerId, bytes: Vec<u8>) -> Result<(), TransportError>;

    /// Envia um arquivo a `to`, que fica pendente até a confirmação.
    ///
    /// # Erros
    /// Os de [`Transport::send`] e [`TransportError::FileAlreadyPending`] se já
    /// existe envio pendente com o mesmo `file_id` para `to`.
    fn send_file(
        &mut self,
        to: &PeerId,
        file_id: FileId,
        bytes: Vec<u8>,
    ) -> Result<(), TransportError>;

    /// Confirma ao remetente `from` um arquivo recebido íntegro
    /// ([`TransportEvent::FileReceived`]). Chame depois de guardá-lo de forma
    /// durável. A confirmação segue as mesmas garantias das mensagens.
    ///
    /// # Erros
    /// [`TransportError::UnknownFile`] se não há arquivo `file_id` de `from`
    /// recebido íntegro e ainda sem confirmação.
    fn acknowledge_file(&mut self, from: &PeerId, file_id: &FileId) -> Result<(), TransportError>;

    /// Arquivos enviados por este ponto que ainda não foram confirmados, como
    /// pares `(destinatário, arquivo)` em ordem crescente.
    fn pending_files(&self) -> Vec<(PeerId, FileId)>;

    /// Retira e devolve os eventos acumulados desde a última chamada, em
    /// ordem. Não bloqueia; devolve vazio se não houver nada.
    fn poll(&mut self) -> Vec<TransportEvent>;
}
