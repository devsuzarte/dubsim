//! Leitura e gravação de WAV (crate `hound`). Entrada estéreo é somada em mono.

use std::path::Path;

/// Lê um WAV PCM (8/16/24/32 bits inteiros ou 32 bits float) e devolve (amostras mono, taxa).
pub fn ler_mono(caminho: &Path) -> Result<(Vec<f32>, u32), String> {
    let mut r = hound::WavReader::open(caminho)
        .map_err(|e| format!("não abriu {}: {e}", caminho.display()))?;
    let spec = r.spec();
    let canais = spec.channels.max(1) as usize;
    let intercaladas: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r
            .samples::<f32>()
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?,
        hound::SampleFormat::Int => {
            let escala = 1.0 / (1i64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>()
                .map(|s| s.map(|v| v as f32 * escala))
                .collect::<Result<_, _>>()
                .map_err(|e| e.to_string())?
        }
    };
    let mono = intercaladas
        .chunks(canais)
        .map(|q| q.iter().sum::<f32>() / canais as f32)
        .collect();
    Ok((mono, spec.sample_rate))
}

/// Grava WAV mono PCM 24 bits (compatível com qualquer reprodutor), com limitação a ±1.
pub fn gravar_mono_24(caminho: &Path, amostras: &[f32], taxa: u32) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: taxa,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(caminho, spec)
        .map_err(|e| format!("não criou {}: {e}", caminho.display()))?;
    let max = ((1 << 23) - 1) as f32;
    for &s in amostras {
        w.write_sample((s.clamp(-1.0, 1.0) * max).round() as i32)
            .map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}
