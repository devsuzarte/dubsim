//! Suíte de contrato executada contra os transportes local e de teste
//! (RF-SES-06), com e sem falhas.

use dubsim_transport::contract::{self, ContractReport};
use dubsim_transport::{Faults, LocalNetwork, TestNetwork};

fn assert_full(report: &ContractReport) {
    report.assert_complete();
    assert_eq!(
        report.passed.len(),
        contract::cases::<LocalNetwork>().len(),
        "todos os casos devem rodar"
    );
}

#[test]
fn rf_ses_06_contrato_local() {
    assert_full(&contract::run_all(LocalNetwork::new));
}

#[test]
fn rf_ses_06_contrato_teste_sem_falhas() {
    assert_full(&contract::run_all(|| TestNetwork::new(1)));
}

#[test]
fn rf_ses_06_contrato_teste_atraso_fixo() {
    assert_full(&contract::run_all(|| {
        TestNetwork::with_faults(2, Faults::fixed_delay(25))
    }));
}

#[test]
fn rf_ses_06_contrato_teste_atraso_aleatorio() {
    let faults = Faults {
        min_delay_ms: 1,
        max_delay_ms: 60,
        retransmit_after_ms: 150,
        ..Faults::none()
    };
    assert_full(&contract::run_all(|| TestNetwork::with_faults(3, faults)));
}

#[test]
fn rf_ses_06_contrato_teste_perda_com_retransmissao() {
    let faults = Faults {
        loss: 0.35,
        ..Faults::fixed_delay(5)
    };
    assert_full(&contract::run_all(|| TestNetwork::with_faults(4, faults)));
}

#[test]
fn rf_ses_06_contrato_teste_duplicacao() {
    let faults = Faults {
        duplication: 0.5,
        ..Faults::fixed_delay(3)
    };
    assert_full(&contract::run_all(|| TestNetwork::with_faults(5, faults)));
}

#[test]
fn rf_ses_08_contrato_teste_corrupcao_aleatoria() {
    let faults = Faults {
        file_corruption: 0.5,
        ..Faults::fixed_delay(2)
    };
    assert_full(&contract::run_all(|| TestNetwork::with_faults(6, faults)));
}

#[test]
fn rf_ses_06_contrato_teste_rede_hostil_varias_sementes() {
    for seed in 0..16 {
        assert_full(&contract::run_all(|| {
            TestNetwork::with_faults(seed, Faults::hostile())
        }));
    }
}

#[test]
fn rf_ses_06_casos_individuais_sao_chamaveis() {
    let mut net = LocalNetwork::new();
    assert_eq!(
        contract::ordem_por_par(&mut net),
        contract::CaseOutcome::Passed
    );
    let mut net = TestNetwork::with_faults(9, Faults::hostile());
    assert_eq!(
        contract::arquivo_corrompido_recusado_e_reenviado(&mut net),
        contract::CaseOutcome::Passed
    );
}
