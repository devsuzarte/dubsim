//! Testes do plano de mixagem (RF-EDT-06, RF-EDT-12, RF-DUB-04, RF-PRJ-06).

mod comum;

use comum::*;
use dubsim_effects::CadeiaConfig;
use dubsim_project::*;

fn itens_da_fonte<'a>(plano: &'a MixPlan, fonte: &str) -> Vec<&'a MixItem> {
    plano
        .items
        .iter()
        .filter(|i| i.source.as_str() == fonte)
        .collect()
}

/// Cena com take t1 (fala-1, Capitã) e t2 (fala-2, Piloto), ambos ativos.
fn cena_com_takes() -> Project {
    let mut e = Editor::new(cena());
    let (t1, s1) = take("t1", "fala-1", 0, 6_000);
    let (t2, s2) = take("t2", "fala-2", 2_000, 5_000);
    e.add_take(t1, s1).unwrap();
    e.add_take(t2, s2).unwrap();
    e.project().clone()
}

#[test]
fn rf_edt_12_gravacao_silencia_camada_do_personagem() {
    let p = cena();
    let plano = p.mix_plan(MixPurpose::Recording {
        line: fid("fala-1"),
    });
    assert_eq!(plano.duration_ms, CENA_MS);
    // Original mudo na janela da fala com margem de 150 ms.
    let orig: Vec<_> = itens_da_fonte(&plano, "original")
        .into_iter()
        .filter(|i| i.start_ms == 0)
        .collect();
    assert_eq!(orig.len(), 1);
    assert_eq!(orig[0].mute_ranges, vec![(1_850, 4_650)]);
    // Camada da Capitã muda (recortada ao próprio clipe).
    let voz = itens_da_fonte(&plano, "original")
        .into_iter()
        .find(|i| i.start_ms == 2_000)
        .unwrap();
    assert_eq!(voz.mute_ranges, vec![(2_000, 4_500)]);
    // Fundo continua tocando, sem silêncio.
    let fundo = itens_da_fonte(&plano, "fundo");
    assert_eq!(fundo.len(), 1);
    assert!(fundo[0].mute_ranges.is_empty());
}

#[test]
fn rf_dub_04_gravacao_toca_takes_de_outras_falas_e_nao_o_proprio() {
    let p = cena_com_takes();
    let plano = p.mix_plan(MixPurpose::Recording {
        line: fid("fala-1"),
    });
    assert!(itens_da_fonte(&plano, "arq-t1").is_empty());
    assert_eq!(itens_da_fonte(&plano, "arq-t2").len(), 1);
    // Na gravação da fala do Piloto, a voz da Capitã só fica muda onde o take ativo
    // dela a substitui (fala 1), e o Original fica mudo na fala gravada.
    let plano = p.mix_plan(MixPurpose::Recording {
        line: fid("fala-2"),
    });
    let voz = itens_da_fonte(&plano, "original")
        .into_iter()
        .find(|i| i.start_ms == 2_000)
        .unwrap();
    assert_eq!(voz.mute_ranges, vec![(2_000, 4_500)]);
    let orig = itens_da_fonte(&plano, "original")
        .into_iter()
        .find(|i| i.start_ms == 0)
        .unwrap();
    assert!(orig.mute_ranges.contains(&(4_850, 6_650)));
}

#[test]
fn rf_dub_04_gravacao_ignora_mudo_e_solo_das_camadas() {
    let mut p = cena();
    p.layers[2].muted = true; // fundo mudo no editor
    p.layers[1].solo = true;
    let plano = p.mix_plan(MixPurpose::Recording {
        line: fid("fala-2"),
    });
    assert_eq!(itens_da_fonte(&plano, "fundo").len(), 1);
    assert_eq!(itens_da_fonte(&plano, "original").len(), 2);
}

#[test]
fn rf_dub_04_ensaio_toca_tudo_com_voz_original() {
    let mut p = cena_com_takes();
    p.layers[2].muted = true;
    let plano = p.mix_plan(MixPurpose::Rehearsal {
        line: fid("fala-1"),
    });
    assert_eq!(plano.items.len(), 3, "três clipes, nenhum take");
    assert!(plano.items.iter().all(|i| i.mute_ranges.is_empty()));
    assert!(itens_da_fonte(&plano, "arq-t1").is_empty());
}

#[test]
fn rf_prj_06_exportar_troca_voz_original_pelos_takes() {
    let mut p = cena();
    let mut e = Editor::new(p.clone());
    let (mut t1, s1) = take("t1", "fala-1", 0, 6_000);
    t1.trim_in_ms = 500;
    t1.gain_db = 2.5;
    t1.effects = CadeiaConfig::tres_efeitos();
    e.add_take(t1, s1).unwrap();
    p = e.project().clone();
    let plano = p.mix_plan(MixPurpose::Export);

    // Take ativo entra no plano com o aparo.
    let t = itens_da_fonte(&plano, "arq-t1");
    assert_eq!(t.len(), 1);
    assert_eq!(
        (t[0].source_in_ms, t[0].start_ms, t[0].duration_ms),
        (500, 500, 6_000)
    );
    assert_eq!(t[0].gain_db, 2.5);
    assert_eq!(t[0].effects, vec![CadeiaConfig::tres_efeitos()]);
    assert!(t[0].mute_ranges.is_empty());

    // Original mudo só na fala-1 (a do Piloto não tem take: voz original mantida).
    let orig = itens_da_fonte(&plano, "original")
        .into_iter()
        .find(|i| i.start_ms == 0)
        .unwrap();
    assert_eq!(orig.mute_ranges, vec![(1_850, 4_650)]);
    // Camada da Capitã muda na fala-1; a fala-3 não tem take e não está nesse clipe.
    let voz = itens_da_fonte(&plano, "original")
        .into_iter()
        .find(|i| i.start_ms == 2_000)
        .unwrap();
    assert_eq!(voz.mute_ranges, vec![(2_000, 4_500)]);
}

#[test]
fn rf_prj_06_personagem_sem_take_mantem_voz_original() {
    let p = cena();
    let plano = p.mix_plan(MixPurpose::Export);
    assert!(plano.items.iter().all(|i| i.mute_ranges.is_empty()));
    assert_eq!(plano.items.len(), 3);
}

#[test]
fn rf_prj_06_exportar_respeita_mudo_e_volume_nao_solo() {
    let mut p = cena_com_takes();
    p.layers[2].muted = true;
    p.layers[1].solo = true;
    let plano = p.mix_plan(MixPurpose::Export);
    assert!(itens_da_fonte(&plano, "fundo").is_empty(), "mudo vale");
    assert_eq!(itens_da_fonte(&plano, "original").len(), 2, "solo não vale");
    assert_eq!(itens_da_fonte(&plano, "arq-t2").len(), 1);
    let voz = itens_da_fonte(&plano, "original")
        .into_iter()
        .find(|i| i.start_ms == 2_000)
        .unwrap();
    assert_eq!(voz.gain_db, -2.0, "clipe (+1) + camada (-3)");
}

#[test]
fn rf_edt_06_editor_respeita_mudo_e_solo() {
    let mut p = cena_com_takes();
    let plano = p.mix_plan(MixPurpose::Editor);
    assert_eq!(plano.items.len(), 5, "três clipes e dois takes");
    // Na prévia, como na exportação, o take ativo substitui a voz original.
    assert!(plano.items.iter().any(|i| !i.mute_ranges.is_empty()));
    assert!(itens_da_fonte(&plano, "arq-t1")
        .iter()
        .all(|i| i.mute_ranges.is_empty()));

    p.layers[1].solo = true; // solo na Capitã
    let plano = p.mix_plan(MixPurpose::Editor);
    let fontes: Vec<_> = plano.items.iter().map(|i| i.source.as_str()).collect();
    assert_eq!(
        fontes,
        vec!["original", "arq-t1"],
        "só a camada em solo e o take da Capitã"
    );

    p.layers[1].solo = false;
    p.layers[0].muted = true;
    let plano = p.mix_plan(MixPurpose::Editor);
    assert_eq!(plano.items.len(), 4);
    assert!(plano
        .items
        .iter()
        .all(|i| i.start_ms != 0 || i.source.as_str() != "original"));
}

#[test]
fn rf_fx_01_efeitos_do_clipe_vem_da_camada() {
    let mut p = cena();
    p.layers[1].effects = CadeiaConfig::tres_efeitos();
    let plano = p.mix_plan(MixPurpose::Editor);
    let voz = itens_da_fonte(&plano, "original")
        .into_iter()
        .find(|i| i.start_ms == 2_000)
        .unwrap();
    assert_eq!(voz.effects, vec![CadeiaConfig::tres_efeitos()]);
    let fundo = itens_da_fonte(&plano, "fundo");
    assert!(fundo[0].effects.is_empty(), "cadeia vazia fica de fora");
}

#[test]
fn rf_edt_12_margem_nao_passa_dos_limites_da_cena() {
    let mut p = cena();
    p.lines[0].start_ms = 100;
    p.lines[2].end_ms = CENA_MS - 50;
    let plano = p.mix_plan(MixPurpose::Recording {
        line: fid("fala-1"),
    });
    let orig = &plano.items[0];
    assert_eq!(orig.mute_ranges[0].0, 0);
    let plano = p.mix_plan(MixPurpose::Recording {
        line: fid("fala-3"),
    });
    assert_eq!(plano.items[0].mute_ranges, vec![(7_850, CENA_MS)]);
}

#[test]
fn rf_prj_06_item_que_passa_do_fim_da_cena_e_cortado() {
    let mut e = Editor::new(cena());
    let (t, s) = take("t1", "fala-3", 29_000, 4_000);
    e.add_take(t, s).unwrap();
    let plano = e.project().mix_plan(MixPurpose::Export);
    let t = itens_da_fonte(&plano, "arq-t1");
    assert_eq!((t[0].start_ms, t[0].duration_ms), (29_000, 1_000));
}

#[test]
fn rf_dub_04_plano_serializa_em_json() {
    let p = cena_com_takes();
    let plano = p.mix_plan(MixPurpose::Recording {
        line: fid("fala-1"),
    });
    let json = serde_json::to_value(&plano).unwrap();
    assert_eq!(
        json["items"][0]["mute_ranges"][0],
        serde_json::json!([1850, 4650])
    );
    let volta: MixPlan = serde_json::from_value(json).unwrap();
    assert_eq!(volta, plano);
    let finalidade = serde_json::to_value(MixPurpose::Recording { line: fid("f1") }).unwrap();
    assert_eq!(
        finalidade,
        serde_json::json!({"type": "recording", "line": "f1"})
    );
}

#[test]
fn rf_dub_04_gravacao_com_guia_mantem_a_voz_original_da_fala() {
    let p = cena_com_takes();
    let sem = p.mix_plan(MixPurpose::Recording {
        line: fid("fala-1"),
    });
    let com = p.mix_plan(MixPurpose::RecordingWithGuide {
        line: fid("fala-1"),
    });
    let mudo = |plano: &MixPlan| -> u64 {
        plano
            .items
            .iter()
            .flat_map(|i| i.mute_ranges.iter().map(|(a, b)| b - a))
            .sum()
    };
    assert!(
        mudo(&com) < mudo(&sem),
        "com guia, a voz da fala gravada não fica muda"
    );
    // o take antigo da própria fala não toca em nenhum dos dois
    for plano in [&sem, &com] {
        assert!(itens_da_fonte(plano, "arq-t1").is_empty());
    }
}
