//! Testes automáticos da validação V5 (C12/C14). Rodar com `cargo test --release`
//! para ver os números (`-- --nocapture`).

use dubsim_effects::autotune::{
    cents_para_freq, nota_mais_proxima, AutotuneParams, Escala, Tonica,
};
use dubsim_effects::cadeia::{Cadeia, CadeiaConfig, EfeitoConfig, TipoEfeito};
use dubsim_effects::compressor::CompressorParams;
use dubsim_effects::render::{
    diferenca_db, pico_diferenca_dbfs, render_blocos_variaveis, render_em_blocos, render_offline,
};
use dubsim_effects::reverb::ReverbParams;
use dubsim_effects::sinais::{
    cents_entre, medir_frequencia, senoide, tom_harmonico, voz_sintetica,
};
use dubsim_effects::yin::{Yin, YinConfig};
use dubsim_effects::{ganho_para_db, Processador};

const TAXA: f32 = 48_000.0;

fn fmt_db(d: f64) -> String {
    if d.is_infinite() {
        "-inf".into()
    } else {
        format!("{d:.1}")
    }
}

// ---------------------------------------------------------------- C14 / RNF-FX-11

#[test]
fn rnf_fx_11_c14_blocos_128_256_512_vs_offline_abaixo_de_60db() {
    let entrada = voz_sintetica(TAXA, 6.0, 42);
    let cfg = CadeiaConfig::tres_efeitos();
    let offline = render_offline(&cfg, TAXA, &entrada);
    for bloco in [128, 256, 512] {
        let tr = render_em_blocos(&cfg, TAXA, &entrada, bloco);
        let d = diferenca_db(&tr, &offline);
        println!(
            "C14 bloco {bloco}: diferença {} dB (pico {} dBFS)",
            fmt_db(d),
            fmt_db(pico_diferenca_dbfs(&tr, &offline))
        );
        assert!(d < -60.0, "bloco {bloco}: diferença {d} dB >= -60 dB");
    }
}

#[test]
fn rnf_fx_11_c14_blocos_variaveis_e_ordens_diferentes() {
    let entrada = voz_sintetica(TAXA, 4.0, 7);
    let mut cfg = CadeiaConfig::tres_efeitos();
    for ordem in 0..3 {
        cfg.efeitos.rotate_left(1);
        let offline = render_offline(&cfg, TAXA, &entrada);
        let var = render_blocos_variaveis(&cfg, TAXA, &entrada, 700, 1234 + ordem);
        let d = diferenca_db(&var, &offline);
        println!(
            "C14 blocos variáveis (1..700), ordem {ordem}: {} dB",
            fmt_db(d)
        );
        assert!(d < -60.0);
    }
}

// ---------------------------------------------------------------- teste nulo / RF-FX-03

#[test]
fn rf_fx_03_bypass_de_toda_a_cadeia_identico_amostra_a_amostra() {
    let entrada = voz_sintetica(TAXA, 3.0, 3);
    let mut cfg = CadeiaConfig::tres_efeitos();
    for e in cfg.efeitos.iter_mut() {
        e.bypass = true;
    }
    for bloco in [128, 256, 512] {
        let mut cadeia = Cadeia::nova(&cfg, TAXA);
        assert_eq!(cadeia.latencia(), 0);
        let mut buf = entrada.clone();
        for b in buf.chunks_mut(bloco) {
            cadeia.processar(b);
        }
        assert!(
            buf.iter()
                .zip(&entrada)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "bypass alterou o sinal (bloco {bloco})"
        );
    }
    let off = render_offline(&cfg, TAXA, &entrada);
    assert_eq!(off.len(), entrada.len());
    assert!(off
        .iter()
        .zip(&entrada)
        .all(|(a, b)| a.to_bits() == b.to_bits()));
}

#[test]
fn rf_fx_03_remover_efeitos_volta_ao_take_original() {
    let entrada = voz_sintetica(TAXA, 2.0, 5);
    let cfg = CadeiaConfig::default();
    let out = render_offline(&cfg, TAXA, &entrada);
    assert!(out
        .iter()
        .zip(&entrada)
        .all(|(a, b)| a.to_bits() == b.to_bits()));
}

// ---------------------------------------------------------------- autotune / RF-FX-02

fn autotune_max(tonica: Tonica, escala: Escala) -> CadeiaConfig {
    CadeiaConfig {
        versao: 1,
        efeitos: vec![EfeitoConfig::novo(
            "autotune",
            TipoEfeito::Autotune(AutotuneParams {
                tonica,
                escala,
                velocidade: 1.0,
                intensidade: 1.0,
                ..Default::default()
            }),
        )],
    }
}

/// Mede a frequência da saída entre 0,5 s e 1,5 s (regime) pela DFT e pelo YIN.
fn medir_saida(saida: &[f32], f_nota: f64) -> (f64, f64) {
    let trecho = &saida[(0.5 * TAXA) as usize..(1.5 * TAXA) as usize];
    let f_dft = medir_frequencia(trecho, TAXA, f_nota, 150.0);
    let mut yin = Yin::novo(YinConfig::padrao(TAXA));
    let n = yin.tamanho_segmento();
    let mut fs: Vec<f64> = trecho
        .windows(n)
        .step_by(2400)
        .filter_map(|w| yin.estimar(w).map(|e| e.freq))
        .collect();
    fs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let f_yin = fs.get(fs.len() / 2).copied().unwrap_or(0.0);
    (f_dft, f_yin)
}

#[test]
fn rf_fx_02_autotune_corrige_mais_menos_30_e_50_cents_para_do_maior() {
    // Notas de Dó maior cujos vizinhos cromáticos (±1 semitom) estão fora da escala,
    // de modo que ±50 cents não é ambíguo: Lá2, Lá3, Ré4, Sol4, Lá4.
    let notas_midi = [45, 57, 62, 67, 69];
    let cfg = autotune_max(Tonica::C, Escala::Maior);
    let mut pior: f64 = 0.0;
    for &midi in &notas_midi {
        let f_nota = cents_para_freq(midi as f64 * 100.0);
        for desvio in [-50.0, -30.0, 30.0, 50.0] {
            let f_in = f_nota * 2f64.powf(desvio / 1200.0);
            for (tipo, entrada) in [
                ("senoide", senoide(f_in, TAXA, 2.0, 0.5)),
                ("harmonico", tom_harmonico(f_in, TAXA, 2.0, 0.5)),
            ] {
                let saida = render_offline(&cfg, TAXA, &entrada);
                let (f_dft, f_yin) = medir_saida(&saida, f_nota);
                let erro = cents_entre(f_dft, f_nota);
                let erro_yin = cents_entre(f_yin, f_nota);
                println!(
                    "MIDI {midi} ({f_nota:.2} Hz) {desvio:+} cents {tipo:<9}: saída {f_dft:.3} Hz, erro DFT {erro:+.2} c, erro YIN {erro_yin:+.2} c"
                );
                assert!(
                    erro.abs() <= 5.0,
                    "MIDI {midi} {desvio:+} cents {tipo}: erro {erro:+.2} cents > ±5"
                );
                assert!(erro_yin.abs() <= 5.0, "YIN: erro {erro_yin:+.2} cents");
                pior = pior.max(erro.abs());
            }
        }
    }
    println!("pior erro (DFT): {pior:.2} cents");
}

#[test]
fn rf_fx_02_autotune_cromatico_e_menor() {
    // Cromática: Mi4 + 30 cents -> Mi4. Lá menor: Dó5 - 30 cents -> Dó5.
    for (tonica, escala, midi, desvio) in [
        (Tonica::C, Escala::Cromatica, 64, 30.0),
        (Tonica::A, Escala::Menor, 72, -30.0),
        (Tonica::D, Escala::Maior, 66, 40.0), // Fá#4 está em Ré maior
    ] {
        let f_nota = cents_para_freq(midi as f64 * 100.0);
        let f_in = f_nota * 2f64.powf(desvio / 1200.0);
        let saida = render_offline(
            &autotune_max(tonica, escala),
            TAXA,
            &senoide(f_in, TAXA, 2.0, 0.5),
        );
        let (f, _) = medir_saida(&saida, f_nota);
        let erro = cents_entre(f, f_nota);
        println!("{tonica:?} {escala:?} MIDI {midi} {desvio:+}: erro {erro:+.2} c");
        assert!(erro.abs() <= 5.0);
    }
}

#[test]
fn rf_fx_02_nota_ja_afinada_permanece() {
    let f = cents_para_freq(6900.0);
    let saida = render_offline(
        &autotune_max(Tonica::C, Escala::Maior),
        TAXA,
        &senoide(f, TAXA, 2.0, 0.5),
    );
    let (fm, _) = medir_saida(&saida, f);
    assert!(cents_entre(fm, f).abs() < 1.0);
}

#[test]
fn rf_fx_02_nota_mais_proxima_da_escala() {
    // Mi + 60 cents em Dó maior -> Fá; Fá# em Dó maior: equidistante, escolhe Fá ou Sol.
    assert_eq!(nota_mais_proxima(6460.0, Tonica::C, Escala::Maior), 6500.0);
    assert_eq!(nota_mais_proxima(6930.0, Tonica::C, Escala::Maior), 6900.0);
    assert_eq!(nota_mais_proxima(6950.0, Tonica::C, Escala::Maior), 6900.0);
    assert_eq!(
        nota_mais_proxima(6130.0, Tonica::C, Escala::Cromatica),
        6100.0
    );
}

#[test]
fn rf_fx_02_velocidade_menor_corrige_depois_de_deslizar() {
    let f_nota = cents_para_freq(6900.0);
    let f_in = f_nota * 2f64.powf(40.0 / 1200.0);
    let mut cfg = autotune_max(Tonica::C, Escala::Maior);
    if let TipoEfeito::Autotune(p) = &mut cfg.efeitos[0].tipo {
        p.velocidade = 0.5; // constante de tempo 150 ms
    }
    let saida = render_offline(&cfg, TAXA, &senoide(f_in, TAXA, 3.0, 0.5));
    let inicio = &saida[(0.05 * TAXA) as usize..(0.15 * TAXA) as usize];
    let fim = &saida[(2.0 * TAXA) as usize..(3.0 * TAXA) as usize];
    let e_ini = cents_entre(medir_frequencia(inicio, TAXA, f_nota, 150.0), f_nota);
    let e_fim = cents_entre(medir_frequencia(fim, TAXA, f_nota, 150.0), f_nota);
    println!("velocidade 0,5: erro no início {e_ini:+.1} c, no fim {e_fim:+.1} c");
    assert!(e_ini > 10.0, "deveria ainda estar deslizando no início");
    assert!(e_fim.abs() <= 5.0);
}

// ---------------------------------------------------------------- cadeia / RF-FX-01

#[test]
fn rf_fx_01_reordenar_muda_o_processamento() {
    let entrada = voz_sintetica(TAXA, 2.0, 11);
    let cfg_a = CadeiaConfig {
        versao: 1,
        efeitos: vec![
            EfeitoConfig::novo("c", TipoEfeito::Compressor(CompressorParams::default())),
            EfeitoConfig::novo("r", TipoEfeito::Reverb(ReverbParams::default())),
        ],
    };
    let mut cfg_b = cfg_a.clone();
    cfg_b.efeitos.reverse();
    let a = render_offline(&cfg_a, TAXA, &entrada);
    let b = render_offline(&cfg_b, TAXA, &entrada);
    assert!(
        diferenca_db(&a, &b) > -40.0,
        "ordem não deveria ser indiferente"
    );
}

#[test]
fn rf_fx_01_bypass_individual_preserva_parametros_no_json() {
    let mut cfg = CadeiaConfig::tres_efeitos();
    cfg.efeitos[0].bypass = true;
    let json = cfg.para_json();
    let volta = CadeiaConfig::de_json(&json).unwrap();
    assert_eq!(volta, cfg);
    assert!(json.contains("\"tipo\": \"autotune\""));
    assert!(json.contains("\"parametros\""));
    // Bypass do autotune = cadeia só com compressor + reverb.
    let entrada = voz_sintetica(TAXA, 1.0, 2);
    let com_bypass = render_offline(&cfg, TAXA, &entrada);
    let mut sem = cfg.clone();
    sem.efeitos.remove(0);
    assert_eq!(com_bypass, render_offline(&sem, TAXA, &entrada));
}

#[test]
fn adr_0010_formato_comporta_plugin_externo_sem_executa_lo() {
    let json = r#"{
      "versao": 1,
      "efeitos": [
        { "id": "fx-1", "tipo": "compressor", "parametros": { "limiar_db": -20.0 } },
        { "id": "fx-2", "tipo": "plugin_externo", "bypass": false,
          "parametros": { "formato": "clap", "identificador": "org.exemplo.afinador", "nome": "Afinador" },
          "estado": "AAECAw==" }
      ]
    }"#;
    let cfg = CadeiaConfig::de_json(json).unwrap();
    assert_eq!(cfg.efeitos[1].estado.as_deref(), Some("AAECAw=="));
    match &cfg.efeitos[0].tipo {
        TipoEfeito::Compressor(p) => {
            assert_eq!(p.limiar_db, -20.0);
            assert_eq!(p.razao, CompressorParams::default().razao); // padrão preenchido
        }
        outro => panic!("tipo inesperado {outro:?}"),
    }
    let cadeia = Cadeia::nova(&cfg, TAXA);
    assert_eq!(cadeia.avisos().len(), 1);
    assert_eq!(CadeiaConfig::de_json(&cfg.para_json()).unwrap(), cfg);
    assert!(CadeiaConfig::de_json(r#"{"versao":2,"efeitos":[]}"#).is_err());
}

// ---------------------------------------------------------------- sanidade dos efeitos

#[test]
fn compressor_nivel_em_regime_segue_a_curva() {
    // Senoide a -6 dBFS de pico, limiar -18, razão 4, sem joelho e sem ganho:
    // o detector atua no pico; nível de pico na saída ~ -18 + 12/4 = -15 dBFS.
    let cfg = CadeiaConfig {
        versao: 1,
        efeitos: vec![EfeitoConfig::novo(
            "c",
            TipoEfeito::Compressor(CompressorParams {
                limiar_db: -18.0,
                razao: 4.0,
                ganho_db: 0.0,
                ataque_ms: 1.0,
                liberacao_ms: 1000.0,
                joelho_db: 0.0,
            }),
        )],
    };
    let entrada = senoide(1000.0, TAXA, 2.0, 0.501);
    let out = render_offline(&cfg, TAXA, &entrada);
    let pico = out[(1.5 * TAXA) as usize..(2.0 * TAXA) as usize]
        .iter()
        .fold(0.0f32, |m, s| m.max(s.abs()));
    let db = ganho_para_db(pico);
    println!("compressor: pico de saída {db:.2} dBFS (esperado ~ -15)");
    assert!((db + 15.0).abs() < 1.0);
}

#[test]
fn reverb_tem_cauda_que_decai() {
    let mut impulso = vec![0.0f32; (0.1 * TAXA) as usize];
    impulso[0] = 1.0;
    let cfg = CadeiaConfig {
        versao: 1,
        efeitos: vec![EfeitoConfig::novo(
            "r",
            TipoEfeito::Reverb(ReverbParams {
                mistura: 1.0,
                ..Default::default()
            }),
        )],
    };
    let out = render_offline(&cfg, TAXA, &impulso);
    let energia = |a: usize, b: usize| out[a..b].iter().map(|s| s * s).sum::<f32>();
    let s = TAXA as usize;
    let e1 = energia(0, s / 2);
    let e2 = energia(s, s + s / 2);
    println!(
        "reverb: energia 0-0,5 s {e1:.3e}, 1-1,5 s {e2:.3e}, cauda {} amostras",
        out.len() - impulso.len()
    );
    assert!(e1 > 0.0 && e2 > 0.0 && e2 < e1 * 0.1);
    let fim = &out[out.len() - s / 10..];
    assert!(
        fim.iter().all(|x| x.abs() < 1e-3),
        "cauda não decaiu até o fim estimado"
    );
}

#[test]
fn yin_precisao_em_senoides() {
    let mut yin = Yin::novo(YinConfig::padrao(TAXA));
    let n = yin.tamanho_segmento();
    for f in [80.0, 110.0, 220.0, 440.0, 880.0] {
        let x = senoide(f, TAXA, 0.2, 0.5);
        let e = yin.estimar(&x[..n]).expect("vozeado");
        let erro = cents_entre(e.freq, f);
        println!("YIN {f} Hz: {:.3} Hz ({erro:+.3} c)", e.freq);
        assert!(erro.abs() < 1.0);
    }
    assert!(yin.estimar(&vec![0.0; n]).is_none());
}
