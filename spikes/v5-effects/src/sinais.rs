//! Sinais sintéticos para testes e carga, e medidor de frequência por DFT de alta
//! resolução (independente do YIN), usado para conferir o autotune.

use std::f64::consts::PI;

/// Gerador pseudoaleatório xorshift64 (determinístico).
pub struct Ruido(u64);

impl Ruido {
    pub fn novo(semente: u64) -> Self {
        Self(semente | 1)
    }
    /// Valor uniforme em [-1, 1).
    pub fn proximo(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }
}

/// Senoide de frequência constante.
pub fn senoide(freq: f64, taxa: f32, segundos: f64, amplitude: f32) -> Vec<f32> {
    let n = (segundos * taxa as f64) as usize;
    (0..n)
        .map(|i| (amplitude as f64 * (2.0 * PI * freq * i as f64 / taxa as f64).sin()) as f32)
        .collect()
}

/// Tom harmônico (6 harmônicos com amplitude 1/k), mais parecido com voz que a senoide.
pub fn tom_harmonico(freq: f64, taxa: f32, segundos: f64, amplitude: f32) -> Vec<f32> {
    let n = (segundos * taxa as f64) as usize;
    let norma: f64 = (1..=6).map(|k| 1.0 / k as f64).sum();
    (0..n)
        .map(|i| {
            let t = i as f64 / taxa as f64;
            let v: f64 = (1..=6)
                .map(|k| (2.0 * PI * freq * k as f64 * t).sin() / k as f64)
                .sum();
            (amplitude as f64 * v / norma) as f32
        })
        .collect()
}

/// "Voz" sintética para carga e comparação: frases com glissando, vibrato, envelope,
/// trechos de ruído (consoantes) e silêncios. Determinística pela semente.
pub fn voz_sintetica(taxa: f32, segundos: f64, semente: u64) -> Vec<f32> {
    let n = (segundos * taxa as f64) as usize;
    let mut ruido = Ruido::novo(semente);
    let mut saida = Vec::with_capacity(n);
    let mut fase = 0.0f64;
    let base = 110.0 + (semente % 7) as f64 * 25.0;
    for i in 0..n {
        let t = i as f64 / taxa as f64;
        let ciclo = t % 2.0; // frases de 2 s
        let r = ruido.proximo() as f64;
        let v = if ciclo < 1.4 {
            // trecho vozeado: glissando de 3 semitons + vibrato de 5,5 Hz, ±40 cents
            let glis = 2f64.powf((ciclo / 1.4 * 3.0) / 12.0);
            let vib = 2f64.powf(0.4 * (2.0 * PI * 5.5 * t).sin() / 12.0);
            let f = base * glis * vib;
            fase += 2.0 * PI * f / taxa as f64;
            if fase > 2.0 * PI {
                fase -= 2.0 * PI;
            }
            let env = (ciclo / 0.05).min(1.0) * ((1.4 - ciclo) / 0.1).min(1.0);
            let h: f64 = (1..=8).map(|k| (fase * k as f64).sin() / k as f64).sum();
            env * (0.35 * h + 0.01 * r)
        } else if ciclo < 1.55 {
            0.15 * r // "consoante" ruidosa
        } else {
            0.0005 * r // quase silêncio
        };
        saida.push(v as f32);
    }
    saida
}

/// Amplitude (módulo) da DFT de `x` com janela de Hann na frequência `f` (Goertzel).
fn magnitude(x: &[f32], janela: &[f64], f: f64, taxa: f64) -> f64 {
    let w = 2.0 * PI * f / taxa;
    let coef = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for (&v, &h) in x.iter().zip(janela) {
        let s0 = v as f64 * h + coef * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - coef * s1 * s2).max(0.0).sqrt()
}

/// Mede a frequência do pico espectral perto de `f_aprox` (±`faixa_cents`), com
/// varredura grossa de 1 cent e refinamento de 0,01 cent. Independente do YIN.
pub fn medir_frequencia(x: &[f32], taxa: f32, f_aprox: f64, faixa_cents: f64) -> f64 {
    let taxa = taxa as f64;
    let n = x.len();
    let janela: Vec<f64> = (0..n)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / (n - 1) as f64).cos())
        .collect();
    let freq = |c: f64| f_aprox * 2f64.powf(c / 1200.0);
    let mut melhor = (0.0, f64::MIN);
    let mut c = -faixa_cents;
    while c <= faixa_cents {
        let m = magnitude(x, &janela, freq(c), taxa);
        if m > melhor.1 {
            melhor = (c, m);
        }
        c += 1.0;
    }
    let centro = melhor.0;
    let mut c = centro - 1.5;
    while c <= centro + 1.5 {
        let m = magnitude(x, &janela, freq(c), taxa);
        if m > melhor.1 {
            melhor = (c, m);
        }
        c += 0.01;
    }
    freq(melhor.0)
}

/// Distância em cents entre duas frequências (a em relação a b).
pub fn cents_entre(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}
