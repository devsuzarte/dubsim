//! Identificadores e resumo de integridade usados pelo contrato de transporte.

use std::fmt;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

macro_rules! string_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// Cria o identificador a partir de qualquer texto.
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            /// Devolve o texto do identificador.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({:?})", stringify!($name), self.0)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self::new(value)
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }
    };
}

string_id!(
    /// Identificador de um ponto (par) da rede de transporte.
    ///
    /// É próprio do transporte: a integração decide como mapeá-lo para o
    /// participante da sessão (por exemplo, usando o mesmo texto do
    /// `ParticipantId`). Este crate não depende de `dubsim-session`.
    PeerId
);

string_id!(
    /// Identificador de um arquivo enviado com [`Transport::send_file`](crate::Transport::send_file).
    ///
    /// Para takes, a integração pode usar o texto do `TakeId`. O par
    /// `(remetente, FileId)` identifica a transferência pendente.
    FileId
);

/// Resumo SHA-256 (32 bytes) de um arquivo.
///
/// O remetente calcula o resumo no envio; o receptor recalcula sobre os bytes
/// recebidos e só entrega o arquivo à aplicação se os dois coincidirem
/// (RF-SES-08).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Sha256Digest(pub [u8; 32]);

impl Sha256Digest {
    /// Calcula o SHA-256 de `bytes`.
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    /// Devolve os 32 bytes do resumo.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Representação hexadecimal em minúsculas (64 caracteres).
    pub fn to_hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sha256Digest({})", self.to_hex())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_de_texto_vazio_confere_com_valor_conhecido() {
        assert_eq!(
            Sha256Digest::of(b"").to_hex(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn peer_id_serializa_como_texto() {
        let id = PeerId::new("host");
        assert_eq!(id.as_str(), "host");
        assert_eq!(id.to_string(), "host");
        assert_eq!(PeerId::from("host"), id);
    }
}
