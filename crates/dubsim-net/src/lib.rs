//! Transporte LAN (TCP + descoberta UDP) que implementa o [`Transport`] do
//! núcleo (RF-LAN-*, ADR-0004, ADR-0011 §9).
//!
//! - [`LanTransport`]: mensagens e arquivos sobre TCP com as mesmas garantias
//!   do `LocalTransport` (ordem e entrega única por par, SHA-256 com recusa e
//!   reenvio automático, confirmação do receptor, fila durante a queda e
//!   reconexão sem reentrega). Passa em `dubsim_transport::contract::run_all`.
//! - [`room_code`]: código de sala de 6 caracteres sem ambíguos.
//! - [`discovery`]: anúncio e busca de salas por UDP broadcast.
//!
//! Formato de fio: veja o README do crate e o módulo `wire` (quadros com
//! tamanho + cabeçalho JSON + dados binários; protocolo
//! [`PROTOCOL_VERSION`]).
//!
//! ```no_run
//! use std::time::Duration;
//! use dubsim_domain::ParticipantId;
//! use dubsim_net::{discovery, room_code, LanTransport, DEFAULT_PORT};
//! use dubsim_transport::Transport;
//!
//! # fn main() -> std::io::Result<()> {
//! // Host
//! let mut host = LanTransport::host(ParticipantId::new("host"), DEFAULT_PORT)?;
//! let codigo = room_code();
//! let _anuncio = discovery::announce(&codigo, host.local_addr().port())?;
//!
//! // Participante (em outro computador)
//! let endereco = discovery::find(&codigo, Duration::from_secs(5))?.expect("sala encontrada");
//! let mut ana = LanTransport::join(ParticipantId::new("ana"), endereco)?;
//! ana.send(&"host".into(), b"oi".to_vec()).unwrap();
//! let _eventos = host.poll();
//! # Ok(())
//! # }
//! ```
//!
//! [`Transport`]: dubsim_transport::Transport

#![warn(missing_docs)]

pub mod discovery;
mod room;
#[cfg(feature = "ganchos-teste")]
pub mod teste;
mod transport;
mod wire;

pub use room::{normalize_room_code, room_code, ROOM_CODE_ALPHABET, ROOM_CODE_LEN};
#[cfg(feature = "ganchos-teste")]
pub use transport::{LanProbe, LinkStatus};
pub use transport::{
    LanTransport, CONNECT_TIMEOUT, DEFAULT_PORT, HANDSHAKE_TIMEOUT, IDLE_TIMEOUT, PING_INTERVAL,
    RECONNECT_INTERVAL, WRITE_TIMEOUT,
};
pub use wire::{FILE_CHUNK, MAX_DATA, PROTOCOL_VERSION};
