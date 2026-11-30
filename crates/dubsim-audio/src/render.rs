//! Execução do plano de mixagem (contratos-mvp §3.3) e forma de onda.
//!
//! Para cada [`MixItem`], na ordem: amostra da fonte → ganho (`gain_db`) → transição de
//! [`TRANSICAO_MS`] nas duas bordas do item (RF-EDT-06) → efeitos (`effects`, na ordem,
//! uma instância da cadeia por canal) → silêncio nos `mute_ranges` (com rampa de
//! [`TRANSICAO_MS`] fora do trecho, que fica totalmente mudo) → soma na saída estéreo.
//!
//! Tempo: o quadro da timeline correspondente a `ms` é `ms * taxa / 1000` (inteiro). Toda
//! amostra da saída depende só do seu quadro absoluto, por isso renderizar em partes
//! (`[a, b)` + `[b, c)`) dá exatamente o mesmo que renderizar `[a, c)` de uma vez.
//!
//! Efeitos com estado (RNF-FX-11): o processamento de um item com efeitos ativos começa
//! **sempre no início do item**, qualquer que seja `from_ms`, e cobre até o trecho pedido.
//! Como os efeitos da V5 não dependem do tamanho do bloco, o resultado de cada amostra é
//! igual ao do render do item inteiro (prévia = exportação). A saída já desconta a latência
//! da cadeia e inclui a cauda (por exemplo, do reverb) depois do fim do item. Custo: render
//! de um trecho do fim de um item longo com efeitos processa o item desde o começo.
//!
//! A saída não é limitada a ±1,0 (a limitação acontece na escrita do WAV e no motor).

use std::sync::Arc;

use dubsim_domain::Ms;
use dubsim_effects::{db_para_ganho, CadeiaPorCanal};
use dubsim_project::{MixItem, MixPlan};

use crate::loader::SourceLoader;
use crate::reamostragem::reamostrar;
use crate::{Audio, AudioError};

/// Duração das transições nas bordas dos itens e dos trechos mudos (RF-EDT-06).
pub const TRANSICAO_MS: f64 = 5.0;

/// Quadro da timeline que corresponde a `ms`.
#[inline]
pub fn ms_para_quadro(ms: Ms, taxa: u32) -> u64 {
    ms * taxa as u64 / 1000
}

/// Renderiza `[from_ms, to_ms)` do plano em estéreo intercalado na `sample_rate` dada.
pub fn render(
    plan: &MixPlan,
    loader: &dyn SourceLoader,
    from_ms: Ms,
    to_ms: Ms,
    sample_rate: u32,
) -> Result<Vec<f32>, AudioError> {
    if to_ms <= from_ms || sample_rate == 0 {
        return Ok(Vec::new());
    }
    let ini = ms_para_quadro(from_ms, sample_rate);
    let fim = ms_para_quadro(to_ms, sample_rate);
    let mut out = vec![0.0f32; (fim - ini) as usize * 2];
    let transicao = ((sample_rate as f64 * TRANSICAO_MS / 1000.0).round() as u64).max(1);
    for item in &plan.items {
        render_item(item, loader, ini, fim, sample_rate, transicao, &mut out)?;
    }
    Ok(out)
}

/// Ganho das transições de entrada e saída de um item com `len` quadros, no quadro `k`.
#[inline]
fn ganho_borda(k: u64, len: u64, transicao: u64) -> f32 {
    let t = transicao as f32;
    let a = (k as f32 + 0.5) / t;
    let b = (len - k) as f32 - 0.5;
    a.min(b / t).clamp(0.0, 1.0)
}

/// Trechos mudos convertidos em quadros.
struct Mudos {
    trechos: Vec<(u64, u64)>,
    rampa: u64,
}

impl Mudos {
    fn novo(item: &MixItem, taxa: u32, rampa: u64) -> Self {
        Self {
            trechos: item
                .mute_ranges
                .iter()
                .filter(|(a, b)| b > a)
                .map(|&(a, b)| (ms_para_quadro(a, taxa), ms_para_quadro(b, taxa)))
                .collect(),
            rampa,
        }
    }

    /// Ganho no quadro `t` da timeline: 0 dentro do trecho; rampa linear fora dele.
    #[inline]
    fn ganho(&self, t: u64) -> f32 {
        let mut g = 1.0f32;
        for &(a, b) in &self.trechos {
            let v = if t >= a && t < b {
                0.0
            } else if t < a && a - t <= self.rampa {
                (a - t) as f32 / (self.rampa + 1) as f32
            } else if t >= b && t - b < self.rampa {
                (t - b + 1) as f32 / (self.rampa + 1) as f32
            } else {
                1.0
            };
            g = g.min(v);
        }
        g
    }
}

/// Amostra do quadro `q`, canal `c` (0 ou 1) da fonte; mono vale para os dois canais.
#[inline]
fn amostra(a: &Audio, q: u64, c: usize) -> f32 {
    let n = a.channels.max(1) as usize;
    let q = q as usize;
    if q >= a.frames() {
        return 0.0;
    }
    a.samples[q * n + c.min(n - 1)]
}

fn render_item(
    item: &MixItem,
    loader: &dyn SourceLoader,
    ini: u64,
    fim: u64,
    taxa: u32,
    transicao: u64,
    out: &mut [f32],
) -> Result<(), AudioError> {
    let i0 = ms_para_quadro(item.start_ms, taxa);
    let len = ms_para_quadro(item.start_ms + item.duration_ms, taxa) - i0;
    if len == 0 {
        return Ok(());
    }
    let ativos: Vec<_> = item
        .effects
        .iter()
        .filter(|c| c.tem_efeito_ativo())
        .collect();
    // Sem efeitos: o item ocupa [i0, i0 + len). Com efeitos: mais a cauda.
    let mut cadeias: Vec<CadeiaPorCanal> = ativos
        .iter()
        .map(|c| CadeiaPorCanal::nova(c, taxa as f32, 1))
        .collect();
    let lat: u64 = cadeias.iter().map(|c| c.latencia() as u64).sum();
    let cauda: u64 = cadeias.iter().map(|c| c.cauda() as u64).sum();
    let a = ini.max(i0);
    let b = fim.min(i0 + len + cauda);
    if a >= b {
        return Ok(());
    }
    let mut fonte = loader.load(&item.source)?;
    if fonte.sample_rate != taxa {
        fonte = Arc::new(reamostrar(&fonte, taxa));
    }
    let src0 = ms_para_quadro(item.source_in_ms, taxa);
    let ganho = db_para_ganho(item.gain_db);
    let mudos = Mudos::novo(item, taxa, transicao);
    let entrada = |k: u64, c: usize| -> f32 {
        if k >= len {
            return 0.0;
        }
        ganho * ganho_borda(k, len, transicao) * amostra(&fonte, src0 + k, c)
    };
    let canais_fonte = if fonte.channels == 1 { 1 } else { 2 };

    if cadeias.is_empty() {
        for t in a..b {
            let k = t - i0;
            let m = mudos.ganho(t);
            let o = (t - ini) as usize * 2;
            let l = entrada(k, 0);
            let r = if canais_fonte == 1 { l } else { entrada(k, 1) };
            out[o] += l * m;
            out[o + 1] += r * m;
        }
        return Ok(());
    }

    // Com efeitos: processa do início do item até o fim do trecho pedido (+ latência).
    let necessario = (b - i0 + lat) as usize;
    for c in 0..canais_fonte {
        if c > 0 {
            // instância nova da cadeia para o outro canal (estado independente)
            cadeias = ativos
                .iter()
                .map(|cfg| CadeiaPorCanal::nova(cfg, taxa as f32, 1))
                .collect();
        }
        let mut buf: Vec<f32> = (0..necessario as u64).map(|k| entrada(k, c)).collect();
        for cad in cadeias.iter_mut() {
            cad.processar_canal(0, &mut buf);
        }
        for t in a..b {
            let y = buf[(t - i0 + lat) as usize] * mudos.ganho(t);
            let o = (t - ini) as usize * 2;
            if canais_fonte == 1 {
                out[o] += y;
                out[o + 1] += y;
            } else {
                out[o + c] += y;
            }
        }
    }
    Ok(())
}

/// Picos (0 a 1) em `points` faixas iguais do áudio, para desenhar a forma de onda.
pub fn peaks(audio: &Audio, points: usize) -> Vec<f32> {
    let quadros = audio.frames();
    let n = audio.channels.max(1) as usize;
    if points == 0 {
        return Vec::new();
    }
    (0..points)
        .map(|i| {
            let a = i * quadros / points;
            let b = ((i + 1) * quadros / points).max(a + 1).min(quadros);
            if a >= b {
                return 0.0;
            }
            audio.samples[a * n..b * n]
                .iter()
                .fold(0.0f32, |m, &x| m.max(x.abs()))
                .min(1.0)
        })
        .collect()
}
