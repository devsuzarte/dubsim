//! Detector de frequência fundamental YIN.
//!
//! Implementação própria a partir de A. de Cheveigné e H. Kawahara, "YIN, a fundamental
//! frequency estimator for speech and music", JASA 111(4), 2002: função diferença
//! (passo 2), diferença média cumulativa normalizada (passo 3), limiar absoluto
//! (passo 4) e interpolação parabólica (passo 5). A função diferença é calculada pela
//! identidade d(τ) = E(0) + E(τ) − 2·r(τ), com a correlação r(τ) via FFT.

use std::sync::Arc;

use rustfft::{num_complex::Complex, Fft, FftPlanner};

/// Configuração do detector.
#[derive(Debug, Clone, Copy)]
pub struct YinConfig {
    pub taxa: f32,
    /// Janela de integração W, em amostras.
    pub janela: usize,
    pub freq_min: f32,
    pub freq_max: f32,
    /// Limiar absoluto do passo 4 (tipicamente 0,1 a 0,2).
    pub limiar: f32,
    /// Abaixo deste nível RMS (dBFS) o trecho é tratado como silêncio.
    pub piso_db: f32,
}

impl YinConfig {
    pub fn padrao(taxa: f32) -> Self {
        Self {
            taxa,
            janela: ((1024.0 * taxa / 48_000.0).round() as usize).max(256),
            freq_min: 70.0,
            freq_max: 1000.0,
            limiar: 0.15,
            piso_db: -55.0,
        }
    }
}

/// Resultado de uma análise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimativa {
    pub freq: f64,
    /// Valor da diferença normalizada no mínimo escolhido (0 = periódico perfeito).
    pub aperiodicidade: f64,
}

pub struct Yin {
    cfg: YinConfig,
    tau_min: usize,
    tau_max: usize,
    m: usize,
    fwd: Arc<dyn Fft<f64>>,
    inv: Arc<dyn Fft<f64>>,
    a: Vec<Complex<f64>>,
    b: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    prefixo: Vec<f64>,
    d: Vec<f64>,
    dn: Vec<f64>,
}

impl Yin {
    pub fn novo(cfg: YinConfig) -> Self {
        let freq_min = cfg.freq_min.clamp(40.0, 500.0);
        let freq_max = cfg.freq_max.clamp(freq_min * 2.0, 2000.0);
        let tau_max = (cfg.taxa / freq_min).ceil() as usize + 1;
        let tau_min = ((cfg.taxa / freq_max).floor() as usize).max(2);
        let n = cfg.janela + tau_max + 1;
        let m = n.next_power_of_two();
        let mut planner = FftPlanner::new();
        let fwd = planner.plan_fft_forward(m);
        let inv = planner.plan_fft_inverse(m);
        let scratch_len = fwd
            .get_inplace_scratch_len()
            .max(inv.get_inplace_scratch_len());
        Self {
            cfg: YinConfig {
                freq_min,
                freq_max,
                ..cfg
            },
            tau_min,
            tau_max,
            m,
            fwd,
            inv,
            a: vec![Complex::default(); m],
            b: vec![Complex::default(); m],
            scratch: vec![Complex::default(); scratch_len],
            prefixo: vec![0.0; n + 1],
            d: vec![0.0; tau_max + 2],
            dn: vec![0.0; tau_max + 2],
        }
    }

    /// Número de amostras que cada análise consome (janela + atraso máximo + 1).
    pub fn tamanho_segmento(&self) -> usize {
        self.cfg.janela + self.tau_max + 1
    }

    pub fn tau_max(&self) -> usize {
        self.tau_max
    }

    /// Estima a fundamental no segmento (deve ter `tamanho_segmento()` amostras).
    /// Retorna `None` em silêncio ou trecho não periódico (surdo).
    pub fn estimar(&mut self, seg: &[f32]) -> Option<Estimativa> {
        let n = self.tamanho_segmento();
        assert!(seg.len() >= n, "segmento curto para o YIN");
        let seg = &seg[..n];
        let w = self.cfg.janela;

        self.prefixo[0] = 0.0;
        for (i, &x) in seg.iter().enumerate() {
            let x = x as f64;
            self.prefixo[i + 1] = self.prefixo[i] + x * x;
        }
        let e0 = self.prefixo[w];
        let rms_db = 10.0 * (e0 / w as f64).max(1e-30).log10();
        if rms_db < self.cfg.piso_db as f64 {
            return None;
        }

        // Correlação cruzada r(τ) = Σ_{j<W} x_j x_{j+τ} via FFT (sem aliasing: M >= N).
        for (i, v) in self.a.iter_mut().enumerate() {
            *v = Complex::new(if i < w { seg[i] as f64 } else { 0.0 }, 0.0);
        }
        for (i, v) in self.b.iter_mut().enumerate() {
            *v = Complex::new(if i < n { seg[i] as f64 } else { 0.0 }, 0.0);
        }
        self.fwd
            .process_with_scratch(&mut self.a, &mut self.scratch);
        self.fwd
            .process_with_scratch(&mut self.b, &mut self.scratch);
        for (a, b) in self.a.iter_mut().zip(self.b.iter()) {
            *a = a.conj() * b;
        }
        self.inv
            .process_with_scratch(&mut self.a, &mut self.scratch);
        let escala = 1.0 / self.m as f64;

        // Passos 2 e 3.
        self.d[0] = 0.0;
        self.dn[0] = 1.0;
        let mut acumulado = 0.0;
        for tau in 1..=self.tau_max {
            let r = self.a[tau].re * escala;
            let et = self.prefixo[tau + w] - self.prefixo[tau];
            let d = (e0 + et - 2.0 * r).max(0.0);
            self.d[tau] = d;
            acumulado += d;
            self.dn[tau] = if acumulado > 0.0 {
                d * tau as f64 / acumulado
            } else {
                1.0
            };
        }

        // Passo 4: primeiro mínimo abaixo do limiar.
        let limiar = self.cfg.limiar as f64;
        let mut escolhido = None;
        let mut tau = self.tau_min;
        while tau < self.tau_max {
            if self.dn[tau] < limiar {
                while tau + 1 < self.tau_max && self.dn[tau + 1] < self.dn[tau] {
                    tau += 1;
                }
                escolhido = Some(tau);
                break;
            }
            tau += 1;
        }
        let tau = escolhido?;

        // Passo 5: interpolação parabólica sobre d(τ).
        let (y0, y1, y2) = (self.d[tau - 1], self.d[tau], self.d[tau + 1]);
        let den = y0 - 2.0 * y1 + y2;
        let delta = if den.abs() > 1e-20 {
            (0.5 * (y0 - y2) / den).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let tau_f = tau as f64 + delta;
        Some(Estimativa {
            freq: self.cfg.taxa as f64 / tau_f,
            aperiodicidade: self.dn[tau],
        })
    }
}

/// Analisa um sinal inteiro em quadros (para relatórios e testes).
/// Retorna (tempo central em segundos, estimativa) por quadro.
pub fn rastrear(sinal: &[f32], cfg: YinConfig, salto: usize) -> Vec<(f64, Option<Estimativa>)> {
    let mut yin = Yin::novo(cfg);
    let n = yin.tamanho_segmento();
    let mut saida = Vec::new();
    let mut ini = 0;
    while ini + n <= sinal.len() {
        let e = yin.estimar(&sinal[ini..ini + n]);
        saida.push(((ini + n / 2) as f64 / cfg.taxa as f64, e));
        ini += salto.max(1);
    }
    saida
}
