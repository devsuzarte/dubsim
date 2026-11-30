//! Relógio mestre da cena a partir do fluxo de saída de áudio (ADR-0011 §3), promovido
//! do protótipo V1 (`spikes/v1-video-sync/src-tauri/src/relogio.rs`). Puro e testável.
//!
//! A cada callback de saída o motor registra uma âncora: "a amostra `cursor` da cena vai
//! soar no instante `instante_ns`" (instante previsto de reprodução informado pelo cpal,
//! que no WASAPI inclui a latência do hardware segundo o CHANGELOG do cpal 0.18). A posição
//! audível em qualquer instante é extrapolada a partir da última âncora.

/// Âncora: posição da cena (ms) que soa no instante `instante_ns` (ns desde a criação do
/// motor, relógio monotônico).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ancora {
    pub pos_ms: f64,
    pub instante_ns: u64,
}

/// Extrapolação máxima além da âncora: se os callbacks pararem (falha de buffer ou
/// dispositivo removido), o relógio não segue avançando sozinho.
pub const EXTRAPOLACAO_MAX_MS: f64 = 100.0;

/// Posição audível (ms) no instante `agora_ns`.
pub fn posicao_ms(ancora: Option<Ancora>, cursor_ms: f64, tocando: bool, agora_ns: u64) -> f64 {
    match (tocando, ancora) {
        (true, Some(a)) => {
            let dt = (agora_ns as f64 - a.instante_ns as f64) / 1e6;
            a.pos_ms + dt.min(EXTRAPOLACAO_MAX_MS)
        }
        _ => cursor_ms,
    }
}

/// Converte quadros em ms.
pub fn quadros_para_ms(quadros: f64, taxa: u32) -> f64 {
    quadros * 1000.0 / taxa as f64
}

/// Converte ms em quadros.
pub fn ms_para_quadros(ms: f64, taxa: u32) -> f64 {
    ms * taxa as f64 / 1000.0
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn rnf_win_13_relogio_avanca_com_o_tempo_a_partir_da_ancora() {
        let a = Ancora {
            pos_ms: 1_000.0,
            instante_ns: 5_000_000_000,
        };
        assert!((posicao_ms(Some(a), 0.0, true, 5_020_000_000) - 1_020.0).abs() < 1e-9);
        assert!((posicao_ms(Some(a), 0.0, true, 4_990_000_000) - 990.0).abs() < 1e-9);
    }

    #[test]
    fn rnf_win_13_relogio_parado_quando_pausado_ou_sem_ancora() {
        let a = Ancora {
            pos_ms: 1_000.0,
            instante_ns: 0,
        };
        assert_eq!(posicao_ms(Some(a), 42.0, false, 9_000_000_000), 42.0);
        assert_eq!(posicao_ms(None, 42.0, true, 9_000_000_000), 42.0);
    }

    #[test]
    fn rnf_win_13_relogio_nao_dispara_se_callbacks_param() {
        let a = Ancora {
            pos_ms: 0.0,
            instante_ns: 0,
        };
        assert_eq!(
            posicao_ms(Some(a), 0.0, true, 10_000_000_000),
            EXTRAPOLACAO_MAX_MS
        );
    }

    #[test]
    fn conversoes() {
        assert_eq!(quadros_para_ms(48_000.0, 48_000), 1_000.0);
        assert_eq!(ms_para_quadros(500.0, 44_100), 22_050.0);
    }
}
