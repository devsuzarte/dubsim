//! Erros de uso do contrato de transporte.

use thiserror::Error;

use crate::types::{FileId, PeerId};

/// Erro devolvido pelas operações de [`Transport`](crate::Transport) e das
/// redes local e de teste.
///
/// Falhas de rede (perda, atraso, queda) não são erros: o transporte as
/// absorve e as informa por eventos. Os erros abaixo são de uso.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum TransportError {
    /// O par nunca se conectou a esta rede.
    #[error("par desconhecido: {0}")]
    UnknownPeer(PeerId),
    /// Um ponto tentou enviar para si mesmo.
    #[error("um ponto não pode enviar para si mesmo ({0})")]
    SendToSelf(PeerId),
    /// Já existe um ponto com este identificador na rede.
    #[error("já existe um ponto com o identificador {0} nesta rede")]
    PeerAlreadyExists(PeerId),
    /// Já há um envio de arquivo com este identificador aguardando confirmação.
    #[error("o arquivo {file_id} para {to} já aguarda confirmação")]
    FileAlreadyPending {
        /// Destinatário.
        to: PeerId,
        /// Identificador repetido.
        file_id: FileId,
    },
    /// Confirmação de um arquivo que não foi recebido íntegro ou já foi
    /// confirmado.
    #[error("nenhum arquivo {file_id} de {from} aguarda confirmação")]
    UnknownFile {
        /// Remetente informado.
        from: PeerId,
        /// Identificador informado.
        file_id: FileId,
    },
}
