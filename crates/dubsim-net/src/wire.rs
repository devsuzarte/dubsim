//! Formato de fio do transporte LAN (protocolo versão [`PROTOCOL_VERSION`]).
//!
//! Cada quadro TCP é:
//!
//! ```text
//! u32 big-endian  tamanho do cabeçalho (até MAX_HEADER)
//! bytes           cabeçalho JSON (Header)
//! u32 big-endian  tamanho dos dados (até MAX_DATA)
//! bytes           dados binários (mensagem ou bloco de arquivo; vazio nos demais)
//! ```

use std::io::{self, Read, Write};
use std::sync::Arc;

use dubsim_transport::Sha256Digest;
use serde::{Deserialize, Serialize};

/// Versão do protocolo de fio da LAN. Pontos com versões diferentes recusam
/// a conexão no aperto de mão.
pub const PROTOCOL_VERSION: u32 = 1;

/// Identificação do aplicativo no aperto de mão e no anúncio UDP.
pub const APP_TAG: &str = "dubsim";

/// Tamanho máximo do cabeçalho JSON de um quadro.
pub const MAX_HEADER: usize = 64 * 1024;

/// Tamanho máximo dos dados de um quadro. Mensagens maiores são divididas
/// em pedaços desse tamanho.
pub const MAX_DATA: usize = 16 * 1024 * 1024;

/// Tamanho dos blocos em que os arquivos são fatiados.
pub const FILE_CHUNK: usize = 64 * 1024;

/// Cabeçalho de um quadro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub(crate) enum Header {
    /// Primeiro quadro de cada lado: quem sou e que protocolo falo.
    Ola {
        app: String,
        protocolo: u32,
        par: String,
        /// Número aleatório de cada execução do transporte; muda quando o
        /// processo do par reinicia.
        instancia: u64,
    },
    /// Conexão recusada (versão incompatível, identificador repetido...).
    Recusa { motivo: String },
    /// Segundo quadro de cada lado: até que número de sequência já recebi
    /// deste par (o resto é reenviado).
    Retomar { recebido_ate: u64 },
    /// Conteúdo confiável e numerado.
    Dados { seq: u64, conteudo: Conteudo },
    /// Confirmação cumulativa de transporte: recebi e processei até `ate`.
    Ack { ate: u64 },
    /// Sinal de vida (enlace ocioso).
    Ping,
}

/// Conteúdo de um quadro [`Header::Dados`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub(crate) enum Conteudo {
    /// Mensagem opaca (ou o último pedaço dela); os bytes vão nos dados do
    /// quadro.
    Mensagem,
    /// Pedaço inicial de uma mensagem maior que [`MAX_DATA`]; o receptor
    /// junta os pedaços até a [`Conteudo::Mensagem`] seguinte.
    MensagemParte,
    /// Começo de uma cópia de arquivo.
    ArquivoInicio {
        arquivo: String,
        tamanho: u64,
        /// SHA-256 calculado pelo remetente, em hexadecimal.
        sha256: String,
        tentativa: u32,
    },
    /// Bloco `indice` (a partir de 0) da cópia; os bytes vão nos dados.
    ArquivoBloco { arquivo: String, indice: u32 },
    /// Fim da cópia: o receptor confere o SHA-256.
    ArquivoFim { arquivo: String },
    /// Receptor guardou o arquivo e confirma (aplicação).
    ArquivoConfirmado { arquivo: String },
    /// Receptor recusou a cópia (hash não confere); o remetente reenvia.
    ArquivoRecusado { arquivo: String },
}

/// Fatia imutável compartilhada de um buffer (evita copiar arquivos grandes
/// para cada bloco e para cada reenvio).
#[derive(Debug, Clone)]
pub(crate) struct Chunk {
    buf: Arc<Vec<u8>>,
    start: usize,
    end: usize,
}

impl Chunk {
    pub(crate) fn empty() -> Self {
        Self::whole(Arc::new(Vec::new()))
    }

    pub(crate) fn whole(buf: Arc<Vec<u8>>) -> Self {
        let end = buf.len();
        Self { buf, start: 0, end }
    }

    pub(crate) fn slice(buf: &Arc<Vec<u8>>, start: usize, end: usize) -> Self {
        Self {
            buf: Arc::clone(buf),
            start,
            end,
        }
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        &self.buf[self.start..self.end]
    }
}

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

/// Escreve um quadro (sem `flush`).
pub(crate) fn write_frame(w: &mut impl Write, header: &Header, data: &[u8]) -> io::Result<()> {
    let json = serde_json::to_vec(header).map_err(io::Error::other)?;
    if json.len() > MAX_HEADER {
        return Err(invalid("cabeçalho do quadro grande demais"));
    }
    if data.len() > MAX_DATA {
        return Err(invalid(format!(
            "dados do quadro grandes demais ({} bytes; máximo {MAX_DATA})",
            data.len()
        )));
    }
    w.write_all(&(json.len() as u32).to_be_bytes())?;
    w.write_all(&json)?;
    w.write_all(&(data.len() as u32).to_be_bytes())?;
    w.write_all(data)
}

/// Lê um quadro inteiro.
pub(crate) fn read_frame(r: &mut impl Read) -> io::Result<(Header, Vec<u8>)> {
    let mut n4 = [0u8; 4];
    r.read_exact(&mut n4)?;
    let n = u32::from_be_bytes(n4) as usize;
    if n > MAX_HEADER {
        return Err(invalid("cabeçalho do quadro grande demais"));
    }
    let mut json = vec![0u8; n];
    r.read_exact(&mut json)?;
    let header: Header =
        serde_json::from_slice(&json).map_err(|e| invalid(format!("quadro inválido: {e}")))?;
    r.read_exact(&mut n4)?;
    let m = u32::from_be_bytes(n4) as usize;
    if m > MAX_DATA {
        return Err(invalid("dados do quadro grandes demais"));
    }
    let mut data = vec![0u8; m];
    r.read_exact(&mut data)?;
    Ok((header, data))
}

/// Lê o resumo SHA-256 em hexadecimal (64 caracteres).
pub(crate) fn parse_sha256(hex: &str) -> Option<Sha256Digest> {
    let bytes = hex.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, pair) in bytes.chunks(2).enumerate() {
        let s = std::str::from_utf8(pair).ok()?;
        out[i] = u8::from_str_radix(s, 16).ok()?;
    }
    Some(Sha256Digest(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quadro_vai_e_volta() {
        let h = Header::Dados {
            seq: 7,
            conteudo: Conteudo::ArquivoBloco {
                arquivo: "f1/t1".into(),
                indice: 3,
            },
        };
        let mut buf = Vec::new();
        write_frame(&mut buf, &h, b"abc").unwrap();
        let (h2, d) = read_frame(&mut buf.as_slice()).unwrap();
        assert_eq!(h2, h);
        assert_eq!(d, b"abc");
        let json = String::from_utf8(buf[4..buf.len() - 7].to_vec()).unwrap();
        assert_eq!(
            json,
            r#"{"tipo":"dados","seq":7,"conteudo":{"tipo":"arquivo_bloco","arquivo":"f1/t1","indice":3}}"#
        );
    }

    #[test]
    fn quadro_com_cabecalho_gigante_e_recusado() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&(MAX_HEADER as u32 + 1).to_be_bytes());
        assert!(read_frame(&mut buf.as_slice()).is_err());
    }

    #[test]
    fn sha256_hex_vai_e_volta() {
        let d = Sha256Digest::of(b"take");
        assert_eq!(parse_sha256(&d.to_hex()), Some(d));
        assert_eq!(parse_sha256("zz"), None);
    }
}
