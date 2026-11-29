//! Sinal de teste (chirp) e detecção do início do impulso por correlação cruzada.
//!
//! Puro: sem áudio real, testável no Linux com sinais sintéticos.

use std::f32::consts::PI;

/// Duração do chirp de teste.
pub const CHIRP_MS: f32 = 20.0;
/// Faixa de frequências do chirp (Hz).
pub const CHIRP_F0: f32 = 1_000.0;
pub const CHIRP_F1: f32 = 8_000.0;
/// Razão mínima entre o pico da correlação e o RMS da correlação para aceitar a detecção.
pub const RAZAO_MINIMA: f32 = 8.0;
/// Primeira chegada: o primeiro pico com pelo menos esta fração do maior pico (rejeita ecos).
pub const FRACAO_PRIMEIRA_CHEGADA: f32 = 0.5;

/// Chirp linear com janela de Hann, amplitude de pico `amplitude`, na taxa `taxa_hz`.
pub fn chirp(taxa_hz: u32, amplitude: f32) -> Vec<f32> {
    let n = ((CHIRP_MS / 1000.0) * taxa_hz as f32).round() as usize;
    let dur = n as f32 / taxa_hz as f32;
    let k = (CHIRP_F1 - CHIRP_F0) / dur;
    (0..n)
        .map(|i| {
            let t = i as f32 / taxa_hz as f32;
            let janela = 0.5 - 0.5 * (2.0 * PI * i as f32 / (n as f32 - 1.0)).cos();
            amplitude * janela * (2.0 * PI * (CHIRP_F0 * t + 0.5 * k * t * t)).sin()
        })
        .collect()
}

/// Resultado da detecção.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deteccao {
    /// Índice da amostra (no sinal capturado) onde o impulso começa.
    pub indice: usize,
    /// Pico da correlação dividido pelo RMS da correlação (confiança).
    pub razao: f32,
}

/// Procura `modelo` em `sinal`. Devolve o início da primeira chegada, ou `None` se o
/// pico não se destaca do ruído (`razao < RAZAO_MINIMA`).
pub fn detectar(sinal: &[f32], modelo: &[f32]) -> Option<Deteccao> {
    if modelo.is_empty() || sinal.len() < modelo.len() {
        return None;
    }
    let energia_modelo: f32 = modelo.iter().map(|x| x * x).sum::<f32>().sqrt();
    let n = sinal.len() - modelo.len() + 1;
    let mut corr = Vec::with_capacity(n);
    for desloc in 0..n {
        let janela = &sinal[desloc..desloc + modelo.len()];
        let produto: f32 = janela.iter().zip(modelo).map(|(a, b)| a * b).sum();
        corr.push((produto / energia_modelo).abs());
    }
    let (i_max, &pico) = corr.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
    let rms = (corr.iter().map(|c| c * c).sum::<f32>() / corr.len() as f32).sqrt();
    if rms <= f32::EPSILON || pico / rms < RAZAO_MINIMA {
        return None;
    }
    // Primeira chegada: primeiro ponto acima de uma fração do maior pico e, a partir
    // dele, o maior valor dentro de 1 ms (a correlação oscila na frequência do chirp;
    // ecos chegam depois dessa janela).
    let limiar = pico * FRACAO_PRIMEIRA_CHEGADA;
    let janela = (modelo.len() / 20).max(1);
    let primeiro = corr.iter().position(|&c| c >= limiar).unwrap_or(i_max);
    let fim = (primeiro + janela).min(corr.len());
    let indice = (primeiro..fim)
        .max_by(|&a, &b| corr[a].total_cmp(&corr[b]))
        .unwrap_or(i_max);
    Some(Deteccao {
        indice,
        razao: pico / rms,
    })
}

/// Converte amostras em milissegundos.
#[cfg(test)]
fn amostras_para_ms(amostras: f64, taxa_hz: u32) -> f64 {
    amostras * 1000.0 / taxa_hz as f64
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Gerador pseudoaleatório determinístico (xorshift) para ruído de teste.
    struct Rng(u64);
    impl Rng {
        fn prox(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
        }
    }

    fn captura_sintetica(
        taxa: u32,
        atraso: usize,
        ganho: f32,
        ruido: f32,
        total: usize,
    ) -> Vec<f32> {
        let modelo = chirp(taxa, 1.0);
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let mut s: Vec<f32> = (0..total).map(|_| ruido * rng.prox()).collect();
        for (i, v) in modelo.iter().enumerate() {
            if atraso + i < total {
                s[atraso + i] += ganho * v;
            }
        }
        s
    }

    #[test]
    fn rnf_aud_06_detecta_impulso_com_ruido_e_atraso_conhecido() {
        let taxa = 48_000;
        for &atraso in &[0usize, 1, 157, 4_321, 11_999] {
            let s = captura_sintetica(taxa, atraso, 0.2, 0.05, 13_000);
            let d = detectar(&s, &chirp(taxa, 1.0)).expect("deveria detectar");
            assert_eq!(d.indice, atraso, "atraso {atraso}");
            assert!(d.razao >= RAZAO_MINIMA);
        }
    }

    #[test]
    fn rnf_aud_06_detecta_com_ruido_forte_erro_menor_que_1_ms() {
        let taxa = 48_000;
        // relação sinal-ruído baixa: amplitude do chirp igual à do ruído
        let s = captura_sintetica(taxa, 7_500, 0.1, 0.1, 16_000);
        let d = detectar(&s, &chirp(taxa, 1.0)).expect("deveria detectar");
        let erro_ms = amostras_para_ms((d.indice as f64 - 7_500.0).abs(), taxa);
        assert!(erro_ms < 1.0, "erro {erro_ms} ms");
    }

    #[test]
    fn rnf_aud_06_sem_impulso_nao_detecta() {
        let taxa = 48_000;
        let s = captura_sintetica(taxa, 0, 0.0, 0.1, 12_000);
        assert_eq!(detectar(&s, &chirp(taxa, 1.0)), None);
        let silencio = vec![0.0f32; 12_000];
        assert_eq!(detectar(&silencio, &chirp(taxa, 1.0)), None);
    }

    #[test]
    fn rnf_aud_06_eco_mais_forte_nao_engana_primeira_chegada() {
        let taxa = 48_000;
        let mut s = captura_sintetica(taxa, 3_000, 0.15, 0.01, 12_000);
        // eco 30 ms depois, mais forte que o som direto (sala reverberante/alto-falante)
        for (i, v) in chirp(taxa, 1.0).iter().enumerate() {
            s[4_440 + i] += 0.25 * v;
        }
        let d = detectar(&s, &chirp(taxa, 1.0)).unwrap();
        assert_eq!(d.indice, 3_000);
    }

    #[test]
    fn rnf_aud_06_sinal_invertido_tambem_detecta() {
        // microfones com polaridade invertida
        let taxa = 48_000;
        let s: Vec<f32> = captura_sintetica(taxa, 2_100, 0.2, 0.02, 9_000)
            .into_iter()
            .map(|x| -x)
            .collect();
        assert_eq!(detectar(&s, &chirp(taxa, 1.0)).unwrap().indice, 2_100);
    }

    #[test]
    fn chirp_tem_20_ms_e_amplitude_limitada() {
        let c = chirp(48_000, 0.5);
        assert_eq!(c.len(), 960);
        assert!(c.iter().all(|x| x.abs() <= 0.5));
    }
}
