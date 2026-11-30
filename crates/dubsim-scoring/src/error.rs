//! Erros da pontuação e dos perfis, com mensagens em português prontas para a
//! interface.

use std::path::PathBuf;

use thiserror::Error;

/// Erro de [`ProfileStore`](crate::ProfileStore).
#[derive(Debug, Error)]
pub enum ScoringError {
    /// Falha de leitura ou escrita em disco.
    #[error("não foi possível acessar {caminho}: {origem}")]
    Io {
        /// Arquivo ou pasta envolvidos.
        caminho: PathBuf,
        /// Erro do sistema.
        #[source]
        origem: std::io::Error,
    },
    /// O arquivo de perfis não é um JSON válido.
    #[error("o arquivo de perfis {caminho} está corrompido: {origem}")]
    Json {
        /// Arquivo lido.
        caminho: PathBuf,
        /// Erro de leitura do JSON.
        #[source]
        origem: serde_json::Error,
    },
    /// O arquivo foi gravado por uma versão mais nova do aplicativo.
    #[error(
        "o arquivo de perfis é da versão {encontrada}, mais nova que a suportada ({suportada}); \
         atualize o aplicativo"
    )]
    VersaoFutura {
        /// Versão do arquivo.
        encontrada: u32,
        /// Versão que este código entende.
        suportada: u32,
    },
    /// Nenhum perfil com este identificador.
    #[error("perfil não encontrado: {0}")]
    PerfilInexistente(String),
    /// Nome vazio ou longo demais.
    #[error("nome de perfil inválido: use de 1 a {max} caracteres")]
    NomeInvalido {
        /// Tamanho máximo aceito.
        max: usize,
    },
}
