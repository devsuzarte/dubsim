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

/// O item da camada A0 (áudio original inteiro, começa em 0).
fn a0(plano: &MixPlan) -> Option<&MixItem> {
    itens_da_fonte(plano, "original")
        .into_iter()
        .find(|i| i.start_ms == 0)
}

// ---------- regras de 01/12/2026: A0 é guia, não entra no vídeo final ----------

#[test]
fn rf_prj_06_a0_fica_fora_do_video_final() {
    let p = cena_com_takes();
    let plano = p.mix_plan(MixPurpose::Export);
    assert!(
        a0(&plano).is_none(),
        "o áudio original não vai para o vídeo final"
    );
    assert_eq!(itens_da_fonte(&plano, "fundo").len(), 1);
    assert_eq!(itens_da_fonte(&plano, "arq-t1").len(), 1);
    assert_eq!(itens_da_fonte(&plano, "arq-t2").len(), 1);
    // camada de personagem antiga: muda onde o take substitui a voz
    let voz = itens_da_fonte(&plano, "original")
        .into_iter()
        .find(|i| i.start_ms == 2_000)
        .unwrap();
    assert_eq!(voz.mute_ranges, vec![(2_000, 4_500)]);
    assert_eq!(voz.gain_db, -2.0, "clipe (+1) + camada (-3)");
}

#[test]
fn rf_prj_06_exportar_respeita_mudo_nao_solo_e_aparo_do_take() {
    let mut e = Editor::new(cena());
    let (mut t1, s1) = take("t1", "fala-1", 0, 6_000);
    t1.trim_in_ms = 500;
    t1.gain_db = 2.5;
    t1.effects = CadeiaConfig::tres_efeitos();
    e.add_take(t1, s1).unwrap();
    let mut p = e.project().clone();
    p.layers[2].muted = true;
    p.layers[1].solo = true;
    let plano = p.mix_plan(MixPurpose::Export);
    assert!(itens_da_fonte(&plano, "fundo").is_empty(), "mudo vale");
    let t = itens_da_fonte(&plano, "arq-t1");
    assert_eq!(
        (t[0].source_in_ms, t[0].start_ms, t[0].duration_ms),
        (500, 500, 6_000)
    );
    assert_eq!(t[0].gain_db, 2.5);
    assert_eq!(t[0].effects, vec![CadeiaConfig::tres_efeitos()]);
}

#[test]
fn rf_exp_08_estreia_sem_a0_e_com_solo() {
    let mut p = cena_com_takes();
    let plano = p.mix_plan(MixPurpose::Editor);
    assert!(a0(&plano).is_none());
    assert_eq!(
        plano.items.len(),
        4,
        "personagem antigo, fundo e dois takes"
    );
    p.layers[1].solo = true; // solo na Capitã
    let plano = p.mix_plan(MixPurpose::Editor);
    let fontes: Vec<_> = plano.items.iter().map(|i| i.source.as_str()).collect();
    assert_eq!(fontes, vec!["original", "arq-t1"]);
}

#[test]
fn rf_edt_06_editor_toca_a_cena_inteira_sem_takes() {
    let mut p = cena_com_takes();
    let plano = p.mix_plan(MixPurpose::Scene);
    assert_eq!(plano.items.len(), 3, "três clipes, nenhum take");
    assert!(plano.items.iter().all(|i| i.mute_ranges.is_empty()));
    p.layers[0].muted = true;
    let plano = p.mix_plan(MixPurpose::Scene);
    assert!(a0(&plano).is_none(), "mudo vale no editor");
    p.layers[0].muted = false;
    p.layers[2].solo = true;
    let plano = p.mix_plan(MixPurpose::Scene);
    assert_eq!(itens_da_fonte(&plano, "fundo").len(), 1);
    assert_eq!(plano.items.len(), 1, "solo vale no editor");
}

#[test]
fn rf_dub_04_voz_guia_ligada_toca_so_o_a0() {
    let p = cena_com_takes();
    let plano = p.mix_plan(MixPurpose::RecordingWithGuide {
        line: fid("fala-1"),
    });
    let orig = a0(&plano).expect("A0 toca como guia");
    // a cena original inteira: nada fica mudo por causa de takes (01/12/2026, tarde)
    assert!(orig.mute_ranges.is_empty());
    assert!(
        itens_da_fonte(&plano, "fundo").is_empty(),
        "A1+ não tocam com a guia"
    );
    assert!(
        itens_da_fonte(&plano, "arq-t1").is_empty(),
        "o take da própria fala nunca"
    );
    assert!(
        itens_da_fonte(&plano, "arq-t2").is_empty(),
        "nem o que já foi dublado em outras falas"
    );
}

#[test]
fn rf_dub_04_voz_guia_desligada_toca_a1_sem_a0() {
    let mut p = cena_com_takes();
    p.layers[2].muted = true; // mudo do editor não vale na gravação
    let plano = p.mix_plan(MixPurpose::Recording {
        line: fid("fala-1"),
    });
    assert!(a0(&plano).is_none());
    assert_eq!(itens_da_fonte(&plano, "fundo").len(), 1);
    assert!(itens_da_fonte(&plano, "arq-t1").is_empty());
    assert!(
        itens_da_fonte(&plano, "arq-t2").is_empty(),
        "takes não tocam na gravação"
    );
}

#[test]
fn rf_dub_13_ouvir_minha_voz_toca_o_take_com_as_camadas_de_fundo() {
    // revisão de 02/12/2026: "Ouvir minha voz" toca A1, A2… junto, sem o A0
    let mut p = cena_com_takes();
    let plano = p.mix_plan(MixPurpose::Take {
        take: dubsim_domain::TakeId::new("t2"),
    });
    assert!(a0(&plano).is_none(), "o áudio original não toca");
    assert_eq!(itens_da_fonte(&plano, "fundo").len(), 1, "A1 toca");
    assert_eq!(itens_da_fonte(&plano, "arq-t2").len(), 1);
    assert!(
        itens_da_fonte(&plano, "arq-t1").is_empty(),
        "nenhum outro take"
    );
    p.layers[2].muted = true;
    let plano = p.mix_plan(MixPurpose::Take {
        take: dubsim_domain::TakeId::new("t2"),
    });
    assert!(
        itens_da_fonte(&plano, "fundo").is_empty(),
        "camada muda fica de fora, como no vídeo final"
    );
}

#[test]
fn efeitos_da_faixa_f_e_da_fala_valem_para_a_gravacao() {
    let mut e = Editor::new(cena_com_takes());
    let reverb = CadeiaConfig::tres_efeitos();
    let mut so_um = CadeiaConfig::tres_efeitos();
    so_um.efeitos.truncate(1);
    let personagem = e
        .project()
        .lines
        .iter()
        .find(|l| l.id == fid("fala-2"))
        .unwrap()
        .character
        .clone();
    e.apply(Edit::SetCharacterEffects {
        character: personagem.clone(),
        effects: reverb.clone(),
    })
    .unwrap();
    e.apply(Edit::SetLineEffects {
        line: fid("fala-2"),
        effects: so_um.clone(),
    })
    .unwrap();
    let p = e.project().clone();
    for finalidade in [
        MixPurpose::Export,
        MixPurpose::Editor,
        MixPurpose::Take {
            take: dubsim_domain::TakeId::new("t2"),
        },
    ] {
        let plano = p.mix_plan(finalidade);
        let t = itens_da_fonte(&plano, "arq-t2");
        assert_eq!(
            t[0].effects,
            vec![so_um.clone(), reverb.clone()],
            "fala, depois personagem"
        );
    }
    let plano = p.mix_plan(MixPurpose::Export);
    assert!(
        itens_da_fonte(&plano, "arq-t1")[0].effects.is_empty(),
        "só a faixa F escolhida"
    );

    // cadeia vazia remove; excluir a fala leva os efeitos dela
    e.apply(Edit::SetCharacterEffects {
        character: personagem,
        effects: CadeiaConfig::default(),
    })
    .unwrap();
    assert!(e.project().character_effects.is_empty());
    e.apply(Edit::DeleteLine {
        line: fid("fala-2"),
    })
    .unwrap();
    assert!(e.project().line_effects.is_empty());
}

#[test]
fn rf_dub_04_ensaio_toca_so_o_a0() {
    let p = cena_com_takes();
    let plano = p.mix_plan(MixPurpose::Rehearsal {
        line: fid("fala-1"),
    });
    assert_eq!(plano.items.len(), 1);
    assert!(a0(&plano).unwrap().mute_ranges.is_empty());
}

#[test]
fn rf_dub_04_sem_a0_a_guia_toca_as_outras_camadas() {
    let mut p = cena();
    p.layers.remove(0);
    let plano = p.mix_plan(MixPurpose::RecordingWithGuide {
        line: fid("fala-1"),
    });
    assert_eq!(plano.items.len(), 2);
}

#[test]
fn rf_fx_01_efeitos_do_clipe_vem_da_camada() {
    let mut p = cena();
    p.layers[1].effects = CadeiaConfig::tres_efeitos();
    let plano = p.mix_plan(MixPurpose::Scene);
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
    let mut e = Editor::new(cena());
    let (t, s) = take("t1", "fala-1", 0, 4_000);
    e.add_take(t, s).unwrap();
    let mut p = e.project().clone();
    p.lines[0].start_ms = 100;
    let plano = p.mix_plan(MixPurpose::Editor);
    let mudo = plano
        .items
        .iter()
        .find(|i| !i.mute_ranges.is_empty())
        .expect("a voz do personagem fica muda onde o take entra");
    assert!(
        mudo.mute_ranges[0].0 >= mudo.start_ms,
        "a janela não sai do trecho nem da cena"
    );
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
    let plano = p.mix_plan(MixPurpose::Editor);
    let json = serde_json::to_value(&plano).unwrap();
    assert!(json["items"].as_array().is_some_and(|v| !v.is_empty()));
    let volta: MixPlan = serde_json::from_value(json).unwrap();
    assert_eq!(volta, plano);
    let finalidade = serde_json::to_value(MixPurpose::Recording { line: fid("f1") }).unwrap();
    assert_eq!(
        finalidade,
        serde_json::json!({"type": "recording", "line": "f1"})
    );
}
