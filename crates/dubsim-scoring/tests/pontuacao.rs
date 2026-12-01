//! Testes da pontuação com sinais sintéticos gerados no próprio teste
//! (tom senoidal no lugar da voz e ruído pseudoaleatório determinístico).

use std::collections::BTreeSet;

use dubsim_domain::ParticipantId;
use dubsim_project::StoredScore;
use dubsim_scoring::*;

const SR: u32 = 48_000;

/// Ruído uniforme determinístico com amplitude máxima `amp`.
fn noise(len_ms: u32, amp: f32, seed: u32) -> Vec<f32> {
    let n = (SR as u64 * len_ms as u64 / 1000) as usize;
    let mut x = seed.wrapping_mul(2_654_435_761) | 1;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x as f32 / u32::MAX as f32 * 2.0 - 1.0) * amp
        })
        .collect()
}

/// Soma um tom de `freq` Hz e amplitude `amp` entre `from_ms` e `to_ms`.
fn add_tone(buf: &mut [f32], from_ms: u32, to_ms: u32, freq: f32, amp: f32) {
    let a = (SR as u64 * from_ms as u64 / 1000) as usize;
    let b = ((SR as u64 * to_ms as u64 / 1000) as usize).min(buf.len());
    for (i, x) in buf.iter_mut().enumerate().take(b).skip(a) {
        *x += amp * (i as f32 * 2.0 * std::f32::consts::PI * freq / SR as f32).sin();
    }
}

/// Take de 4 s com ruído baixo e "voz" entre `from_ms` e `to_ms`.
fn take_com_voz(from_ms: u32, to_ms: u32, amp: f32) -> Vec<f32> {
    let mut buf = noise(4000, 0.001, 7);
    add_tone(&mut buf, from_ms, to_ms, 220.0, amp);
    buf
}

const JANELA: TakeWindow = TakeWindow {
    line_start_ms: 1000,
    line_end_ms: 3000,
};

// ---------------------------------------------------------------- RF-SCO-01

#[test]
fn rf_sco_01_mesmo_audio_mesma_nota() {
    let audio = take_com_voz(1150, 2900, 0.3);
    let rules = Rules::v1();
    let a = analyze_take(&audio, SR, JANELA, &rules);
    let b = analyze_take(&audio, SR, JANELA, &rules);
    assert_eq!(a, b, "nota e medidas idênticas");
    assert_eq!(score_take(&audio, SR, JANELA, &rules), a.score);
}

#[test]
fn rf_sco_01_silencio_cobertura_zero() {
    let rules = Rules::v1();
    for audio in [
        noise(4000, 0.001, 3),
        vec![0.0; SR as usize * 4],
        Vec::new(),
    ] {
        let s = score_take(&audio, SR, JANELA, &rules);
        assert!(!s.voice_detected);
        assert_eq!(s.coverage, 0);
        assert_eq!(s.total, 0);
        assert_eq!(s.hint, HINT_NO_VOICE);
        assert_eq!(s.hint, "Nenhuma fala detectada");
    }
}

#[test]
fn rf_sco_01_take_alinhado_vale_100() {
    let audio = take_com_voz(1000, 3000, 0.3);
    let s = score_take(&audio, SR, JANELA, &Rules::v1());
    assert!(s.voice_detected);
    assert_eq!(
        (s.sync, s.coverage, s.technical, s.total),
        (100, 100, 100, 100)
    );
    assert_eq!(s.hint, HINT_EXCELLENT);
}

#[test]
fn rf_sco_01_sincronia_cai_linearmente_com_o_atraso() {
    let rules = Rules::v1();
    let notas: Vec<u8> = [0u32, 200, 600, 1000]
        .iter()
        .map(|atraso| score_take(&take_com_voz(1000 + atraso, 3000, 0.3), SR, JANELA, &rules).sync)
        .collect();
    assert_eq!(notas[0], 100);
    assert!(
        notas.windows(2).all(|w| w[0] > w[1]),
        "cai sempre: {notas:?}"
    );
    // Entrada 1 s atrasada: borda inicial zerada; sobra a parte da borda final (30%).
    assert_eq!(notas[3], 30);
}

#[test]
fn rf_sco_01_ruido_de_fundo_alto_nao_conta_como_voz() {
    // Ruído em torno de -40 dBFS e voz em -13 dBFS.
    let mut audio = noise(4000, 0.0173, 11);
    add_tone(&mut audio, 1400, 3000, 220.0, 0.3);
    let a = analyze_take(&audio, SR, JANELA, &Rules::v1());
    assert!(a.score.voice_detected);
    assert_eq!(a.measurements.start_offset_ms, Some(400));
    assert_eq!(a.measurements.end_offset_ms, Some(0));
}

#[test]
fn rf_sco_01_estalo_curto_e_ignorado() {
    let mut audio = take_com_voz(1000, 3000, 0.3);
    // Estalo de 20 ms meio segundo antes da fala.
    add_tone(&mut audio, 500, 520, 1000.0, 0.5);
    let s = score_take(&audio, SR, JANELA, &Rules::v1());
    assert_eq!(s.sync, 100);
}

// ---------------------------------------------------------------- RF-SCO-02

#[test]
fn rf_sco_02_entrada_atrasada_dica() {
    let a = analyze_take(&take_com_voz(1400, 3000, 0.3), SR, JANELA, &Rules::v1());
    assert!(a.score.sync < 100, "sincronia reduzida");
    assert_eq!(a.measurements.start_offset_ms, Some(400));
    assert_eq!(a.score.hint, "Entrada 0,4 s atrasada");
}

#[test]
fn rf_sco_02_entrada_adiantada_dica() {
    let s = score_take(&take_com_voz(700, 3000, 0.3), SR, JANELA, &Rules::v1());
    assert_eq!(s.hint, "Entrada 0,3 s adiantada");
}

#[test]
fn rf_sco_02_final_atrasado_dica() {
    let s = score_take(&take_com_voz(1000, 3800, 0.3), SR, JANELA, &Rules::v1());
    assert_eq!(s.hint, "Final da fala 0,8 s atrasado");
}

#[test]
fn rf_sco_02_cobertura_parcial_dica() {
    let mut audio = noise(4000, 0.001, 5);
    add_tone(&mut audio, 1000, 1500, 220.0, 0.3);
    add_tone(&mut audio, 2500, 3000, 220.0, 0.3);
    let a = analyze_take(&audio, SR, JANELA, &Rules::v1());
    assert_eq!(a.score.sync, 100);
    assert!((a.measurements.coverage_fraction - 0.5).abs() < 1e-9);
    assert_eq!(a.score.coverage, 59);
    assert_eq!(
        a.score.hint,
        "Voz em só 50% da fala; mantenha a voz do início ao fim"
    );
}

#[test]
fn rf_sco_02_saturacao_dica() {
    let mut audio = noise(4000, 0.001, 9);
    let a = SR as usize;
    let b = (SR as usize) * 3;
    for (i, x) in audio.iter_mut().enumerate().take(b).skip(a) {
        // Onda quadrada em fundo de escala: tudo saturado.
        *x = if (i / 109) % 2 == 0 { 1.0 } else { -1.0 };
    }
    let s = score_take(&audio, SR, JANELA, &Rules::v1());
    assert!(s.technical < 50, "técnica baixa: {}", s.technical);
    assert!(
        s.hint.starts_with("Saturação em 100,0% das amostras"),
        "{}",
        s.hint
    );
}

#[test]
fn rf_sco_02_volume_baixo_dica() {
    // Tom com amplitude 0,01: cerca de -43 dBFS RMS.
    let s = score_take(&take_com_voz(1000, 3000, 0.01), SR, JANELA, &Rules::v1());
    assert!(s.voice_detected);
    assert_eq!((s.sync, s.coverage), (100, 100));
    assert_eq!(s.technical, 68);
    assert_eq!(s.hint, "Volume baixo (-43 dBFS); aproxime-se do microfone");
}

// ---------------------------------------------------------------- RF-SCO-03

#[test]
fn rf_sco_03_fala_pendente_conta_zero() {
    let r = Rules::v1();
    let s = scene_score(&[(2000, Some(80)), (2000, None)], &r);
    assert_eq!(s.total, 40);
    assert_eq!(s.grade, "D");
}

#[test]
fn rf_sco_03_media_ponderada_pela_duracao() {
    let r = Rules::v1();
    let s = scene_score(&[(1000, Some(100)), (3000, Some(60))], &r);
    assert_eq!(s.total, 70);
    assert_eq!(s.grade, "B");
    assert_eq!(scene_score(&[], &r).total, 0);
    assert_eq!(scene_score(&[(1000, Some(95))], &r).grade, "S");
}

// ---------------------------------------------------------------- RF-SCO-04

#[test]
fn rf_sco_04_resultado_guarda_versao() {
    let audio = take_com_voz(1400, 3000, 0.3);
    let v1 = score_take(&audio, SR, JANELA, &Rules::v1());
    let mut regras_v2 = Rules::v1();
    regras_v2.version = 2;
    regras_v2.weights = Weights {
        sync: 80,
        coverage: 10,
        technical: 10,
    };
    let v2 = score_take(&audio, SR, JANELA, &regras_v2);
    assert_eq!(v1.rules_version, 1);
    assert_eq!(v2.rules_version, 2);
    assert_ne!(v1.total, v2.total, "a mudança de pesos muda a nota");

    // O resultado guardado continua com a nota e a versão 1.
    let guardado = StoredScore::from(&v1);
    assert_eq!(guardado.rules_version, 1);
    assert_eq!(guardado.total, v1.total);
    let nomes: Vec<&str> = guardado.components.keys().map(String::as_str).collect();
    assert_eq!(nomes, vec!["coverage", "sync", "technical"]);
    assert_eq!(guardado.components["sync"], v1.sync);
    assert_eq!(guardado.hint, v1.hint);
}

#[test]
fn rf_sco_04_fixture_sintetica_nota_esperada() {
    // Fixture: voz 0,4 s atrasada, fim no lugar. Se as regras v1 mudarem, este
    // teste falha de propósito (ADR-0008).
    let a = analyze_take(&take_com_voz(1400, 3000, 0.3), SR, JANELA, &Rules::v1());
    // sincronia = 0,7 x 62,5 + 0,3 x 100 = 73,75; cobertura = 0,8 / 0,85 = 94,1.
    assert_eq!(
        (
            a.score.sync,
            a.score.coverage,
            a.score.technical,
            a.score.total
        ),
        (74, 94, 100, 85)
    );
}

// ---------------------------------------------------------------- RF-SCO-05

fn linha(duracao: u64, nota: Option<(u8, u8)>) -> LineResultInput {
    LineResultInput {
        duration_ms: duracao,
        score: nota.map(|(total, sync)| LineScore { total, sync }),
    }
}

#[test]
fn rf_sco_05_desafios_cumpridos() {
    let cena = SceneResultInput {
        lines: vec![linha(2000, Some((85, 90))), linha(1000, Some((75, 80)))],
    };
    let ds = challenges(&cena);
    assert_eq!(ds.len(), 3);
    assert!(ds.iter().all(|d| d.concluido), "{ds:?}");
    let ids: Vec<&str> = ds.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![CHALLENGE_SYNC, CHALLENGE_SCORE, CHALLENGE_COMPLETE]
    );
}

#[test]
fn rf_sco_05_fala_sem_take_e_sincronia_baixa() {
    let cena = SceneResultInput {
        lines: vec![linha(2000, Some((95, 70))), linha(500, None)],
    };
    let ds = challenges(&cena);
    let por_id = |id: &str| ds.iter().find(|d| d.id == id).unwrap().concluido;
    assert!(!por_id(CHALLENGE_SYNC));
    assert!(!por_id(CHALLENGE_COMPLETE));
    // 95 x 2000 / 2500 = 76 >= 70.
    assert!(por_id(CHALLENGE_SCORE));
    assert!(challenges(&SceneResultInput::default())
        .iter()
        .all(|d| !d.concluido));
}

#[test]
fn rf_sco_05_nota_guardada_vira_entrada_de_desafio() {
    let audio = take_com_voz(1000, 3000, 0.3);
    let nota = score_take(&audio, SR, JANELA, &Rules::v1());
    let guardada = StoredScore::from(&nota);
    assert_eq!(LineScore::from_stored(&guardada), LineScore::from(&nota));
}

// ---------------------------------------------------------------- RF-SCO-06/07/08

fn resultado(projeto: &str, nota: u8, desafios: u32, em_ms: u64) -> ResultEntry {
    let r = Rules::v1();
    ResultEntry {
        projeto: projeto.into(),
        nota,
        classificacao: r.grade_for(nota),
        em_ms,
        desafios_cumpridos: desafios,
    }
}

#[test]
fn rf_sco_06_varios_perfis_persistidos() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let ana = store.create("Ana").unwrap();
    let bia = store.create("  Bia  ").unwrap();
    assert_ne!(ana.id, bia.id);
    assert_eq!(bia.nome, "Bia");
    assert!(matches!(
        store.create("   "),
        Err(ScoringError::NomeInvalido { .. })
    ));

    let reaberto = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reaberto.list(), vec![ana.clone(), bia]);
    assert_eq!(reaberto.get(&ana.id), Some(ana));
    assert!(
        !dir.path().join("perfis.json.tmp").exists(),
        "temporário renomeado"
    );
}

#[test]
fn rf_sco_06_perfil_serializa_com_os_campos_da_interface() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let p = store.create("Ana").unwrap();
    store.record(&p.id, resultado("cena-x", 80, 1, 1)).unwrap();
    let v = serde_json::to_value(store.get(&p.id).unwrap()).unwrap();
    let campos: BTreeSet<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    let esperado: BTreeSet<&str> = [
        "id",
        "nome",
        "avatar",
        "avatar_original",
        "nivel",
        "xp",
        "xp_nivel_atual",
        "xp_proximo_nivel",
        "medalhas",
        "historico",
    ]
    .into_iter()
    .collect();
    assert_eq!(campos, esperado, "campos de Perfil em tipos/estudio.ts");
    let h: BTreeSet<&str> = v["historico"][0]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        h,
        ["projeto", "nota", "classificacao", "em_ms"]
            .into_iter()
            .collect(),
        "campos de ResultadoResumo"
    );
}

#[test]
fn rf_sco_06_arquivo_de_versao_futura_e_recusado() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join(PROFILES_FILE),
        r#"{"versao": 99, "proximo_id": 1, "perfis": []}"#,
    )
    .unwrap();
    assert!(matches!(
        ProfileStore::open(dir.path()),
        Err(ScoringError::VersaoFutura { encontrada: 99, .. })
    ));
}

#[test]
fn rf_sco_07_subir_de_nivel() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let p = store.create("Ana").unwrap();
    assert_eq!(
        (p.nivel, p.xp, p.xp_nivel_atual, p.xp_proximo_nivel),
        (1, 0, 0, 100)
    );
    // 20 (cena) + 9 x 5 (nota 90) + 3 x 25 (desafios) = 140 XP.
    let ganho = store.record(&p.id, resultado("cena-x", 90, 3, 10)).unwrap();
    assert_eq!(ganho.xp_ganho, 140);
    assert_eq!((ganho.nivel_antes, ganho.nivel_depois), (1, 2));
    assert!(ganho
        .medalhas_novas
        .contains(&MEDAL_FIRST_SCENE.to_string()));
    assert!(ganho.medalhas_novas.contains(&MEDAL_GRADE_S.to_string()));
    let p = store.get(&p.id).unwrap();
    assert_eq!(
        (p.nivel, p.xp, p.xp_nivel_atual, p.xp_proximo_nivel),
        (2, 140, 100, 300)
    );

    let ganho = store.record(&p.id, resultado("cena-x", 40, 0, 20)).unwrap();
    assert_eq!(ganho.xp_ganho, 40);
    assert_eq!((ganho.nivel_antes, ganho.nivel_depois), (2, 2));
    assert!(ganho.medalhas_novas.is_empty(), "medalha não se repete");
    assert!(matches!(
        store.record("perfil-99", resultado("x", 1, 0, 0)),
        Err(ScoringError::PerfilInexistente(_))
    ));
}

#[test]
fn rf_sco_08_melhor_nota() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let p = store.create("Ana").unwrap();
    for (i, nota) in [60u8, 82, 75].into_iter().enumerate() {
        store
            .record(&p.id, resultado("cena-x", nota, 0, i as u64))
            .unwrap();
    }
    store.record(&p.id, resultado("outra", 99, 0, 9)).unwrap();
    let p = ProfileStore::open(dir.path()).unwrap().get(&p.id).unwrap();
    assert_eq!(p.scores_over_time("cena-x"), vec![60, 82, 75]);
    assert_eq!(p.best_score("cena-x"), Some(82));
    assert_eq!(p.historico.len(), 4);
}

// ---------------------------------------------------------------- RF-SCO-09

#[test]
fn rf_sco_09_nota_por_participante_e_da_equipe() {
    let ana = ParticipantId::new("ana");
    let bia = ParticipantId::new("bia");
    let falas = vec![
        ScoredLine {
            participant: Some(ana.clone()),
            duration_ms: 1000,
            score: Some(80),
        },
        ScoredLine {
            participant: Some(bia.clone()),
            duration_ms: 2000,
            score: Some(90),
        },
        ScoredLine {
            participant: Some(ana.clone()),
            duration_ms: 1000,
            score: Some(60),
        },
    ];
    let r = multiplayer_scores(&falas, &Rules::v1());
    assert_eq!(r.team.total, 80);
    assert_eq!(r.participants[&ana].total, 70);
    assert_eq!(r.participants[&bia].total, 90);
    assert_eq!(r.participants[&bia].grade, "S");
}
