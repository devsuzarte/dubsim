//! Regras de pontuação versionadas (RF-SCO-04, ADR-0008).
//!
//! Tudo o que muda a nota (pesos, limites, faixas de classificação, curva de
//! níveis) fica em [`Rules`]. Cada resultado guarda `Rules::version`; mudar
//! qualquer valor de uma versão publicada exige criar uma versão nova
//! (`Rules::v2()`, ...), nunca editar a anterior.

use serde::{Deserialize, Serialize};

/// Conjunto completo de regras de uma versão.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rules {
    /// Versão das regras, registrada em cada resultado.
    pub version: u32,
    /// Pesos dos componentes na nota do take.
    pub weights: Weights,
    /// Detecção de atividade de voz.
    pub voice: VoiceRules,
    /// Sincronia (início e fim da voz contra a janela da fala).
    pub sync: SyncRules,
    /// Cobertura da janela da fala.
    pub coverage: CoverageRules,
    /// Qualidade técnica (saturação e nível).
    pub technical: TechnicalRules,
    /// Faixas de classificação da cena, da melhor para a pior.
    pub grades: Vec<GradeBand>,
    /// Desafios fixos por cena (RF-SCO-05).
    pub challenges: ChallengeRules,
    /// Experiência e níveis (RF-SCO-07).
    pub progression: ProgressionRules,
    /// Se todos os componentes ficarem pelo menos neste valor, a dica é de
    /// elogio em vez de correção.
    pub excellent_min: u8,
}

/// Pesos (em pontos percentuais, somando 100) dos componentes da nota.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weights {
    /// Peso da sincronia.
    pub sync: u8,
    /// Peso da cobertura.
    pub coverage: u8,
    /// Peso da técnica.
    pub technical: u8,
}

/// Parâmetros da detecção de voz por energia.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VoiceRules {
    /// Duração de cada janela de análise, em ms.
    pub frame_ms: u32,
    /// Percentil (0 a 100) da energia das janelas usado como ruído de fundo.
    pub noise_percentile: u8,
    /// O ruído medido nunca é considerado acima deste nível (dBFS), para que
    /// um take todo com voz não tenha a voz tomada por ruído.
    pub noise_ceiling_dbfs: f64,
    /// Margem acima do ruído para uma janela contar como voz (dB).
    pub margin_db: f64,
    /// Limiar absoluto: abaixo disso nunca é voz (dBFS).
    pub absolute_floor_dbfs: f64,
    /// Pausas menores que isto entre trechos de voz são preenchidas (ms).
    pub gap_fill_ms: u32,
    /// Trechos de voz menores que isto são descartados (estalos), em ms.
    pub min_voice_ms: u32,
}

/// Parâmetros da sincronia.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SyncRules {
    /// Desvio até este valor vale 100 (granularidade da análise), em ms.
    pub tolerance_ms: u32,
    /// Desvio a partir do qual a sincronia daquela borda vale 0 (ms). Entre
    /// `tolerance_ms` e este valor a nota cai linearmente.
    pub zero_at_ms: u32,
    /// Peso (%) da borda inicial; a final recebe o restante.
    pub start_weight: u8,
}

/// Parâmetros da cobertura.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CoverageRules {
    /// Fração da janela com voz que já vale 100 (pausas naturais da fala).
    pub full_at: f64,
}

/// Parâmetros da qualidade técnica.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TechnicalRules {
    /// Amostra com valor absoluto maior ou igual a este conta como saturada.
    pub clip_threshold: f32,
    /// Fração de amostras saturadas (na voz) que zera a parte de saturação.
    pub clip_fraction_zero: f64,
    /// Nível RMS mínimo adequado da voz (dBFS).
    pub level_min_dbfs: f64,
    /// Nível RMS máximo adequado da voz (dBFS).
    pub level_max_dbfs: f64,
    /// Quantos dB fora da faixa adequada zeram a parte de nível.
    pub level_fall_db: f64,
}

/// Faixa de classificação: nota mínima para receber `grade`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradeBand {
    /// Classificação ("S", "A", "B", "C" ou "D").
    pub grade: String,
    /// Nota mínima (inclusiva).
    pub min: u8,
}

/// Limites dos desafios fixos por cena.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengeRules {
    /// Sincronia mínima de todas as falas para "Sincronia afiada".
    pub sync_min: u8,
    /// Nota mínima da cena para "Nota de estúdio".
    pub scene_min: u8,
}

/// Experiência por resultado e curva de níveis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressionRules {
    /// XP fixo por cena concluída.
    pub xp_per_scene: u32,
    /// XP a cada 10 pontos da nota da cena.
    pub xp_per_10_points: u32,
    /// XP por desafio cumprido.
    pub xp_per_challenge: u32,
    /// Passo da curva: o nível `n` exige `level_step_xp * (n - 1) * n / 2` de
    /// XP total (nível 1 = 0, nível 2 = 1 passo, nível 3 = 3 passos, ...).
    pub level_step_xp: u32,
}

impl Rules {
    /// Regras da versão 1 (MVP).
    pub fn v1() -> Self {
        Self {
            version: 1,
            weights: Weights {
                sync: 50,
                coverage: 30,
                technical: 20,
            },
            voice: VoiceRules {
                frame_ms: 20,
                noise_percentile: 10,
                noise_ceiling_dbfs: -35.0,
                margin_db: 10.0,
                absolute_floor_dbfs: -50.0,
                gap_fill_ms: 200,
                min_voice_ms: 60,
            },
            sync: SyncRules {
                tolerance_ms: 40,
                zero_at_ms: 1000,
                start_weight: 70,
            },
            coverage: CoverageRules { full_at: 0.85 },
            technical: TechnicalRules {
                clip_threshold: 0.99,
                clip_fraction_zero: 0.01,
                level_min_dbfs: -30.0,
                level_max_dbfs: -6.0,
                level_fall_db: 20.0,
            },
            grades: vec![
                GradeBand {
                    grade: "S".into(),
                    min: 90,
                },
                GradeBand {
                    grade: "A".into(),
                    min: 80,
                },
                GradeBand {
                    grade: "B".into(),
                    min: 65,
                },
                GradeBand {
                    grade: "C".into(),
                    min: 50,
                },
                GradeBand {
                    grade: "D".into(),
                    min: 0,
                },
            ],
            challenges: ChallengeRules {
                sync_min: 80,
                scene_min: 70,
            },
            progression: ProgressionRules {
                xp_per_scene: 20,
                xp_per_10_points: 5,
                xp_per_challenge: 25,
                level_step_xp: 100,
            },
            excellent_min: 95,
        }
    }

    /// Classificação de uma nota pelas faixas (a primeira faixa cujo mínimo
    /// a nota alcança). Sem faixa aplicável, devolve "D".
    pub fn grade_for(&self, score: u8) -> String {
        self.grades
            .iter()
            .find(|b| score >= b.min)
            .map(|b| b.grade.clone())
            .unwrap_or_else(|| "D".into())
    }

    /// XP total exigido para estar no nível `level` (nível 1 = 0).
    pub fn xp_for_level(&self, level: u32) -> u64 {
        let n = u64::from(level.max(1));
        u64::from(self.progression.level_step_xp) * (n - 1) * n / 2
    }

    /// Nível correspondente a um total de XP.
    pub fn level_for_xp(&self, xp: u64) -> u32 {
        if self.progression.level_step_xp == 0 {
            return 1;
        }
        let mut level = 1u32;
        while level < u32::MAX && self.xp_for_level(level + 1) <= xp {
            level += 1;
        }
        level
    }
}

impl Default for Rules {
    fn default() -> Self {
        Self::v1()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rf_sco_04_regras_v1_serializam_e_voltam_iguais() {
        let r = Rules::v1();
        let json = serde_json::to_string(&r).unwrap();
        let back: Rules = serde_json::from_str(&json).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.version, 1);
        let w = r.weights;
        assert_eq!(
            u32::from(w.sync) + u32::from(w.coverage) + u32::from(w.technical),
            100
        );
    }

    #[test]
    fn rf_sco_03_faixas_de_classificacao() {
        let r = Rules::v1();
        assert_eq!(r.grade_for(100), "S");
        assert_eq!(r.grade_for(90), "S");
        assert_eq!(r.grade_for(89), "A");
        assert_eq!(r.grade_for(65), "B");
        assert_eq!(r.grade_for(50), "C");
        assert_eq!(r.grade_for(0), "D");
    }

    #[test]
    fn rf_sco_07_curva_de_niveis() {
        let r = Rules::v1();
        assert_eq!(r.xp_for_level(1), 0);
        assert_eq!(r.xp_for_level(2), 100);
        assert_eq!(r.xp_for_level(3), 300);
        assert_eq!(r.level_for_xp(0), 1);
        assert_eq!(r.level_for_xp(99), 1);
        assert_eq!(r.level_for_xp(100), 2);
        assert_eq!(r.level_for_xp(299), 2);
        assert_eq!(r.level_for_xp(300), 3);
    }
}
