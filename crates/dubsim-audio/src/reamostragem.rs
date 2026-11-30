//! Reamostragem linear.
//!
//! Decisão do MVP: o projeto trabalha a 48 kHz (RF-PRJ-04). O áudio do MP4 já chega a
//! 48 kHz (o `dubsim-media` extrai assim), então a reamostragem só acontece com WAV
//! externos em outra taxa e com microfones que o sistema não abre a 48 kHz. Para isso a
//! interpolação linear basta; ela atenua um pouco os agudos e pode gerar algum
//! rebatimento (aliasing) acima de ~16 kHz ao reduzir a taxa. Um reamostrador de
//! qualidade (sinc com janela) fica para depois do MVP **\[Avaliação\]**.

use crate::Audio;

/// Reamostra o áudio inteiro (todos os canais) para `taxa`.
/// O número de quadros resultante é `quadros * taxa / taxa_original` (arredondado para baixo).
pub fn reamostrar(a: &Audio, taxa: u32) -> Audio {
    if a.sample_rate == taxa || a.frames() == 0 || a.sample_rate == 0 {
        return Audio {
            sample_rate: taxa,
            channels: a.channels,
            samples: a.samples.clone(),
        };
    }
    let n = a.channels.max(1) as usize;
    let quadros_in = a.frames();
    let quadros = (quadros_in as u64 * taxa as u64 / a.sample_rate as u64) as usize;
    let passo = a.sample_rate as f64 / taxa as f64;
    let mut out = Vec::with_capacity(quadros * n);
    for q in 0..quadros {
        let pos = q as f64 * passo;
        let i = (pos.floor() as usize).min(quadros_in - 1);
        let f = (pos - i as f64) as f32;
        let j = (i + 1).min(quadros_in - 1);
        for c in 0..n {
            let x0 = a.samples[i * n + c];
            let x1 = a.samples[j * n + c];
            out.push(x0 + (x1 - x0) * f);
        }
    }
    Audio {
        sample_rate: taxa,
        channels: a.channels,
        samples: out,
    }
}

/// Reamostrador linear mono em fluxo (blocos de qualquer tamanho), para a gravação.
#[derive(Debug, Clone)]
pub struct Reamostrador {
    passo: f64,
    /// Posição (em amostras de entrada) da próxima saída, relativa ao início do bloco
    /// atual; −1 refere-se à última amostra do bloco anterior.
    t: f64,
    anterior: f32,
    direto: bool,
}

impl Reamostrador {
    pub fn novo(de: u32, para: u32) -> Self {
        Self {
            passo: de as f64 / para.max(1) as f64,
            t: 0.0,
            anterior: 0.0,
            direto: de == para,
        }
    }

    /// Reamostra `entrada` e acrescenta o resultado em `saida`.
    pub fn processar(&mut self, entrada: &[f32], saida: &mut Vec<f32>) {
        if self.direto {
            saida.extend_from_slice(entrada);
            return;
        }
        let n = entrada.len();
        if n == 0 {
            return;
        }
        let limite = n as f64 - 1.0;
        while self.t < limite {
            let i = self.t.floor();
            let f = (self.t - i) as f32;
            let i = i as isize;
            let a = if i < 0 {
                self.anterior
            } else {
                entrada[i as usize]
            };
            let b = entrada[(i + 1) as usize];
            saida.push(a + (b - a) * f);
            self.t += self.passo;
        }
        self.t -= n as f64;
        self.anterior = entrada[n - 1];
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn rf_prj_04_reamostragem_44k1_para_48k_preserva_duracao() {
        let a = Audio {
            sample_rate: 44_100,
            channels: 2,
            samples: vec![0.0; 44_100 * 2],
        };
        let r = reamostrar(&a, 48_000);
        assert_eq!(r.frames(), 48_000);
        assert_eq!(r.sample_rate, 48_000);
    }

    #[test]
    fn reamostrador_em_fluxo_igual_ao_lote_e_independente_dos_blocos() {
        let x: Vec<f32> = (0..4410).map(|i| (i as f32 * 0.01).sin()).collect();
        let lote = reamostrar(
            &Audio {
                sample_rate: 44_100,
                channels: 1,
                samples: x.clone(),
            },
            48_000,
        );
        for bloco in [1usize, 7, 128, 4410] {
            let mut r = Reamostrador::novo(44_100, 48_000);
            let mut y = Vec::new();
            for b in x.chunks(bloco) {
                r.processar(b, &mut y);
            }
            // o fluxo não extrapola além da última amostra; compara a parte comum
            let n = y.len().min(lote.samples.len());
            assert!(n + 2 >= lote.samples.len(), "bloco {bloco}: {n}");
            for (i, (a, b)) in y.iter().zip(&lote.samples).take(n).enumerate() {
                assert!((a - b).abs() < 1e-5, "bloco {bloco} i {i}");
            }
        }
    }

    #[test]
    fn reamostrador_direto_quando_taxas_iguais() {
        let mut r = Reamostrador::novo(48_000, 48_000);
        let mut y = Vec::new();
        r.processar(&[0.1, 0.2], &mut y);
        assert_eq!(y, vec![0.1, 0.2]);
    }
}
