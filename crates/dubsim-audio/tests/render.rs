//! Execução do plano de mixagem (contratos-mvp §3.3, RF-EDT-06, RF-DUB-04, RNF-FX-11).

use std::collections::HashMap;
use std::sync::Arc;

use dubsim_audio::render::ms_para_quadro;
use dubsim_audio::{peaks, render, Audio, AudioError, MixItem, MixPlan, SourceId, SourceLoader};
use dubsim_effects::compressor::CompressorParams;
use dubsim_effects::render::render_offline;
use dubsim_effects::reverb::ReverbParams;
use dubsim_effects::sinais::voz_sintetica;
use dubsim_effects::{CadeiaConfig, EfeitoConfig, TipoEfeito};

const TAXA: u32 = 48_000;

struct Memoria(HashMap<SourceId, Arc<Audio>>);

impl SourceLoader for Memoria {
    fn load(&self, id: &SourceId) -> Result<Arc<Audio>, AudioError> {
        self.0
            .get(id)
            .cloned()
            .ok_or_else(|| AudioError::FonteDesconhecida(id.clone()))
    }
}

fn memoria(fontes: Vec<(&str, Audio)>) -> Memoria {
    Memoria(
        fontes
            .into_iter()
            .map(|(id, a)| (SourceId::new(id), Arc::new(a)))
            .collect(),
    )
}

fn mono(samples: Vec<f32>) -> Audio {
    Audio {
        sample_rate: TAXA,
        channels: 1,
        samples,
    }
}

fn item(src: &str, source_in_ms: u64, start_ms: u64, duration_ms: u64) -> MixItem {
    MixItem {
        source: SourceId::new(src),
        source_in_ms,
        start_ms,
        duration_ms,
        gain_db: 0.0,
        effects: vec![],
        mute_ranges: vec![],
    }
}

fn q(ms: u64) -> usize {
    ms_para_quadro(ms, TAXA) as usize
}

fn em_partes(plan: &MixPlan, l: &dyn SourceLoader, cortes: &[u64], taxa: u32) -> Vec<f32> {
    let mut v = Vec::new();
    for w in cortes.windows(2) {
        v.extend(render(plan, l, w[0], w[1], taxa).unwrap());
    }
    v
}

fn plano_variado() -> (MixPlan, Memoria) {
    let ruido: Vec<f32> = (0..TAXA as usize * 3)
        .map(|i| ((i as f32 * 12.9898).sin() * 43_758.547).fract() - 0.5)
        .collect();
    let estereo = Audio {
        sample_rate: TAXA,
        channels: 2,
        samples: (0..TAXA as usize * 2)
            .flat_map(|i| [(i as f32 * 0.01).sin() * 0.3, (i as f32 * 0.02).cos() * 0.2])
            .collect(),
    };
    let l = memoria(vec![("ruido", mono(ruido)), ("estereo", estereo)]);
    let mut a = item("ruido", 0, 0, 3_000);
    a.gain_db = -3.0;
    a.mute_ranges = vec![(1_000, 1_400), (2_500, 2_600)];
    let mut b = item("estereo", 250, 400, 1_700);
    b.gain_db = 2.0;
    let plan = MixPlan {
        duration_ms: 3_000,
        items: vec![a, b, item("ruido", 1_000, 2_200, 600)],
    };
    (plan, l)
}

#[test]
fn rf_edt_06_render_em_partes_igual_ao_inteiro_sem_efeitos() {
    let (plan, l) = plano_variado();
    let inteiro = render(&plan, &l, 0, 3_000, TAXA).unwrap();
    assert_eq!(inteiro.len(), q(3_000) * 2);
    let partes = em_partes(&plan, &l, &[0, 1, 399, 700, 1_234, 2_999, 3_000], TAXA);
    assert_eq!(
        partes, inteiro,
        "partes devem ser idênticas amostra a amostra"
    );
    // também em outra taxa de saída
    let inteiro = render(&plan, &l, 0, 3_000, 44_100).unwrap();
    let partes = em_partes(&plan, &l, &[0, 777, 3_000], 44_100);
    assert_eq!(partes, inteiro);
}

#[test]
fn rf_dub_04_camada_muda_e_trecho_mudo_nao_soam() {
    let l = memoria(vec![("dc", mono(vec![0.8; TAXA as usize * 3]))]);
    let mut a = item("dc", 0, 0, 3_000);
    a.mute_ranges = vec![(1_000, 2_000)];
    let plan = MixPlan {
        duration_ms: 3_000,
        items: vec![a],
    };
    let out = render(&plan, &l, 0, 3_000, TAXA).unwrap();
    assert!(
        out[q(1_000) * 2..q(2_000) * 2].iter().all(|&x| x == 0.0),
        "dentro do trecho mudo tudo é silêncio"
    );
    // fora do trecho e longe das rampas o sinal está inteiro
    assert!((out[q(990) * 2] - 0.8).abs() < 1e-6);
    assert!((out[q(2_010) * 2 + 1] - 0.8).abs() < 1e-6);
    // rampa curta: sem degrau maior que o de uma rampa de 5 ms
    let passo_max = 0.8 / 240.0 * 1.05;
    for i in q(900)..q(2_100) {
        let d = (out[(i + 1) * 2] - out[i * 2]).abs();
        assert!(d <= passo_max, "degrau {d} em {i}");
    }
    // um item com o plano inteiro mudo não soa nada
    let mut b = item("dc", 0, 0, 3_000);
    b.mute_ranges = vec![(0, 3_000)];
    let plan = MixPlan {
        duration_ms: 3_000,
        items: vec![b],
    };
    assert!(render(&plan, &l, 0, 3_000, TAXA)
        .unwrap()
        .iter()
        .all(|&x| x == 0.0));
}

#[test]
fn rf_edt_06_transicao_de_5_ms_nas_bordas_sem_clique() {
    let l = memoria(vec![("dc", mono(vec![0.8; TAXA as usize * 2]))]);
    let plan = MixPlan {
        duration_ms: 2_000,
        items: vec![item("dc", 0, 500, 1_000)],
    };
    let out = render(&plan, &l, 0, 2_000, TAXA).unwrap();
    let (ini, fim) = (q(500), q(1_500));
    assert!(out[..ini * 2].iter().all(|&x| x == 0.0));
    assert!(out[fim * 2..].iter().all(|&x| x == 0.0));
    assert!(out[ini * 2] < 0.01, "primeira amostra quase muda");
    assert!(out[(fim - 1) * 2] < 0.01, "última amostra quase muda");
    assert!(
        (out[(ini + 240) * 2] - 0.8).abs() < 1e-6,
        "inteiro após 5 ms"
    );
    assert!(
        (out[(fim - 241) * 2] - 0.8).abs() < 1e-6,
        "inteiro até 5 ms antes do fim"
    );
    let passo_max = 0.8 / 240.0 * 1.05;
    for i in 0..out.len() / 2 - 1 {
        let d = (out[(i + 1) * 2] - out[i * 2]).abs();
        assert!(d <= passo_max, "clique de {d} no quadro {i}");
    }
}

#[test]
fn rf_edt_05_ganho_e_ponto_de_entrada_da_fonte() {
    let rampa: Vec<f32> = (0..TAXA as usize).map(|i| i as f32 / TAXA as f32).collect();
    let l = memoria(vec![("r", mono(rampa.clone()))]);
    let mut a = item("r", 50, 100, 500);
    a.gain_db = -6.020_6;
    let plan = MixPlan {
        duration_ms: 1_000,
        items: vec![a],
    };
    let out = render(&plan, &l, 0, 1_000, TAXA).unwrap();
    // 110 ms da timeline = 60 ms da fonte, com metade do ganho, nos dois canais
    let esperado = 0.5 * rampa[q(60)];
    assert!((out[q(110) * 2] - esperado).abs() < 1e-5);
    assert!((out[q(110) * 2 + 1] - esperado).abs() < 1e-5);
    // item além do fim da fonte: silêncio, sem pânico
    let plan = MixPlan {
        duration_ms: 3_000,
        items: vec![item("r", 900, 0, 3_000)],
    };
    let out = render(&plan, &l, 0, 3_000, TAXA).unwrap();
    assert!(out[q(200) * 2..].iter().all(|&x| x == 0.0));
}

fn cadeia_reverb() -> CadeiaConfig {
    CadeiaConfig {
        versao: 1,
        efeitos: vec![EfeitoConfig::novo(
            "rev",
            TipoEfeito::Reverb(ReverbParams::default()),
        )],
    }
}

/// Voz sintética com 10 ms de silêncio nas bordas (as transições não a alteram).
fn voz_com_folga(segundos: f64) -> Vec<f32> {
    let mut v = vec![0.0; q(10)];
    v.extend(voz_sintetica(TAXA as f32, segundos, 3));
    v.extend(vec![0.0; q(10)]);
    v
}

#[test]
fn rnf_fx_11_efeitos_iguais_em_partes_e_inteiro() {
    let voz = voz_com_folga(1.0);
    let dur = (voz.len() as u64 * 1000) / TAXA as u64;
    let l = memoria(vec![("voz", mono(voz.clone()))]);
    let mut a = item("voz", 0, 300, dur);
    let mut camada = CadeiaConfig::default();
    camada.efeitos.push(EfeitoConfig::novo(
        "comp",
        TipoEfeito::Compressor(CompressorParams::default()),
    ));
    a.effects = vec![CadeiaConfig::tres_efeitos(), camada];
    a.mute_ranges = vec![(700, 760)];
    let plan = MixPlan {
        duration_ms: 3_000,
        items: vec![a.clone()],
    };
    let inteiro = render(&plan, &l, 0, 3_000, TAXA).unwrap();
    for cortes in [
        vec![0, 333, 1_000, 1_500, 3_000],
        vec![0, 301, 302, 2_000, 2_999, 3_000],
    ] {
        let partes = em_partes(&plan, &l, &cortes, TAXA);
        assert_eq!(partes, inteiro, "cortes {cortes:?}");
    }
    // os efeitos foram aplicados: difere do render sem efeitos
    let mut sem = a;
    sem.effects.clear();
    let seco = render(
        &MixPlan {
            duration_ms: 3_000,
            items: vec![sem],
        },
        &l,
        0,
        3_000,
        TAXA,
    )
    .unwrap();
    assert_ne!(seco, inteiro);
    // a cauda do reverb soa depois do fim do item
    let fim_item = q(300 + dur);
    let cauda: f32 = inteiro[fim_item * 2..(fim_item + q(200)) * 2]
        .iter()
        .map(|x| x.abs())
        .sum();
    assert!(cauda > 0.0, "cauda do reverb depois do fim do item");
}

#[test]
fn rnf_fx_11_render_usa_o_mesmo_processamento_da_exportacao_offline() {
    let voz = voz_com_folga(0.5);
    let dur = (voz.len() as u64 * 1000) / TAXA as u64;
    let l = memoria(vec![("voz", mono(voz.clone()))]);
    let mut a = item("voz", 0, 100, dur);
    a.effects = vec![cadeia_reverb()];
    let plan = MixPlan {
        duration_ms: 2_000,
        items: vec![a],
    };
    let out = render(&plan, &l, 0, 2_000, TAXA).unwrap();
    let referencia = render_offline(&cadeia_reverb(), TAXA as f32, &voz[..q(dur)]);
    let ini = q(100);
    for (k, &r) in referencia.iter().enumerate() {
        let t = ini + k;
        if t >= out.len() / 2 {
            break;
        }
        assert!((out[t * 2] - r).abs() < 1e-6, "quadro {k}");
        assert!((out[t * 2 + 1] - r).abs() < 1e-6, "quadro {k} (direito)");
    }
}

#[test]
fn rf_fx_01_estereo_com_efeitos_tem_uma_cadeia_por_canal() {
    // canal direito mudo: o efeito do esquerdo não vaza para o direito
    let voz = voz_com_folga(0.5);
    let estereo = Audio {
        sample_rate: TAXA,
        channels: 2,
        samples: voz.iter().flat_map(|&v| [v, 0.0]).collect(),
    };
    let dur = (voz.len() as u64 * 1000) / TAXA as u64;
    let l = memoria(vec![("st", estereo)]);
    let mut a = item("st", 0, 0, dur);
    a.effects = vec![cadeia_reverb()];
    let plan = MixPlan {
        duration_ms: 2_000,
        items: vec![a],
    };
    let out = render(&plan, &l, 0, 2_000, TAXA).unwrap();
    assert!(out.iter().skip(1).step_by(2).all(|&x| x == 0.0));
    assert!(out.iter().step_by(2).any(|&x| x.abs() > 0.01));
}

#[test]
fn render_erro_claro_para_fonte_ausente_e_trecho_vazio() {
    let l = memoria(vec![]);
    let plan = MixPlan {
        duration_ms: 1_000,
        items: vec![item("x", 0, 0, 1_000)],
    };
    let e = render(&plan, &l, 0, 1_000, TAXA).unwrap_err().to_string();
    assert!(e.contains("não está no projeto"), "{e}");
    // trecho que não toca o item não carrega a fonte
    let plan = MixPlan {
        duration_ms: 3_000,
        items: vec![item("x", 0, 2_000, 1_000)],
    };
    assert_eq!(
        render(&plan, &l, 0, 1_000, TAXA).unwrap().len(),
        q(1_000) * 2
    );
    assert!(render(&plan, &l, 500, 500, TAXA).unwrap().is_empty());
}

#[test]
fn rf_edt_03_peaks_da_forma_de_onda() {
    let mut s = vec![0.0f32; 1_000];
    s[10] = -0.5;
    s[990] = 2.0;
    let a = mono(s);
    let p = peaks(&a, 10);
    assert_eq!(p.len(), 10);
    assert_eq!(p[0], 0.5);
    assert_eq!(p[9], 1.0, "limitado a 1");
    assert!(p[1..9].iter().all(|&x| x == 0.0));
    // mais pontos que quadros
    assert_eq!(peaks(&mono(vec![0.25; 3]), 8).len(), 8);
    assert!(peaks(&a, 0).is_empty());
}
