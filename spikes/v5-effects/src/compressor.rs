//! Compressor feed-forward com computador de ganho no domínio logarítmico,
//! joelho suave e detector de pico suavizado com ataque e liberação.
//!
//! Implementação própria a partir da descrição em Giannoulis, Massberg e Reiss,
//! "Digital Dynamic Range Compressor Design — A Tutorial and Analysis",
//! JAES 60(6), 2012 (computador de ganho com joelho suave e detector de pico
//! "smooth branching" aplicado à redução de ganho em dB).

use serde::{Deserialize, Serialize};

use crate::{db_para_ganho, Processador};

/// Parâmetros do compressor. Controles principais (RF-FX-04): limiar, razão e ganho.
/// Os demais ficam em "Avançado".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompressorParams {
    /// Limiar em dBFS (-60 a 0).
    pub limiar_db: f32,
    /// Razão de compressão (1 a 20).
    pub razao: f32,
    /// Ganho de compensação (make-up) em dB (-12 a +24).
    pub ganho_db: f32,
    /// Avançado: tempo de ataque em ms (0,1 a 200).
    pub ataque_ms: f32,
    /// Avançado: tempo de liberação em ms (5 a 2000).
    pub liberacao_ms: f32,
    /// Avançado: largura do joelho em dB (0 a 24).
    pub joelho_db: f32,
}

impl Default for CompressorParams {
    fn default() -> Self {
        Self {
            limiar_db: -18.0,
            razao: 3.0,
            ganho_db: 3.0,
            ataque_ms: 10.0,
            liberacao_ms: 120.0,
            joelho_db: 6.0,
        }
    }
}

impl CompressorParams {
    /// Predefinições nomeadas (RF-FX-04).
    pub fn predefinicoes() -> Vec<(&'static str, CompressorParams)> {
        vec![
            ("Voz suave", CompressorParams::default()),
            (
                "Voz firme",
                CompressorParams {
                    limiar_db: -24.0,
                    razao: 4.0,
                    ganho_db: 6.0,
                    ataque_ms: 5.0,
                    liberacao_ms: 80.0,
                    joelho_db: 6.0,
                },
            ),
            (
                "Rádio",
                CompressorParams {
                    limiar_db: -30.0,
                    razao: 8.0,
                    ganho_db: 10.0,
                    ataque_ms: 2.0,
                    liberacao_ms: 60.0,
                    joelho_db: 3.0,
                },
            ),
        ]
    }

    fn saneados(&self) -> Self {
        Self {
            limiar_db: self.limiar_db.clamp(-60.0, 0.0),
            razao: self.razao.clamp(1.0, 20.0),
            ganho_db: self.ganho_db.clamp(-12.0, 24.0),
            ataque_ms: self.ataque_ms.clamp(0.1, 200.0),
            liberacao_ms: self.liberacao_ms.clamp(5.0, 2000.0),
            joelho_db: self.joelho_db.clamp(0.0, 24.0),
        }
    }
}

pub struct Compressor {
    p: CompressorParams,
    a_ataque: f32,
    a_liberacao: f32,
    ganho_makeup: f32,
    /// Redução de ganho suavizada, em dB (>= 0).
    reducao_db: f32,
}

impl Compressor {
    pub fn novo(p: &CompressorParams, taxa: f32) -> Self {
        let p = p.saneados();
        let coef = |ms: f32| (-1.0 / (ms * 0.001 * taxa)).exp();
        Self {
            a_ataque: coef(p.ataque_ms),
            a_liberacao: coef(p.liberacao_ms),
            ganho_makeup: db_para_ganho(p.ganho_db),
            reducao_db: 0.0,
            p,
        }
    }

    /// Curva estática: nível de entrada em dB -> nível de saída em dB.
    #[inline]
    fn curva(&self, x_db: f32) -> f32 {
        let t = self.p.limiar_db;
        let r = self.p.razao;
        let w = self.p.joelho_db;
        let d = x_db - t;
        if 2.0 * d < -w {
            x_db
        } else if w > 0.0 && 2.0 * d.abs() <= w {
            let k = d + w / 2.0;
            x_db + (1.0 / r - 1.0) * k * k / (2.0 * w)
        } else {
            t + d / r
        }
    }
}

impl Processador for Compressor {
    fn processar(&mut self, buf: &mut [f32]) {
        for s in buf.iter_mut() {
            let x = *s;
            let x_db = 20.0 * x.abs().max(1e-6).log10();
            let alvo = x_db - self.curva(x_db); // redução desejada (>= 0)
            let a = if alvo > self.reducao_db {
                self.a_ataque
            } else {
                self.a_liberacao
            };
            self.reducao_db = a * self.reducao_db + (1.0 - a) * alvo;
            *s = x * db_para_ganho(-self.reducao_db) * self.ganho_makeup;
        }
    }
}
