//! Estatística das medições e calibração por par de dispositivos (RF-AUD-05).
//!
//! Puro: sem áudio real, testável no Linux.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Limite de RNF-AUD-06 / C3: desvio após calibração.
pub const LIMITE_MS: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resumo {
    pub n: usize,
    pub media: f64,
    pub desvio_padrao: f64,
    pub minimo: f64,
    pub maximo: f64,
    /// Maior valor absoluto.
    pub maximo_abs: f64,
}

pub fn resumir(valores: &[f64]) -> Option<Resumo> {
    if valores.is_empty() {
        return None;
    }
    let n = valores.len();
    let media = valores.iter().sum::<f64>() / n as f64;
    let var = if n > 1 {
        valores.iter().map(|v| (v - media).powi(2)).sum::<f64>() / (n - 1) as f64
    } else {
        0.0
    };
    Some(Resumo {
        n,
        media,
        desvio_padrao: var.sqrt(),
        minimo: valores.iter().cloned().fold(f64::INFINITY, f64::min),
        maximo: valores.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        maximo_abs: valores.iter().map(|v| v.abs()).fold(0.0, f64::max),
    })
}

/// Chave do par saída + entrada (os nomes vêm do sistema).
pub fn chave_par(saida: &str, entrada: &str) -> String {
    format!("{saida} -> {entrada}")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Calibracao {
    /// Latência ida e volta medida (média), em ms, por método.
    pub latencia_ms: f64,
    pub latencia_relogio_sistema_ms: f64,
    pub desvio_padrao_ms: f64,
    pub repeticoes: usize,
    pub taxa_saida_hz: u32,
    pub taxa_entrada_hz: u32,
    pub data: String,
}

/// Arquivo `out/calibracao.json`: uma calibração por par de dispositivos.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Perfil {
    pub pares: BTreeMap<String, Calibracao>,
}

impl Perfil {
    pub fn de_json(texto: &str) -> serde_json::Result<Self> {
        serde_json::from_str(texto)
    }
    pub fn para_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("serialização do perfil")
    }
    pub fn salvar_par(&mut self, saida: &str, entrada: &str, c: Calibracao) {
        self.pares.insert(chave_par(saida, entrada), c);
    }
    pub fn par(&self, saida: &str, entrada: &str) -> Option<&Calibracao> {
        self.pares.get(&chave_par(saida, entrada))
    }
}

/// Resíduos após aplicar a calibração: medição − latência calibrada.
pub fn residuos(medicoes_ms: &[f64], calibrada_ms: f64) -> Vec<f64> {
    medicoes_ms.iter().map(|m| m - calibrada_ms).collect()
}

/// Aprovado se todo take ficaria a no máximo 20 ms do instante esperado.
pub fn aprovado(residuos_ms: &[f64]) -> bool {
    !residuos_ms.is_empty() && residuos_ms.iter().all(|r| r.abs() <= LIMITE_MS)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cal(lat: f64) -> Calibracao {
        Calibracao {
            latencia_ms: lat,
            latencia_relogio_sistema_ms: lat + 1.0,
            desvio_padrao_ms: 0.5,
            repeticoes: 10,
            taxa_saida_hz: 48_000,
            taxa_entrada_hz: 48_000,
            data: "2026-11-28T00:00:00".into(),
        }
    }

    #[test]
    fn resumo_media_desvio_e_maximo() {
        let r = resumir(&[10.0, 12.0, 14.0, -16.0]).unwrap();
        assert_eq!(r.n, 4);
        assert!((r.media - 5.0).abs() < 1e-9);
        assert_eq!(r.maximo, 14.0);
        assert_eq!(r.minimo, -16.0);
        assert_eq!(r.maximo_abs, 16.0);
        // desvio amostral: sqrt((25 + 49 + 81 + 441) / 3)
        assert!((r.desvio_padrao - (596.0f64 / 3.0).sqrt()).abs() < 1e-9);
        assert_eq!(resumir(&[]), None);
    }

    #[test]
    fn rf_aud_05_calibracao_salva_por_par_e_lida_de_volta() {
        let mut p = Perfil::default();
        p.salvar_par("Fone USB", "Microfone USB", cal(87.5));
        p.salvar_par("Alto-falantes", "Microfone USB", cal(120.0));
        let lido = Perfil::de_json(&p.para_json()).unwrap();
        assert_eq!(
            lido.par("Fone USB", "Microfone USB").unwrap().latencia_ms,
            87.5
        );
        assert_eq!(
            lido.par("Alto-falantes", "Microfone USB")
                .unwrap()
                .latencia_ms,
            120.0
        );
        assert!(lido.par("Fone USB", "Outro").is_none());
    }

    #[test]
    fn rnf_aud_06_aprova_residuo_ate_20_ms() {
        let r = residuos(&[100.0, 110.0, 119.9, 81.0], 100.0);
        assert!(aprovado(&r));
        let r = residuos(&[100.0, 121.0], 100.0);
        assert!(!aprovado(&r));
        assert!(!aprovado(&[]));
    }
}
