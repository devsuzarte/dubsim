//! Reverb mono de estrutura Schroeder/Freeverb: 8 filtros comb com passa-baixas na
//! realimentação, em paralelo, seguidos de 4 all-pass de Schroeder em série.
//!
//! Implementação própria a partir da descrição de J. O. Smith III, "Physical Audio
//! Signal Processing" (seções "Freeverb" e "Lowpass-Feedback Comb Filter"), usando as
//! constantes de afinação publicadas do Freeverb original de Jezar at Dreampoint
//! (código declarado de domínio público): atrasos dos combs 1116…1617 e dos all-pass
//! 556…225 amostras a 44,1 kHz (aqui reescalados para a taxa em uso), realimentação
//! f = tamanho·0,28 + 0,7, amortecimento d = amort.·0,4, coeficiente all-pass 0,5 e
//! ganho de entrada 0,015.

use serde::{Deserialize, Serialize};

use crate::Processador;

const COMBS_44K: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASS_44K: [usize; 4] = [556, 441, 341, 225];
const GANHO_FIXO: f32 = 0.015;
const ESCALA_WET: f32 = 3.0;
const ESCALA_AMORT: f32 = 0.4;
const ESCALA_SALA: f32 = 0.28;
const OFFSET_SALA: f32 = 0.7;
const G_ALLPASS: f32 = 0.5;

/// Parâmetros do reverb. Controles principais: tamanho, amortecimento e mistura.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReverbParams {
    /// Tamanho da sala (0 a 1).
    pub tamanho: f32,
    /// Amortecimento das altas (0 a 1).
    pub amortecimento: f32,
    /// Mistura seco/molhado (0 = só seco, 1 = só molhado).
    pub mistura: f32,
    /// Avançado: pré-atraso em ms (0 a 200).
    pub pre_atraso_ms: f32,
}

impl Default for ReverbParams {
    fn default() -> Self {
        Self {
            tamanho: 0.5,
            amortecimento: 0.5,
            mistura: 0.25,
            pre_atraso_ms: 10.0,
        }
    }
}

impl ReverbParams {
    /// Predefinições nomeadas (RF-FX-04).
    pub fn predefinicoes() -> Vec<(&'static str, ReverbParams)> {
        vec![
            (
                "Sala pequena",
                ReverbParams {
                    tamanho: 0.3,
                    amortecimento: 0.6,
                    mistura: 0.2,
                    pre_atraso_ms: 5.0,
                },
            ),
            ("Salão", ReverbParams::default()),
            (
                "Catedral",
                ReverbParams {
                    tamanho: 0.9,
                    amortecimento: 0.3,
                    mistura: 0.35,
                    pre_atraso_ms: 30.0,
                },
            ),
        ]
    }
}

struct Comb {
    buf: Vec<f32>,
    i: usize,
    filtro: f32,
}

impl Comb {
    #[inline]
    fn passo(&mut self, x: f32, f: f32, d: f32) -> f32 {
        let y = self.buf[self.i];
        self.filtro = y * (1.0 - d) + self.filtro * d;
        if self.filtro.abs() < 1e-25 {
            self.filtro = 0.0; // evita denormais
        }
        self.buf[self.i] = x + self.filtro * f;
        self.i += 1;
        if self.i == self.buf.len() {
            self.i = 0;
        }
        y
    }
}

struct AllPass {
    buf: Vec<f32>,
    i: usize,
}

impl AllPass {
    #[inline]
    fn passo(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        let y = -x + b;
        let mut novo = x + b * G_ALLPASS;
        if novo.abs() < 1e-25 {
            novo = 0.0;
        }
        self.buf[self.i] = novo;
        self.i += 1;
        if self.i == self.buf.len() {
            self.i = 0;
        }
        y
    }
}

pub struct Reverb {
    combs: Vec<Comb>,
    allpass: Vec<AllPass>,
    pre: Vec<f32>,
    pre_i: usize,
    f: f32,
    d: f32,
    seco: f32,
    molhado: f32,
    cauda: usize,
}

impl Reverb {
    pub fn novo(p: &ReverbParams, taxa: f32) -> Self {
        let tamanho = p.tamanho.clamp(0.0, 1.0);
        let amort = p.amortecimento.clamp(0.0, 1.0);
        let mistura = p.mistura.clamp(0.0, 1.0);
        let escala = taxa / 44_100.0;
        let tam = |n: usize| ((n as f32 * escala).round() as usize).max(1);
        let combs = COMBS_44K
            .iter()
            .map(|&n| Comb {
                buf: vec![0.0; tam(n)],
                i: 0,
                filtro: 0.0,
            })
            .collect::<Vec<_>>();
        let allpass = ALLPASS_44K
            .iter()
            .map(|&n| AllPass {
                buf: vec![0.0; tam(n)],
                i: 0,
            })
            .collect();
        let f = tamanho * ESCALA_SALA + OFFSET_SALA;
        let pre_n = ((p.pre_atraso_ms.clamp(0.0, 200.0) * 0.001 * taxa).round() as usize).max(1);
        // Estimativa da cauda: voltas no maior comb até cair 60 dB (f^k = 1e-3).
        let maior = combs.iter().map(|c| c.buf.len()).max().unwrap_or(1);
        let voltas = (-3.0 / f.log10()).ceil() as usize;
        let cauda = pre_n + voltas * maior + ALLPASS_44K.iter().map(|&n| tam(n)).sum::<usize>();
        Self {
            combs,
            allpass,
            pre: vec![0.0; pre_n],
            pre_i: 0,
            f,
            d: amort * ESCALA_AMORT,
            seco: 1.0 - mistura,
            molhado: mistura * ESCALA_WET,
            cauda,
        }
    }
}

impl Processador for Reverb {
    fn processar(&mut self, buf: &mut [f32]) {
        for s in buf.iter_mut() {
            let x = *s;
            // Pré-atraso (linha de atraso simples).
            let atrasado = self.pre[self.pre_i];
            self.pre[self.pre_i] = x;
            self.pre_i += 1;
            if self.pre_i == self.pre.len() {
                self.pre_i = 0;
            }
            let entrada = atrasado * GANHO_FIXO;
            let mut soma = 0.0;
            for c in self.combs.iter_mut() {
                soma += c.passo(entrada, self.f, self.d);
            }
            for a in self.allpass.iter_mut() {
                soma = a.passo(soma);
            }
            *s = x * self.seco + soma * self.molhado;
        }
    }

    fn cauda(&self) -> usize {
        self.cauda
    }
}
