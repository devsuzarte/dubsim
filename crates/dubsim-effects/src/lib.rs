//! Efeitos de voz nativos do Simulador de Dublagem, promovidos do protótipo V5 (ADR-0010, ADR-0011 §7).
//!
//! - [`compressor`]: compressor feed-forward no domínio logarítmico.
//! - [`reverb`]: reverb tipo Schroeder/Freeverb (8 combs com passa-baixas + 4 all-pass).
//! - [`autotune`]: detecção de afinação YIN + correção por TD-PSOLA.
//! - [`cadeia`]: cadeia ordenada com bypass por efeito, descrita por tipo + parâmetros + estado.
//! - [`render`]: render em blocos (simula o tempo real) e render offline do arquivo inteiro.
//!
//! Regra central para C14 / RNF-FX-11: todo efeito processa amostra a amostra e toma
//! todas as decisões (análises, marcas de grão) em função do índice global da amostra,
//! nunca do tamanho do bloco. Assim o mesmo código dá o mesmo resultado em qualquer
//! divisão em blocos.

pub mod autotune;
pub mod cadeia;
pub mod compressor;
pub mod render;
pub mod reverb;
pub mod sinais;
pub mod wav;
pub mod yin;

pub use cadeia::{Cadeia, CadeiaConfig, CadeiaPorCanal, EfeitoConfig, TipoEfeito};

/// Processador de áudio mono em blocos, no lugar (in-place).
pub trait Processador: Send {
    /// Processa `buf` no lugar. Pode ser chamado com qualquer tamanho de bloco.
    fn processar(&mut self, buf: &mut [f32]);
    /// Latência introduzida, em amostras (a saída está atrasada em relação à entrada).
    fn latencia(&self) -> usize {
        0
    }
    /// Amostras de cauda após o fim da entrada (por exemplo, reverberação).
    fn cauda(&self) -> usize {
        0
    }
}

/// Converte decibéis em ganho linear.
#[inline]
pub fn db_para_ganho(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Converte ganho linear em decibéis (com piso de -240 dB).
#[inline]
pub fn ganho_para_db(g: f32) -> f32 {
    20.0 * g.abs().max(1e-12).log10()
}
