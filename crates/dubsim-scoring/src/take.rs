//! Nota de um take por análise de sinal (RF-SCO-01, RF-SCO-02, ADR-0008).
//!
//! Etapas, todas determinísticas (mesma entrada e mesmas regras dão a mesma
//! saída, bit a bit):
//!
//! 1. Energia RMS em janelas de `voice.frame_ms` (20 ms na v1), em dBFS.
//! 2. Ruído de fundo = percentil `voice.noise_percentile` das energias,
//!    limitado a `voice.noise_ceiling_dbfs`. Limiar de voz = o maior entre
//!    `ruído + margin_db` e `absolute_floor_dbfs`.
//! 3. Pausas curtas entre trechos de voz são preenchidas e trechos muito
//!    curtos (estalos) são descartados.
//! 4. Só contam os trechos de voz que tocam a faixa de busca
//!    `[início da fala - sync.zero_at_ms, fim da fala + sync.zero_at_ms]`.
//! 5. Sincronia: desvio do início e do fim da voz contra a janela da fala.
//!    Até `tolerance_ms` vale 100; cai linearmente até 0 em `zero_at_ms`.
//! 6. Cobertura: fração da janela da fala com voz; `coverage.full_at` já vale
//!    100.
//! 7. Técnica: média entre saturação (amostras com |x| >= `clip_threshold`
//!    na voz) e nível (RMS da voz dentro da faixa adequada).

use serde::{Deserialize, Serialize};

use crate::rules::Rules;

/// Dica quando nenhum trecho de voz é encontrado.
pub const HINT_NO_VOICE: &str = "Nenhuma fala detectada";

/// Dica quando todos os componentes estão excelentes.
pub const HINT_EXCELLENT: &str = "Ótimo take: sincronia, cobertura e técnica em dia";

/// Janela da fala dentro do arquivo do take, em ms contados a partir do
/// início do arquivo (o take normalmente começa no pré-roll, então
/// `line_start_ms` costuma ser cerca de 3000).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeWindow {
    /// Início da fala, relativo ao início do arquivo.
    pub line_start_ms: i64,
    /// Fim da fala, relativo ao início do arquivo.
    pub line_end_ms: i64,
}

/// Nota de um take (CONTRATO, `docs/dev/contratos-mvp.md` §3.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeScore {
    /// Nota final, 0 a 100.
    pub total: u8,
    /// Sincronia, 0 a 100.
    pub sync: u8,
    /// Cobertura, 0 a 100.
    pub coverage: u8,
    /// Qualidade técnica, 0 a 100.
    pub technical: u8,
    /// Dica principal em português, derivada do componente mais fraco.
    pub hint: String,
    /// Versão das regras usadas (RF-SCO-04).
    pub rules_version: u32,
    /// Falso quando nenhum trecho de voz foi encontrado.
    pub voice_detected: bool,
}

/// Valores medidos no take, para explicar a nota (RF-SCO-02).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct TakeMeasurements {
    /// Início da voz menos início da fala (ms); positivo = entrada atrasada.
    pub start_offset_ms: Option<i64>,
    /// Fim da voz menos fim da fala (ms); positivo = final atrasado.
    pub end_offset_ms: Option<i64>,
    /// Fração (0 a 1) da janela da fala com voz.
    pub coverage_fraction: f64,
    /// Fração (0 a 1) das amostras de voz saturadas.
    pub clip_fraction: f64,
    /// Nível RMS da voz em dBFS (`None` sem voz).
    pub voice_rms_dbfs: Option<f64>,
    /// Ruído de fundo medido, em dBFS.
    pub noise_dbfs: f64,
    /// Limiar de voz usado, em dBFS.
    pub threshold_dbfs: f64,
}

/// Nota e medidas de um take.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TakeAnalysis {
    /// Nota (o que é guardado no projeto).
    pub score: TakeScore,
    /// Medidas que explicam a nota.
    pub measurements: TakeMeasurements,
}

/// Pontua um take mono (amostras em -1..1). Determinística (RF-SCO-01).
pub fn score_take(mono: &[f32], sample_rate: u32, w: TakeWindow, rules: &Rules) -> TakeScore {
    analyze_take(mono, sample_rate, w, rules).score
}

/// Energia muito baixa (silêncio digital) vira este valor em dBFS.
const SILENCE_DBFS: f64 = -120.0;

fn to_dbfs(mean_square: f64) -> f64 {
    if mean_square <= 1e-12 {
        SILENCE_DBFS
    } else {
        (10.0 * mean_square.log10()).max(SILENCE_DBFS)
    }
}

fn clamp_score(x: f64) -> u8 {
    if x.is_nan() {
        return 0;
    }
    x.round().clamp(0.0, 100.0) as u8
}

/// Formata segundos com vírgula decimal: 0,4 / 1,2 / 0,05.
fn seconds_pt(ms: i64) -> String {
    let s = ms.unsigned_abs() as f64 / 1000.0;
    let text = if s < 0.1 {
        format!("{s:.2}")
    } else {
        format!("{s:.1}")
    };
    text.replace('.', ",")
}

fn decimal_pt(x: f64, decimals: usize) -> String {
    format!("{x:.decimals$}").replace('.', ",")
}

/// Pontua e devolve também as medidas. Determinística (RF-SCO-01).
pub fn analyze_take(mono: &[f32], sample_rate: u32, w: TakeWindow, rules: &Rules) -> TakeAnalysis {
    let no_voice = |m: TakeMeasurements| TakeAnalysis {
        score: TakeScore {
            total: 0,
            sync: 0,
            coverage: 0,
            technical: 0,
            hint: HINT_NO_VOICE.into(),
            rules_version: rules.version,
            voice_detected: false,
        },
        measurements: m,
    };
    if sample_rate == 0 || mono.is_empty() {
        return no_voice(TakeMeasurements {
            noise_dbfs: SILENCE_DBFS,
            threshold_dbfs: rules.voice.absolute_floor_dbfs,
            ..Default::default()
        });
    }

    let v = &rules.voice;
    // 1. Energia por janela.
    let frame_len =
        ((u64::from(sample_rate) * u64::from(v.frame_ms.max(1))) / 1000).max(1) as usize;
    let frame_ms = frame_len as f64 * 1000.0 / f64::from(sample_rate);
    let energies: Vec<f64> = mono
        .chunks(frame_len)
        .map(|c| {
            let sum: f64 = c.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
            to_dbfs(sum / c.len() as f64)
        })
        .collect();
    let n = energies.len();

    // 2. Ruído e limiar.
    let mut sorted = energies.clone();
    sorted.sort_by(f64::total_cmp);
    let p = f64::from(v.noise_percentile.min(100)) / 100.0;
    let idx = ((n - 1) as f64 * p).floor() as usize;
    let noise = sorted[idx].min(v.noise_ceiling_dbfs);
    let threshold = (noise + v.margin_db).max(v.absolute_floor_dbfs);
    let mut voiced: Vec<bool> = energies.iter().map(|&e| e > threshold).collect();

    // 3. Preenche pausas curtas e descarta trechos curtos.
    let gap_frames = (f64::from(v.gap_fill_ms) / frame_ms).floor() as usize;
    let min_frames = (f64::from(v.min_voice_ms) / frame_ms).ceil() as usize;
    let mut runs = runs_of(&voiced);
    for pair in runs.windows(2) {
        let (prev, next) = (pair[0], pair[1]);
        if next.0 - prev.1 <= gap_frames {
            voiced[prev.1..next.0].iter_mut().for_each(|x| *x = true);
        }
    }
    runs = runs_of(&voiced);
    runs.retain(|r| r.1 - r.0 >= min_frames.max(1));

    // 4. Trechos que tocam a faixa de busca.
    let line_start = w.line_start_ms as f64;
    let line_end = w.line_end_ms as f64;
    let search_from = line_start - f64::from(rules.sync.zero_at_ms);
    let search_to = line_end + f64::from(rules.sync.zero_at_ms);
    let relevant: Vec<(usize, usize)> = runs
        .into_iter()
        .filter(|&(a, b)| (b as f64 * frame_ms) > search_from && (a as f64 * frame_ms) < search_to)
        .collect();

    let mut measurements = TakeMeasurements {
        noise_dbfs: noise,
        threshold_dbfs: threshold,
        ..Default::default()
    };
    let (Some(first), Some(last)) = (relevant.first(), relevant.last()) else {
        return no_voice(measurements);
    };

    // 5. Sincronia.
    let onset_ms = first.0 as f64 * frame_ms;
    let offset_ms =
        (last.1 as f64 * frame_ms).min(mono.len() as f64 * 1000.0 / f64::from(sample_rate));
    let start_dev = (onset_ms - line_start).round() as i64;
    let end_dev = (offset_ms - line_end).round() as i64;
    measurements.start_offset_ms = Some(start_dev);
    measurements.end_offset_ms = Some(end_dev);
    let s = &rules.sync;
    let edge = |dev: i64| -> f64 {
        let d = dev.unsigned_abs() as f64;
        let tol = f64::from(s.tolerance_ms);
        let zero = f64::from(s.zero_at_ms).max(tol + 1.0);
        if d <= tol {
            100.0
        } else {
            (100.0 * (1.0 - (d - tol) / (zero - tol))).max(0.0)
        }
    };
    let start_score = edge(start_dev);
    let end_score = edge(end_dev);
    let sw = f64::from(s.start_weight.min(100));
    let sync = clamp_score((sw * start_score + (100.0 - sw) * end_score) / 100.0);

    // 6. Cobertura.
    let window_len = line_end - line_start;
    let mut covered = 0.0;
    if window_len > 0.0 {
        for &(a, b) in &relevant {
            let from = (a as f64 * frame_ms).max(line_start);
            let to = (b as f64 * frame_ms).min(line_end);
            if to > from {
                covered += to - from;
            }
        }
    }
    let coverage_fraction = if window_len > 0.0 {
        (covered / window_len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    measurements.coverage_fraction = coverage_fraction;
    let full_at = rules.coverage.full_at.clamp(0.01, 1.0);
    let coverage = clamp_score(100.0 * (coverage_fraction / full_at).min(1.0));

    // 7. Técnica: saturação e nível, só nas amostras de voz.
    let t = &rules.technical;
    let mut voice_samples = 0usize;
    let mut clipped = 0usize;
    let mut sum_sq = 0.0f64;
    for &(a, b) in &relevant {
        let from = a * frame_len;
        let to = (b * frame_len).min(mono.len());
        for &x in &mono[from..to] {
            voice_samples += 1;
            if x.abs() >= t.clip_threshold {
                clipped += 1;
            }
            sum_sq += f64::from(x) * f64::from(x);
        }
    }
    let clip_fraction = if voice_samples > 0 {
        clipped as f64 / voice_samples as f64
    } else {
        0.0
    };
    let rms_db = to_dbfs(sum_sq / voice_samples.max(1) as f64);
    measurements.clip_fraction = clip_fraction;
    measurements.voice_rms_dbfs = Some(rms_db);
    let clip_score = (100.0 * (1.0 - clip_fraction / t.clip_fraction_zero.max(1e-9))).max(0.0);
    let fall = t.level_fall_db.max(1e-9);
    let level_score = if rms_db < t.level_min_dbfs {
        (100.0 * (1.0 - (t.level_min_dbfs - rms_db) / fall)).max(0.0)
    } else if rms_db > t.level_max_dbfs {
        (100.0 * (1.0 - (rms_db - t.level_max_dbfs) / fall)).max(0.0)
    } else {
        100.0
    };
    let technical = clamp_score((clip_score + level_score) / 2.0);

    // Nota final.
    let wts = &rules.weights;
    let total = clamp_score(
        (f64::from(wts.sync) * f64::from(sync)
            + f64::from(wts.coverage) * f64::from(coverage)
            + f64::from(wts.technical) * f64::from(technical))
            / 100.0,
    );

    // Dica principal: componente mais fraco (empate: sincronia, cobertura, técnica).
    let hint = if sync.min(coverage).min(technical) >= rules.excellent_min {
        HINT_EXCELLENT.to_string()
    } else if sync <= coverage && sync <= technical {
        if start_score <= end_score {
            let dir = if start_dev > 0 {
                "atrasada"
            } else {
                "adiantada"
            };
            format!("Entrada {} s {dir}", seconds_pt(start_dev))
        } else {
            let dir = if end_dev > 0 { "atrasado" } else { "adiantado" };
            format!("Final da fala {} s {dir}", seconds_pt(end_dev))
        }
    } else if coverage <= technical {
        format!(
            "Voz em só {}% da fala; mantenha a voz do início ao fim",
            decimal_pt(coverage_fraction * 100.0, 0)
        )
    } else if clip_score <= level_score {
        format!(
            "Saturação em {}% das amostras; afaste-se do microfone ou baixe o ganho",
            decimal_pt(clip_fraction * 100.0, 1)
        )
    } else if rms_db < t.level_min_dbfs {
        format!(
            "Volume baixo ({} dBFS); aproxime-se do microfone",
            decimal_pt(rms_db, 0)
        )
    } else {
        format!(
            "Volume alto ({} dBFS); afaste-se do microfone",
            decimal_pt(rms_db, 0)
        )
    };

    TakeAnalysis {
        score: TakeScore {
            total,
            sync,
            coverage,
            technical,
            hint,
            rules_version: rules.version,
            voice_detected: true,
        },
        measurements,
    }
}

/// Trechos contínuos de `true`, como pares `[início, fim)` de índices.
fn runs_of(flags: &[bool]) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut start = None;
    for (i, &f) in flags.iter().enumerate() {
        match (f, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                runs.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        runs.push((s, flags.len()));
    }
    runs
}

impl From<&TakeScore> for dubsim_project::StoredScore {
    fn from(s: &TakeScore) -> Self {
        let components = [
            ("sync".to_string(), s.sync),
            ("coverage".to_string(), s.coverage),
            ("technical".to_string(), s.technical),
        ]
        .into_iter()
        .collect();
        Self {
            total: s.total,
            rules_version: s.rules_version,
            components,
            hint: s.hint.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segundos_com_virgula() {
        assert_eq!(seconds_pt(400), "0,4");
        assert_eq!(seconds_pt(-1260), "1,3");
        assert_eq!(seconds_pt(50), "0,05");
    }

    #[test]
    fn trechos_continuos() {
        assert_eq!(
            runs_of(&[false, true, true, false, true]),
            vec![(1, 3), (4, 5)]
        );
        assert!(runs_of(&[false, false]).is_empty());
    }
}
