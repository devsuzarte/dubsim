//! Relógio mestre da cena a partir do fluxo de saída de áudio (ADR-0011 §3). Puro e testável.
//!
//! A cada callback de saída o motor registra uma âncora: "a amostra `cursor` da cena
//! vai soar no instante `instante_ns`" (instante previsto de reprodução informado pelo
//! cpal). A posição audível em qualquer instante é extrapolada a partir da última âncora.

/// Âncora do relógio: posição da cena (ms) que soa no instante `instante_ns`
/// (ns desde o início do processo, relógio monotônico).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ancora {
    pub pos_ms: f64,
    pub instante_ns: u64,
}

/// Extrapolação máxima além da âncora. Se os callbacks pararem (falha de buffer ou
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

/// Converte amostras da fonte em ms.
pub fn amostras_para_ms(amostras: f64, taxa: u32) -> f64 {
    amostras * 1000.0 / taxa as f64
}

/// Converte ms em posição (amostras) da fonte.
pub fn ms_para_amostras(ms: f64, taxa: u32) -> f64 {
    ms * taxa as f64 / 1000.0
}

/// Vigia de falhas de buffer: um intervalo entre callbacks maior que 2x a duração do
/// buffer indica que o motor não foi chamado a tempo.
pub fn falha_de_buffer(intervalo_ns: u64, quadros: usize, taxa: u32) -> bool {
    let dur_ns = quadros as f64 * 1e9 / taxa as f64;
    quadros > 0 && intervalo_ns as f64 > 2.0 * dur_ns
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
        // 20 ms depois da âncora
        assert!((posicao_ms(Some(a), 0.0, true, 5_020_000_000) - 1_020.0).abs() < 1e-9);
        // antes da âncora (o buffer ainda não começou a soar): posição menor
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
    fn conversoes_e_vigia_de_buffer() {
        assert_eq!(amostras_para_ms(48_000.0, 48_000), 1_000.0);
        assert_eq!(ms_para_amostras(500.0, 44_100), 22_050.0);
        // 480 quadros a 48 kHz = 10 ms
        assert!(!falha_de_buffer(15_000_000, 480, 48_000));
        assert!(falha_de_buffer(25_000_000, 480, 48_000));
    }
}
