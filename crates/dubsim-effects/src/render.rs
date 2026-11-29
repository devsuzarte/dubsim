//! Render em blocos (simula a pré-visualização em tempo real) e render offline do
//! arquivo inteiro (simula a exportação), com a mesma cadeia (RNF-FX-11, C14).

use crate::cadeia::{Cadeia, CadeiaConfig};
use crate::Processador;

/// Renderiza `entrada` com a cadeia, entregando blocos com os tamanhos dados por
/// `proximo_bloco`. Acrescenta silêncio para a latência e a cauda e devolve a saída
/// já compensada pela latência, com `entrada.len() + cauda` amostras.
pub fn render_com_blocos(
    cfg: &CadeiaConfig,
    taxa: f32,
    entrada: &[f32],
    mut proximo_bloco: impl FnMut() -> usize,
) -> Vec<f32> {
    let mut cadeia = Cadeia::nova(cfg, taxa);
    let lat = cadeia.latencia();
    let cauda = cadeia.cauda();
    let total = entrada.len() + lat + cauda;
    let mut buf = Vec::with_capacity(total);
    buf.extend_from_slice(entrada);
    buf.resize(total, 0.0);
    let mut i = 0;
    while i < total {
        let n = proximo_bloco().max(1).min(total - i);
        cadeia.processar(&mut buf[i..i + n]);
        i += n;
    }
    buf.drain(..lat);
    buf
}

/// Pré-visualização: blocos de tamanho fixo (128, 256, 512…).
pub fn render_em_blocos(cfg: &CadeiaConfig, taxa: f32, entrada: &[f32], bloco: usize) -> Vec<f32> {
    render_com_blocos(cfg, taxa, entrada, || bloco)
}

/// Pré-visualização com blocos de tamanho variável (1 a `max`), como acontece quando o
/// driver muda o tamanho do buffer. Gerador pseudoaleatório determinístico.
pub fn render_blocos_variaveis(
    cfg: &CadeiaConfig,
    taxa: f32,
    entrada: &[f32],
    max: usize,
    semente: u64,
) -> Vec<f32> {
    let mut estado = semente | 1;
    render_com_blocos(cfg, taxa, entrada, || {
        estado ^= estado << 13;
        estado ^= estado >> 7;
        estado ^= estado << 17;
        (estado % max as u64) as usize + 1
    })
}

/// Exportação: o arquivo inteiro num único processamento.
pub fn render_offline(cfg: &CadeiaConfig, taxa: f32, entrada: &[f32]) -> Vec<f32> {
    render_com_blocos(cfg, taxa, entrada, || usize::MAX)
}

/// Nível da diferença entre `a` e a referência `b`, em dB relativos ao RMS de `b`
/// (20·log10(rms(a−b)/rms(b))). Retorna `f64::NEG_INFINITY` se idênticos.
pub fn diferenca_db(a: &[f32], b: &[f32]) -> f64 {
    assert_eq!(a.len(), b.len(), "sinais com tamanhos diferentes");
    let mut e_dif = 0.0f64;
    let mut e_ref = 0.0f64;
    for (&x, &y) in a.iter().zip(b) {
        let d = x as f64 - y as f64;
        e_dif += d * d;
        e_ref += (y as f64) * (y as f64);
    }
    if e_dif == 0.0 {
        return f64::NEG_INFINITY;
    }
    10.0 * (e_dif / e_ref.max(1e-30)).log10()
}

/// Maior diferença absoluta amostra a amostra, em dBFS.
pub fn pico_diferenca_dbfs(a: &[f32], b: &[f32]) -> f64 {
    let m = a
        .iter()
        .zip(b)
        .map(|(&x, &y)| (x as f64 - y as f64).abs())
        .fold(0.0, f64::max);
    if m == 0.0 {
        f64::NEG_INFINITY
    } else {
        20.0 * m.log10()
    }
}
