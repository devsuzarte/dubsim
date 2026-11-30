//! Acréscimos da Frente A para a mixagem estéreo (contratos-mvp §3.2).

use dubsim_effects::compressor::CompressorParams;
use dubsim_effects::render::render_offline;
use dubsim_effects::sinais::voz_sintetica;
use dubsim_effects::{CadeiaConfig, CadeiaPorCanal, EfeitoConfig, TipoEfeito};

#[test]
fn rnf_fx_11_cadeia_por_canal_igual_a_cadeias_mono_independentes() {
    let taxa = 48_000.0;
    let cfg = CadeiaConfig::tres_efeitos();
    let esq = voz_sintetica(taxa, 1.0, 7);
    let dir = voz_sintetica(taxa, 1.0, 11);
    let n = esq.len();
    // intercalado, processado em blocos de 333 quadros
    let mut inter: Vec<f32> = (0..n).flat_map(|i| [esq[i], dir[i]]).collect();
    let mut est = CadeiaPorCanal::nova(&cfg, taxa, 2);
    for bloco in inter.chunks_mut(333 * 2) {
        est.processar_intercalado(bloco);
    }
    let lat = est.latencia();
    let ref_e = render_offline(&cfg, taxa, &esq);
    let ref_d = render_offline(&cfg, taxa, &dir);
    // a saída intercalada está atrasada em `lat` amostras; compara a parte comum
    for i in 0..(n - lat) {
        assert!((inter[(i + lat) * 2] - ref_e[i]).abs() < 1e-6, "esq {i}");
        assert!(
            (inter[(i + lat) * 2 + 1] - ref_d[i]).abs() < 1e-6,
            "dir {i}"
        );
    }
}

#[test]
fn rf_fx_03_tem_efeito_ativo_ignora_bypass_e_plugin_externo() {
    assert!(!CadeiaConfig::default().tem_efeito_ativo());
    let mut c = CadeiaConfig::default();
    let mut e = EfeitoConfig::novo("comp", TipoEfeito::Compressor(CompressorParams::default()));
    e.bypass = true;
    c.efeitos.push(e);
    assert!(!c.tem_efeito_ativo());
    c.efeitos[0].bypass = false;
    assert!(c.tem_efeito_ativo());
    assert!(CadeiaConfig::tres_efeitos().tem_efeito_ativo());
}
