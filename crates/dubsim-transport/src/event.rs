//! Eventos devolvidos por [`Transport::poll`](crate::Transport::poll).

use serde::{Deserialize, Serialize};

use crate::types::{FileId, PeerId, Sha256Digest};

/// Evento observado por um ponto da rede.
///
/// Os eventos de um mesmo par chegam na ordem em que aconteceram. Mensagens e
/// arquivos vindos de um mesmo remetente formam um único fluxo ordenado: se o
/// remetente chamou `send` e depois `send_file`, o receptor vê a mensagem
/// antes da primeira cópia do arquivo. Um reenvio por hash inválido entra no
/// fim do fluxo, depois do que já tinha sido enviado.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TransportEvent {
    /// O enlace com `peer` ficou disponível (primeira conexão ou reconexão).
    PeerConnected {
        /// Par que se conectou.
        peer: PeerId,
    },
    /// O enlace com `peer` caiu. O que já foi aceito por `send`/`send_file`
    /// continua guardado e segue após a reconexão.
    PeerDisconnected {
        /// Par que se desconectou.
        peer: PeerId,
    },
    /// Mensagem recebida de `from`, entregue exatamente uma vez e em ordem.
    Message {
        /// Remetente.
        from: PeerId,
        /// Conteúdo opaco (o núcleo de sessão serializa o envelope).
        bytes: Vec<u8>,
    },
    /// Lado receptor: arquivo íntegro (SHA-256 conferido) vindo de `from`.
    ///
    /// O receptor MUST chamar
    /// [`Transport::acknowledge_file`](crate::Transport::acknowledge_file)
    /// depois de guardar o arquivo de forma durável; só então o remetente o
    /// considera entregue.
    FileReceived {
        /// Remetente.
        from: PeerId,
        /// Identificador escolhido pelo remetente.
        file_id: FileId,
        /// Conteúdo do arquivo.
        bytes: Vec<u8>,
        /// Resumo conferido (igual ao calculado pelo remetente).
        sha256: Sha256Digest,
    },
    /// Lado receptor: progresso de um arquivo grande chegando (no máximo um
    /// evento por ponto percentual). Só informativo: o arquivo só vale com
    /// [`TransportEvent::FileReceived`]. Transportes podem não emitir.
    FileProgress {
        /// Remetente.
        from: PeerId,
        /// Identificador do arquivo.
        file_id: FileId,
        /// Bytes recebidos até agora.
        received: u64,
        /// Tamanho total anunciado.
        total: u64,
    },
    /// Lado receptor: uma cópia do arquivo chegou com resumo diferente do
    /// informado pelo remetente. A cópia foi descartada e o transporte já
    /// pediu o reenvio; nada precisa ser feito pela aplicação.
    FileRejected {
        /// Remetente.
        from: PeerId,
        /// Identificador do arquivo recusado.
        file_id: FileId,
        /// Resumo calculado pelo remetente.
        expected: Sha256Digest,
        /// Resumo dos bytes que chegaram.
        actual: Sha256Digest,
    },
    /// Lado remetente: o receptor recusou uma cópia (hash não conferiu) e o
    /// transporte reenviou o arquivo automaticamente.
    FileResent {
        /// Destinatário.
        to: PeerId,
        /// Identificador do arquivo.
        file_id: FileId,
        /// Número da tentativa em curso (a primeira é 1, o primeiro reenvio é 2).
        attempt: u32,
    },
    /// Lado remetente: o receptor confirmou o arquivo. Só a partir deste
    /// evento o arquivo conta como entregue (RF-SES-08).
    FileAcknowledged {
        /// Destinatário que confirmou.
        to: PeerId,
        /// Identificador do arquivo confirmado.
        file_id: FileId,
    },
}

impl TransportEvent {
    /// Verdadeiro para [`TransportEvent::PeerConnected`] e
    /// [`TransportEvent::PeerDisconnected`].
    pub fn is_connection_event(&self) -> bool {
        matches!(
            self,
            TransportEvent::PeerConnected { .. } | TransportEvent::PeerDisconnected { .. }
        )
    }
}
