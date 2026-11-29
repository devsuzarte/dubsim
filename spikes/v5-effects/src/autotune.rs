//! Autotune: detecção de afinação (YIN) + correção para a nota mais próxima da escala
//! por TD-PSOLA (Time-Domain Pitch-Synchronous Overlap-Add).
//!
//! Implementação própria a partir da descrição do TD-PSOLA em E. Moulines e
//! F. Charpentier, "Pitch-synchronous waveform processing techniques for text-to-speech
//! synthesis using diphones", Speech Communication 9(5–6), 1990:
//! - marcas de análise espaçadas de um período de entrada P;
//! - grãos de dois períodos com janela de Hann centrados nas marcas de análise;
//! - marcas de síntese espaçadas de P / razão; cada marca de síntese recebe o grão da
//!   marca de análise mais próxima (sem alterar a duração);
//! - soma com sobreposição normalizada pela soma das janelas.
//!
//! Versão em fluxo: a análise YIN ocorre a cada `salto` amostras contadas desde o início
//! do fluxo e cada grão é posicionado quando o índice global da amostra atinge a marca
//! de síntese + antecipação fixa. Logo, o resultado independe do tamanho do bloco.
//! Latência fixa: `latencia()` amostras (≈ 2,5 períodos da frequência mínima).

use serde::{Deserialize, Serialize};

use crate::yin::{Yin, YinConfig};
use crate::Processador;

const ANEL: usize = 1 << 15;
const MASCARA: usize = ANEL - 1;
/// Tempo de correção (constante de tempo) com velocidade 0. Velocidade 1 = imediato.
const TAU_MAX_MS: f64 = 300.0;

/// Tônica (nota de referência da escala).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tonica {
    #[serde(rename = "C", alias = "Do", alias = "Dó")]
    C,
    #[serde(rename = "C#", alias = "Db", alias = "Do#", alias = "Dó#")]
    Cs,
    #[serde(rename = "D", alias = "Re", alias = "Ré")]
    D,
    #[serde(rename = "D#", alias = "Eb", alias = "Re#", alias = "Ré#")]
    Ds,
    #[serde(rename = "E", alias = "Mi")]
    E,
    #[serde(rename = "F", alias = "Fa", alias = "Fá")]
    F,
    #[serde(rename = "F#", alias = "Gb", alias = "Fa#", alias = "Fá#")]
    Fs,
    #[serde(rename = "G", alias = "Sol")]
    G,
    #[serde(rename = "G#", alias = "Ab", alias = "Sol#")]
    Gs,
    #[serde(rename = "A", alias = "La", alias = "Lá")]
    A,
    #[serde(rename = "A#", alias = "Bb", alias = "La#", alias = "Lá#")]
    As,
    #[serde(rename = "B", alias = "Si")]
    B,
}

impl Tonica {
    pub fn classe(self) -> i32 {
        self as i32
    }
}

/// Escala usada para escolher a nota-alvo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Escala {
    Maior,
    Menor,
    Cromatica,
}

impl Escala {
    fn intervalos(self) -> &'static [i32] {
        match self {
            Escala::Maior => &[0, 2, 4, 5, 7, 9, 11],
            Escala::Menor => &[0, 2, 3, 5, 7, 8, 10],
            Escala::Cromatica => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        }
    }
}

/// Parâmetros do autotune. Controles principais: tom (tônica + escala) e velocidade.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutotuneParams {
    pub tonica: Tonica,
    pub escala: Escala,
    /// Velocidade de correção (0 a 1). 1 = correção máxima (imediata, efeito "robótico");
    /// valores menores deixam a voz deslizar até a nota (constante de tempo até 300 ms).
    pub velocidade: f32,
    /// Avançado: fração da correção aplicada (0 a 1).
    pub intensidade: f32,
    /// Avançado: faixa de detecção.
    pub freq_min_hz: f32,
    pub freq_max_hz: f32,
    /// Avançado: limiar do YIN (0,05 a 0,5). Maior = aceita sinais menos periódicos.
    pub limiar_yin: f32,
}

impl Default for AutotuneParams {
    fn default() -> Self {
        Self {
            tonica: Tonica::C,
            escala: Escala::Maior,
            velocidade: 0.8,
            intensidade: 1.0,
            freq_min_hz: 70.0,
            freq_max_hz: 1000.0,
            limiar_yin: 0.15,
        }
    }
}

impl AutotuneParams {
    /// Predefinições nomeadas (RF-FX-04).
    pub fn predefinicoes() -> Vec<(&'static str, AutotuneParams)> {
        vec![
            (
                "Natural",
                AutotuneParams {
                    velocidade: 0.6,
                    intensidade: 0.8,
                    ..Default::default()
                },
            ),
            ("Afinado", AutotuneParams::default()),
            (
                "Robótico",
                AutotuneParams {
                    velocidade: 1.0,
                    intensidade: 1.0,
                    ..Default::default()
                },
            ),
        ]
    }
}

/// Converte frequência em "cents MIDI" (nota MIDI × 100; Lá 440 Hz = 6900).
#[inline]
pub fn freq_para_cents(f: f64) -> f64 {
    1200.0 * (f / 440.0).log2() + 6900.0
}

#[inline]
pub fn cents_para_freq(c: f64) -> f64 {
    440.0 * 2f64.powf((c - 6900.0) / 1200.0)
}

/// Nota da escala mais próxima (em cents MIDI) de `cents`.
pub fn nota_mais_proxima(cents: f64, tonica: Tonica, escala: Escala) -> f64 {
    let nota = cents / 100.0;
    let base = nota.floor() as i32;
    let mut melhor = f64::MAX;
    let mut alvo = nota.round();
    for cand in (base - 12)..=(base + 12) {
        let classe = (cand - tonica.classe()).rem_euclid(12);
        if escala.intervalos().contains(&classe) {
            let dist = (cand as f64 - nota).abs();
            if dist < melhor {
                melhor = dist;
                alvo = cand as f64;
            }
        }
    }
    alvo * 100.0
}

pub struct Autotune {
    taxa: f64,
    p: AutotuneParams,
    yin: Yin,
    seg: Vec<f32>,
    salto: u64,
    entrada: Vec<f32>,
    acc: Vec<f32>,
    pesos: Vec<f32>,
    /// Índice global da próxima amostra de entrada.
    n: u64,
    vozeado: bool,
    periodo: f64,
    periodo_surdo: f64,
    desvio_alvo: f64,
    desvio_atual: f64,
    alfa: f64,
    marca_analise: f64,
    marca_sintese: f64,
    antecipacao: f64,
    latencia: usize,
}

impl Autotune {
    pub fn novo(p: &AutotuneParams, taxa: f32) -> Self {
        let mut p = p.clone();
        p.velocidade = p.velocidade.clamp(0.0, 1.0);
        p.intensidade = p.intensidade.clamp(0.0, 1.0);
        p.freq_min_hz = p.freq_min_hz.clamp(60.0, 400.0);
        p.freq_max_hz = p.freq_max_hz.clamp(p.freq_min_hz * 2.0, 1500.0);
        p.limiar_yin = p.limiar_yin.clamp(0.05, 0.5);
        let mut cfg = YinConfig::padrao(taxa);
        cfg.freq_min = p.freq_min_hz;
        cfg.freq_max = p.freq_max_hz;
        cfg.limiar = p.limiar_yin;
        let yin = Yin::novo(cfg);
        let taxa = taxa as f64;
        let salto = ((256.0 * taxa / 48_000.0).round() as u64).max(32);
        let p_max = taxa / p.freq_min_hz as f64;
        // Grão posicionado quando a entrada já cobre a marca de análise + 1 período + interpolação.
        let antecipacao = 1.5 * p_max + 4.0;
        // A saída é lida `latencia` amostras atrás: o grão inteiro (marca ± P) ainda não foi emitido.
        let latencia = (antecipacao + p_max).ceil() as usize + 4;
        let tau = (1.0 - p.velocidade as f64) * TAU_MAX_MS * 0.001;
        let alfa = if tau <= 0.0 {
            1.0
        } else {
            1.0 - (-(salto as f64) / (tau * taxa)).exp()
        };
        Self {
            taxa,
            seg: vec![0.0; yin.tamanho_segmento()],
            yin,
            salto,
            entrada: vec![0.0; ANEL],
            acc: vec![0.0; ANEL],
            pesos: vec![0.0; ANEL],
            n: 0,
            vozeado: false,
            periodo: (taxa * 0.005).round(),
            periodo_surdo: (taxa * 0.005).round(),
            desvio_alvo: 0.0,
            desvio_atual: 0.0,
            alfa,
            marca_analise: 0.0,
            marca_sintese: 0.0,
            antecipacao,
            latencia,
            p,
        }
    }

    /// Amostra de entrada na posição global `pos` (zero fora do intervalo disponível).
    #[inline]
    fn ler(&self, pos: i64) -> f32 {
        if pos < 0 || pos as u64 >= self.n || self.n - pos as u64 > ANEL as u64 {
            0.0
        } else {
            self.entrada[pos as usize & MASCARA]
        }
    }

    /// Leitura fracionária com interpolação cúbica de Hermite (Catmull-Rom).
    #[inline]
    fn ler_frac(&self, pos: f64) -> f32 {
        let i = pos.floor();
        let t = (pos - i) as f32;
        let i = i as i64;
        if t == 0.0 {
            return self.ler(i);
        }
        let (y0, y1, y2, y3) = (
            self.ler(i - 1),
            self.ler(i),
            self.ler(i + 1),
            self.ler(i + 2),
        );
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * t + c2) * t + c1) * t + y1
    }

    fn analisar(&mut self) {
        let len = self.seg.len() as u64;
        let ini = self.n - len;
        for k in 0..len {
            self.seg[k as usize] = self.entrada[((ini + k) as usize) & MASCARA];
        }
        match self.yin.estimar(&self.seg) {
            Some(e) => {
                self.vozeado = true;
                self.periodo = self.taxa / e.freq;
                let cents = freq_para_cents(e.freq);
                let alvo = nota_mais_proxima(cents, self.p.tonica, self.p.escala);
                self.desvio_alvo = (alvo - cents) * self.p.intensidade as f64;
            }
            None => {
                self.vozeado = false;
                self.desvio_alvo = 0.0;
            }
        }
        self.desvio_atual += (self.desvio_alvo - self.desvio_atual) * self.alfa;
    }

    fn posicionar_grao(&mut self) {
        let (p_in, razao) = if self.vozeado {
            (self.periodo, 2f64.powf(self.desvio_atual / 1200.0))
        } else {
            (self.periodo_surdo, 1.0)
        };
        let s = self.marca_sintese;
        // Avança as marcas de análise (espaçadas de P) até a mais próxima da marca de síntese.
        while (self.marca_analise + p_in - s).abs() < (self.marca_analise - s).abs() {
            self.marca_analise += p_in;
        }
        let a = self.marca_analise;
        let l = p_in;
        let j0 = (s - l).ceil() as i64;
        let j1 = (s + l).floor() as i64;
        for j in j0.max(0)..=j1 {
            let t = j as f64 - s;
            let w = (0.5 * (1.0 + (std::f64::consts::PI * t / l).cos())) as f32;
            if w <= 0.0 {
                continue;
            }
            let x = self.ler_frac(a + t);
            let k = j as usize & MASCARA;
            self.acc[k] += w * x;
            self.pesos[k] += w;
        }
        self.marca_sintese += p_in / razao;
    }

    #[inline]
    fn passo(&mut self, x: f32) -> f32 {
        let idx = self.n;
        self.entrada[idx as usize & MASCARA] = x;
        self.n += 1;
        if self.n.is_multiple_of(self.salto) && self.n >= self.seg.len() as u64 {
            self.analisar();
        }
        while idx as f64 >= self.marca_sintese + self.antecipacao {
            self.posicionar_grao();
        }
        let saida = idx as i64 - self.latencia as i64;
        if saida < 0 {
            return 0.0;
        }
        let k = saida as usize & MASCARA;
        let (a, w) = (self.acc[k], self.pesos[k]);
        self.acc[k] = 0.0;
        self.pesos[k] = 0.0;
        if w > 1e-6 {
            a / w.max(0.25)
        } else {
            0.0
        }
    }
}

impl Processador for Autotune {
    fn processar(&mut self, buf: &mut [f32]) {
        for s in buf.iter_mut() {
            *s = self.passo(*s);
        }
    }

    fn latencia(&self) -> usize {
        self.latencia
    }
}
