//! Testes do editor: regras da timeline e desfazer/refazer (RF-EDT-*, RF-DUB-07).

mod comum;

use comum::*;
use dubsim_effects::CadeiaConfig;
use dubsim_project::*;

fn editor() -> Editor {
    Editor::new(cena())
}

// ---------- RF-EDT-10 importar ----------

#[test]
fn rf_edt_10_importar_cria_camada_audio_original() {
    let p = importado();
    assert_eq!(p.format_version, FORMAT_VERSION);
    assert_eq!(p.duration_ms, CENA_MS);
    assert_eq!(p.layers.len(), 1);
    let l = &p.layers[0];
    assert_eq!(l.name, "Áudio original");
    assert_eq!(l.kind, LayerKind::Original);
    assert_eq!(l.clips.len(), 1);
    let c = &l.clips[0];
    assert_eq!(
        (c.source.as_str(), c.source_in_ms, c.start_ms, c.duration_ms),
        ("original", 0, 0, CENA_MS)
    );
    assert!(p.characters.is_empty() && p.lines.is_empty() && p.takes.is_empty());
    assert_eq!(p.sources.len(), 1);
}

// ---------- RF-EDT-11 dividir ----------

#[test]
fn rf_edt_11_dividir_preserva_audio() {
    let mut e = editor();
    let antes = e.project().clone();
    e.apply(Edit::SplitClip {
        layer: lid("camada-1"),
        clip: cid("clipe-1"),
        at_ms: 12_000,
    })
    .unwrap();
    let clips = &camada(e.project(), "camada-1").clips;
    assert_eq!(clips.len(), 2);
    let (a, b) = (&clips[0], &clips[1]);
    assert_eq!((a.start_ms, a.duration_ms, a.source_in_ms), (0, 12_000, 0));
    assert_eq!(
        (b.start_ms, b.duration_ms, b.source_in_ms),
        (12_000, 18_000, 12_000)
    );
    assert_eq!(b.id.as_str(), "clipe-4", "id novo determinístico e único");
    assert_eq!(a.source, b.source);
    // Mesmo som: os dois pedaços cobrem exatamente o mesmo trecho do arquivo.
    let plano = e.project().mix_plan(MixPurpose::Editor);
    let originais: Vec<_> = plano
        .items
        .iter()
        .filter(|i| i.source.as_str() == "original" && i.start_ms != 2_000)
        .map(|i| (i.source_in_ms, i.start_ms, i.duration_ms))
        .collect();
    assert_eq!(originais, vec![(0, 0, 12_000), (12_000, 12_000, 18_000)]);
    // Desfazer reproduz exatamente o clipe original.
    assert!(e.undo());
    assert_eq!(e.project(), &antes);
}

#[test]
fn rf_edt_11_dividir_so_dentro_do_clipe() {
    let mut e = editor();
    for at in [2_000, 4_500, 1_000, 20_000] {
        let err = e
            .apply(Edit::SplitClip {
                layer: lid("camada-2"),
                clip: cid("clipe-2"),
                at_ms: at,
            })
            .unwrap_err();
        assert!(matches!(err, EditError::SplitOutsideClip { .. }), "{at}");
        assert!(err.to_string().contains("dentro do clipe"));
    }
    assert!(!e.can_undo(), "edição recusada não entra no histórico");
}

// ---------- RF-EDT-07 desfazer/refazer ----------

#[test]
fn rf_edt_07_desfazer_100_passos() {
    let mut e = editor();
    let inicial = e.project().clone();
    let mut estados = vec![inicial.clone()];
    for i in 0..150u64 {
        e.apply(Edit::SetLayerVolume {
            layer: lid("camada-3"),
            volume_db: -(i as f32) - 1.0,
        })
        .unwrap();
        estados.push(e.project().clone());
    }
    for passo in 0..150 {
        assert!(e.undo(), "passo {passo} de desfazer");
        assert_eq!(e.project(), &estados[149 - passo]);
    }
    assert!(!e.can_undo());
    assert_eq!(e.project(), &inicial);
    for estado in &estados[1..] {
        assert!(e.redo());
        assert_eq!(e.project(), estado);
    }
    assert!(!e.can_redo());
}

#[test]
fn rf_edt_07_historico_limitado_guarda_ao_menos_100() {
    const { assert!(UNDO_LIMIT >= 100) };
    let mut e = editor();
    for i in 0..(UNDO_LIMIT + 20) {
        e.apply(Edit::SetLayerVolume {
            layer: lid("camada-3"),
            volume_db: -(i as f32) - 1.0,
        })
        .unwrap();
    }
    let mut n = 0;
    while e.undo() {
        n += 1;
    }
    assert_eq!(n, UNDO_LIMIT);
}

#[test]
fn rf_edt_07_nova_edicao_descarta_refazer() {
    let mut e = editor();
    e.apply(Edit::SetLayerMute {
        layer: lid("camada-3"),
        muted: true,
    })
    .unwrap();
    assert!(e.undo());
    assert!(e.can_redo());
    e.apply(Edit::SetLayerSolo {
        layer: lid("camada-3"),
        solo: true,
    })
    .unwrap();
    assert!(!e.can_redo());
    assert!(!e.redo());
}

#[test]
fn rf_edt_07_edicao_sem_efeito_nao_entra_no_historico() {
    let mut e = editor();
    e.apply(Edit::SetLayerMute {
        layer: lid("camada-3"),
        muted: false,
    })
    .unwrap();
    assert!(!e.can_undo());
    assert!(!e.is_dirty());
}

#[test]
fn rf_edt_07_desfazer_movimento_de_take() {
    let mut e = editor();
    let (t, s) = take("t1", "fala-1", 0, 4_000);
    e.add_take(t, s).unwrap();
    e.apply(Edit::MoveTake {
        take: tid("t1"),
        start_ms: 30,
    })
    .unwrap();
    assert_eq!(e.project().takes[0].start_ms, 30);
    assert!(e.undo());
    assert_eq!(e.project().takes[0].start_ms, 0);
}

// ---------- RF-EDT-04 mover ----------

#[test]
fn rf_edt_04_mover_take_passos_de_10_ms() {
    let mut e = editor();
    let (t, s) = take("t1", "fala-1", 1_000, 4_000);
    e.add_take(t, s).unwrap();
    for _ in 0..3 {
        let atual = e.project().takes[0].start_ms;
        e.apply(Edit::MoveTake {
            take: tid("t1"),
            start_ms: atual + 10,
        })
        .unwrap();
    }
    assert_eq!(e.project().takes[0].start_ms, 1_030);
}

#[test]
fn rf_edt_04_mover_take_encaixa_no_limite_da_cena() {
    let mut e = editor();
    let (mut t, s) = take("t1", "fala-1", 1_000, 4_000);
    t.trim_in_ms = 500;
    t.duration_ms = 3_000;
    e.add_take(t, s).unwrap();
    e.apply(Edit::MoveTake {
        take: tid("t1"),
        start_ms: 99_000,
    })
    .unwrap();
    let t = &e.project().takes[0];
    assert_eq!(
        t.start_ms + t.trim_in_ms,
        CENA_MS,
        "início audível para no fim da cena"
    );
    e.apply(Edit::MoveTake {
        take: tid("t1"),
        start_ms: 0,
    })
    .unwrap();
    assert_eq!(e.project().takes[0].start_ms, 0);
}

#[test]
fn rf_edt_04_mover_clipe_encaixa_no_limite_da_cena() {
    let mut e = editor();
    e.apply(Edit::MoveClip {
        layer: lid("camada-2"),
        clip: cid("clipe-2"),
        to_layer: lid("camada-2"),
        start_ms: 50_000,
    })
    .unwrap();
    assert_eq!(camada(e.project(), "camada-2").clips[0].start_ms, CENA_MS);
}

// ---------- RF-EDT-12 camadas por personagem ----------

#[test]
fn rf_edt_12_mover_clipe_para_camada_do_personagem() {
    let mut e = Editor::new(importado());
    e.apply(Edit::AddCharacter {
        name: "Capitã".into(),
    })
    .unwrap();
    // RF-EDT-18: o personagem já ganha a camada F dele, acima das camadas de áudio
    assert_eq!(e.project().layers[0].id.as_str(), "camada-2");
    assert_eq!(
        e.project().layers[0].kind,
        LayerKind::Character {
            character: pid("capita")
        }
    );
    e.apply(Edit::SplitClip {
        layer: lid("camada-1"),
        clip: cid("clipe-1"),
        at_ms: 5_000,
    })
    .unwrap();
    e.apply(Edit::SplitClip {
        layer: lid("camada-1"),
        clip: cid("clipe-2"),
        at_ms: 8_000,
    })
    .unwrap();
    e.apply(Edit::MoveClip {
        layer: lid("camada-1"),
        clip: cid("clipe-2"),
        to_layer: lid("camada-2"),
        start_ms: 5_000,
    })
    .unwrap();
    let p = e.project();
    let ids: Vec<_> = camada(p, "camada-1")
        .clips
        .iter()
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(ids, vec!["clipe-1", "clipe-3"]);
    let voz = &camada(p, "camada-2").clips;
    assert_eq!(voz.len(), 1);
    assert_eq!(
        (voz[0].source_in_ms, voz[0].start_ms, voz[0].duration_ms),
        (5_000, 5_000, 3_000)
    );
}

#[test]
fn rf_edt_12_mover_clipe_sobreposto_e_recusado() {
    let mut e = editor();
    let antes = e.project().clone();
    let err = e
        .apply(Edit::MoveClip {
            layer: lid("camada-2"),
            clip: cid("clipe-2"),
            to_layer: lid("camada-3"),
            start_ms: 1_000,
        })
        .unwrap_err();
    assert!(matches!(err, EditError::ClipOverlap { ref other, .. } if other.as_str() == "clipe-3"));
    assert!(err.to_string().contains("Fundo"));
    assert_eq!(e.project(), &antes, "recusada não altera o projeto");
    assert!(!e.can_undo());
}

#[test]
fn rf_edt_12_clipes_ficam_ordenados_por_inicio() {
    let mut e = editor();
    e.apply(Edit::AddLayer {
        name: "Extra".into(),
        kind: LayerKind::Background,
    })
    .unwrap();
    e.apply(Edit::SplitClip {
        layer: lid("camada-3"),
        clip: cid("clipe-3"),
        at_ms: 10_000,
    })
    .unwrap();
    // clipe-4 (10 s em diante) vai primeiro para a camada nova; depois clipe-3, que
    // começa antes e precisa entrar na frente.
    e.apply(Edit::MoveClip {
        layer: lid("camada-3"),
        clip: cid("clipe-4"),
        to_layer: lid("camada-4"),
        start_ms: 10_000,
    })
    .unwrap();
    e.apply(Edit::MoveClip {
        layer: lid("camada-3"),
        clip: cid("clipe-3"),
        to_layer: lid("camada-4"),
        start_ms: 0,
    })
    .unwrap();
    let starts: Vec<_> = camada(e.project(), "camada-4")
        .clips
        .iter()
        .map(|c| c.start_ms)
        .collect();
    assert_eq!(starts, vec![0, 10_000]);
    assert_eq!(e.project().validate().ok(), Some(()));
}

#[test]
fn rf_edt_12_camada_de_personagem_inexistente_e_recusada() {
    let mut e = editor();
    let err = e
        .apply(Edit::AddLayer {
            name: "Fantasma".into(),
            kind: LayerKind::Character {
                character: pid("fantasma"),
            },
        })
        .unwrap_err();
    assert_eq!(err, EditError::CharacterNotFound(pid("fantasma")));
    let err = e
        .apply(Edit::RenameLayer {
            layer: lid("camada-3"),
            name: "   ".into(),
        })
        .unwrap_err();
    assert_eq!(err, EditError::EmptyName);
}

// ---------- RF-EDT-05 aparar ----------

#[test]
fn rf_edt_05_aparar_clipe_limitado_ao_arquivo() {
    let mut e = editor();
    let err = e
        .apply(Edit::TrimClip {
            layer: lid("camada-2"),
            clip: cid("clipe-2"),
            source_in_ms: 29_000,
            start_ms: 2_000,
            duration_ms: 2_000,
        })
        .unwrap_err();
    assert!(matches!(err, EditError::BeyondSource { .. }));
    assert!(err.to_string().contains("fim do arquivo"));
    let err = e
        .apply(Edit::TrimClip {
            layer: lid("camada-2"),
            clip: cid("clipe-2"),
            source_in_ms: 2_000,
            start_ms: 2_000,
            duration_ms: 0,
        })
        .unwrap_err();
    assert_eq!(err, EditError::ZeroDuration);
    e.apply(Edit::TrimClip {
        layer: lid("camada-2"),
        clip: cid("clipe-2"),
        source_in_ms: 2_500,
        start_ms: 2_500,
        duration_ms: 1_000,
    })
    .unwrap();
    let c = &camada(e.project(), "camada-2").clips[0];
    assert_eq!(
        (c.source_in_ms, c.start_ms, c.duration_ms),
        (2_500, 2_500, 1_000)
    );
}

#[test]
fn rf_edt_05_aparar_take_e_recuperar_trecho() {
    let mut e = editor();
    let (t, s) = take("t1", "fala-1", 0, 6_000); // arquivo de 10 s
    e.add_take(t, s).unwrap();
    e.apply(Edit::TrimTake {
        take: tid("t1"),
        trim_in_ms: 0,
        duration_ms: 5_500,
    })
    .unwrap();
    e.apply(Edit::TrimTake {
        take: tid("t1"),
        trim_in_ms: 0,
        duration_ms: 10_000,
    })
    .unwrap();
    assert_eq!(e.project().takes[0].duration_ms, 10_000);
    let err = e
        .apply(Edit::TrimTake {
            take: tid("t1"),
            trim_in_ms: 500,
            duration_ms: 10_000,
        })
        .unwrap_err();
    assert!(matches!(err, EditError::BeyondSource { .. }));
    let err = e
        .apply(Edit::TrimTake {
            take: tid("t1"),
            trim_in_ms: 0,
            duration_ms: 0,
        })
        .unwrap_err();
    assert_eq!(err, EditError::ZeroDuration);
}

// ---------- RF-EDT-06 volume ----------

#[test]
fn rf_edt_06_volume_invalido_e_recusado() {
    let mut e = editor();
    for v in [f32::NAN, f32::INFINITY] {
        let err = e
            .apply(Edit::SetClipGain {
                layer: lid("camada-3"),
                clip: cid("clipe-3"),
                gain_db: v,
            })
            .unwrap_err();
        assert!(matches!(err, EditError::InvalidGain(_)));
    }
    e.apply(Edit::SetClipGain {
        layer: lid("camada-3"),
        clip: cid("clipe-3"),
        gain_db: -6.0,
    })
    .unwrap();
    assert_eq!(camada(e.project(), "camada-3").clips[0].gain_db, -6.0);
}

#[test]
fn rf_fx_01_efeitos_da_camada_e_do_take_sao_configuracao() {
    let mut e = editor();
    let (t, s) = take("t1", "fala-1", 0, 4_000);
    e.add_take(t, s).unwrap();
    e.apply(Edit::SetLayerEffects {
        layer: lid("camada-2"),
        effects: CadeiaConfig::tres_efeitos(),
    })
    .unwrap();
    e.apply(Edit::SetTakeEffects {
        take: tid("t1"),
        effects: CadeiaConfig::tres_efeitos(),
    })
    .unwrap();
    assert_eq!(camada(e.project(), "camada-2").effects.efeitos.len(), 3);
    assert_eq!(e.project().takes[0].effects.efeitos.len(), 3);
    assert!(e.undo() && e.undo());
    assert!(e.project().takes[0].effects.efeitos.is_empty());
}

// ---------- RF-EDT-13 excluir ----------

#[test]
fn rf_edt_13_excluir_camada_e_desfazer_restaura() {
    let mut e = editor();
    let antes = camada(e.project(), "camada-2").clone();
    e.apply(Edit::DeleteLayer {
        layer: lid("camada-2"),
    })
    .unwrap();
    assert!(e
        .project()
        .layers
        .iter()
        .all(|l| l.id.as_str() != "camada-2"));
    assert!(e
        .project()
        .sources
        .iter()
        .any(|s| s.id.as_str() == "original"));
    assert!(e.undo());
    assert_eq!(camada(e.project(), "camada-2"), &antes);
    assert_eq!(
        e.project().layers[1].id.as_str(),
        "camada-2",
        "mesma posição"
    );
}

#[test]
fn rf_edt_13_excluir_clipe_mantem_arquivo_de_origem() {
    let mut e = editor();
    e.apply(Edit::DeleteClip {
        layer: lid("camada-3"),
        clip: cid("clipe-3"),
    })
    .unwrap();
    assert!(camada(e.project(), "camada-3").clips.is_empty());
    assert!(e.project().sources.iter().any(|s| s.id.as_str() == "fundo"));
    let err = e
        .apply(Edit::DeleteClip {
            layer: lid("camada-3"),
            clip: cid("clipe-3"),
        })
        .unwrap_err();
    assert!(matches!(err, EditError::ClipNotFound { .. }));
}

// ---------- RF-EDT-14 falas e personagens ----------

#[test]
fn rf_edt_14_marcar_fala_gera_id_e_mantem_ordem() {
    let mut e = editor();
    e.apply(Edit::AddLine {
        character: pid("piloto"),
        start_ms: 1_000,
        end_ms: 1_800,
        text: "Atenção!".into(),
    })
    .unwrap();
    let p = e.project();
    assert_eq!(p.lines[0].id.as_str(), "fala-4");
    assert_eq!(p.lines[0].text, "Atenção!");
    let starts: Vec<_> = p.lines.iter().map(|l| l.start_ms).collect();
    assert_eq!(starts, vec![1_000, 2_000, 5_000, 8_000]);
}

#[test]
fn rf_edt_14_fala_alem_do_video_e_recusada() {
    let mut e = editor();
    let err = e
        .apply(Edit::AddLine {
            character: pid("capita"),
            start_ms: 29_000,
            end_ms: 31_000,
            text: String::new(),
        })
        .unwrap_err();
    assert_eq!(
        err,
        EditError::LineBeyondDuration {
            end_ms: 31_000,
            duration_ms: CENA_MS
        }
    );
    assert!(
        err.to_string().contains("00:30,000"),
        "indica o limite: {err}"
    );
    // terminar exatamente no fim é permitido
    e.apply(Edit::AddLine {
        character: pid("capita"),
        start_ms: 29_000,
        end_ms: CENA_MS,
        text: String::new(),
    })
    .unwrap();
}

#[test]
fn rf_edt_14_fala_que_termina_antes_de_comecar_e_recusada() {
    let mut e = editor();
    for (s, f) in [(5_000, 5_000), (5_000, 4_000)] {
        let err = e
            .apply(Edit::UpdateLine {
                line: fid("fala-2"),
                character: pid("piloto"),
                start_ms: s,
                end_ms: f,
                text: "x".into(),
            })
            .unwrap_err();
        assert!(matches!(err, EditError::LineEndsBeforeStart { .. }));
    }
}

#[test]
fn rf_edt_14_editar_fala_reordena() {
    let mut e = editor();
    e.apply(Edit::UpdateLine {
        line: fid("fala-1"),
        character: pid("piloto"),
        start_ms: 12_000,
        end_ms: 13_000,
        text: "novo".into(),
    })
    .unwrap();
    let ids: Vec<_> = e.project().lines.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, vec!["fala-2", "fala-3", "fala-1"]);
    assert_eq!(e.project().lines[2].character, pid("piloto"));
}

#[test]
fn rf_edt_14_fala_com_takes_nao_e_excluida() {
    let mut e = editor();
    let (t, s) = take("t1", "fala-2", 2_000, 2_000);
    e.add_take(t, s).unwrap();
    let err = e
        .apply(Edit::DeleteLine {
            line: fid("fala-2"),
        })
        .unwrap_err();
    assert_eq!(
        err,
        EditError::LineHasTakes {
            line: fid("fala-2"),
            count: 1
        }
    );
    e.apply(Edit::DeleteLine {
        line: fid("fala-1"),
    })
    .unwrap();
    assert_eq!(e.project().lines.len(), 2);
}

#[test]
fn rf_edt_14_personagem_id_sem_acentos_e_unico() {
    let mut e = editor();
    e.apply(Edit::AddCharacter {
        name: "  Capitã  ".into(),
    })
    .unwrap();
    e.apply(Edit::AddCharacter {
        name: "Capitá".into(),
    })
    .unwrap();
    e.apply(Edit::AddCharacter {
        name: "Dona Conceição".into(),
    })
    .unwrap();
    let ids: Vec<_> = e
        .project()
        .characters
        .iter()
        .map(|c| (c.id.as_str(), c.name.as_str()))
        .collect();
    assert_eq!(
        ids,
        vec![
            ("capita", "Capitã"),
            ("piloto", "Piloto"),
            ("capita-2", "Capitã"),
            ("capita-3", "Capitá"),
            ("dona-conceicao", "Dona Conceição"),
        ]
    );
    e.apply(Edit::RenameCharacter {
        character: pid("capita-2"),
        name: "Imediata".into(),
    })
    .unwrap();
    assert_eq!(
        e.project().characters[2].id.as_str(),
        "capita-2",
        "id não muda"
    );
    assert_eq!(e.project().characters[2].name, "Imediata");
}

#[test]
fn rf_edt_14_excluir_personagem_leva_as_falas_e_mantem_o_audio() {
    let mut e = editor();
    let falas_antes = e.project().lines.len();
    let camadas_antes = e.project().layers.len();
    e.apply(Edit::DeleteCharacter {
        character: pid("piloto"),
    })
    .unwrap();
    let p = e.project();
    assert!(p.characters.iter().all(|c| c.id.as_str() != "piloto"));
    assert_eq!(p.lines.len(), falas_antes - 1, "a fala do piloto saiu");
    assert!(p.lines.iter().all(|l| l.character.as_str() != "piloto"));
    // a camada do piloto vira áudio comum: a voz continua na cena
    assert_eq!(p.layers.len(), camadas_antes);
    assert!(p.layers.iter().all(
        |l| !matches!(&l.kind, LayerKind::Character { character } if character.as_str() == "piloto")
    ));
    // desfazer traz tudo de volta
    assert!(e.undo());
    assert_eq!(e.project().lines.len(), falas_antes);
}

// ---------- RF-EDT-18 a fala é o clipe na camada do personagem ----------

#[test]
fn rf_edt_18_marcar_fala_leva_o_trecho_para_a_camada_do_personagem() {
    let mut e = Editor::new(importado());
    e.apply(Edit::AddCharacter {
        name: "Ogro".into(),
    })
    .unwrap();
    e.apply(Edit::AddCharacter {
        name: "Cavaleira".into(),
    })
    .unwrap();
    // F1 Ogro em cima de F2 Cavaleira, as duas acima do áudio
    let nomes: Vec<_> = e.project().layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(&nomes[..2], &["Ogro", "Cavaleira"]);
    let original = e.project().layers[2].id.clone();
    e.apply(Edit::MarkLine {
        layer: original.clone(),
        start_ms: 4_000,
        end_ms: 6_000,
        character: pid("ogro"),
        text: "Saia do meu pântano!".into(),
    })
    .unwrap();
    // falas sobrepostas de personagens diferentes podem existir
    e.apply(Edit::MarkLine {
        layer: original.clone(),
        start_ms: 6_000,
        end_ms: 9_000,
        character: pid("cavaleira"),
        text: String::new(),
    })
    .unwrap();
    let p = e.project();
    assert_eq!(p.lines.len(), 2);
    let ogro = &p.layers[0].clips;
    assert_eq!(ogro.len(), 1);
    assert_eq!(
        (ogro[0].start_ms, ogro[0].source_in_ms, ogro[0].duration_ms),
        (4_000, 4_000, 2_000)
    );
    assert_eq!(ogro[0].line.as_ref(), Some(&p.lines[0].id));
    // o áudio original ficou sem os dois trechos, que agora estão nas camadas F
    let resto: Vec<_> = camada(p, original.as_str())
        .clips
        .iter()
        .map(|c| (c.start_ms, c.start_ms + c.duration_ms))
        .collect();
    assert!(
        resto.iter().all(|&(s, f)| f <= 4_000 || s >= 9_000),
        "{resto:?}"
    );
    // mover o clipe move a fala
    let clipe = ogro[0].id.clone();
    let f1 = p.layers[0].id.clone();
    e.apply(Edit::MoveClip {
        layer: f1.clone(),
        clip: clipe.clone(),
        to_layer: f1.clone(),
        start_ms: 3_500,
    })
    .unwrap();
    let l = &e.project().lines[0];
    assert_eq!(
        (l.start_ms, l.end_ms, l.character.as_str()),
        (3_500, 5_500, "ogro")
    );
    // levar o clipe para a camada da Cavaleira troca o personagem da fala
    let f2 = e.project().layers[1].id.clone();
    e.apply(Edit::MoveClip {
        layer: f1.clone(),
        clip: clipe.clone(),
        to_layer: f2.clone(),
        start_ms: 1_000,
    })
    .unwrap();
    let l = e
        .project()
        .lines
        .iter()
        .find(|l| l.start_ms == 1_000)
        .unwrap();
    assert_eq!(l.character.as_str(), "cavaleira");
    // excluir o clipe exclui a fala
    e.apply(Edit::DeleteClip {
        layer: f2,
        clip: clipe,
    })
    .unwrap();
    assert_eq!(e.project().lines.len(), 1);
}

#[test]
fn rf_edt_18_marcar_fala_sem_audio_e_recusado() {
    let mut e = Editor::new(importado());
    e.apply(Edit::AddCharacter {
        name: "Ogro".into(),
    })
    .unwrap();
    let f1 = e.project().layers[0].id.clone();
    let err = e
        .apply(Edit::MarkLine {
            layer: f1,
            start_ms: 1_000,
            end_ms: 2_000,
            character: pid("ogro"),
            text: String::new(),
        })
        .unwrap_err();
    assert!(matches!(err, EditError::NoAudioInRange { .. }));
}

#[test]
fn rf_edt_19_faixa_de_audio_extra() {
    let mut e = Editor::new(importado());
    let fonte = MediaSource {
        id: SourceId::new("audio-1"),
        file: "midia/audio-1.wav".into(),
        duration_ms: 999_000,
        sample_rate: 48_000,
        channels: 2,
    };
    let camada_id = e.add_audio_layer(fonte, "Instrumental").unwrap();
    let p = e.project();
    let c = camada(p, camada_id.as_str());
    assert_eq!(c.kind, LayerKind::Background);
    assert_eq!(c.clips.len(), 1);
    assert_eq!(
        c.clips[0].duration_ms, p.duration_ms,
        "corta no fim da cena"
    );
    assert!(e.undo());
    assert!(e.project().layers.iter().all(|l| l.id != camada_id));
}

// ---------- RF-EDT-03 / RF-DUB-07 takes ----------

#[test]
fn rf_dub_07_take_novo_vira_o_ativo() {
    let mut e = editor();
    let (t1, s1) = take("t1", "fala-1", 0, 4_000);
    let (t2, s2) = take("t2", "fala-1", 0, 4_000);
    e.add_take(t1, s1).unwrap();
    assert_eq!(
        e.project().active_takes.get(&fid("fala-1")),
        Some(&tid("t1"))
    );
    e.add_take(t2, s2).unwrap();
    assert_eq!(
        e.project().active_takes.get(&fid("fala-1")),
        Some(&tid("t2"))
    );
    assert!(e
        .project()
        .sources
        .iter()
        .any(|s| s.id.as_str() == "arq-t2"));
    assert!(!e.can_undo(), "take não entra no desfazer");
    assert!(e.is_dirty());
}

#[test]
fn rf_dub_07_take_invalido_e_recusado() {
    let mut e = editor();
    let (t, s) = take("t1", "fala-9", 0, 1_000);
    assert_eq!(
        e.add_take(t, s).unwrap_err(),
        EditError::LineNotFound(fid("fala-9"))
    );
    let (t, _) = take("t1", "fala-1", 0, 1_000);
    let outra = fonte("outra", 5_000);
    assert!(matches!(
        e.add_take(t, outra).unwrap_err(),
        EditError::SourceMismatch { .. }
    ));
    let (t, s) = take("t1", "fala-1", 0, 1_000);
    e.add_take(t.clone(), s.clone()).unwrap();
    assert_eq!(
        e.add_take(t, s).unwrap_err(),
        EditError::DuplicateTake(tid("t1"))
    );
}

#[test]
fn rf_dub_07_desfazer_nunca_remove_take() {
    let mut e = editor();
    e.apply(Edit::SetLayerVolume {
        layer: lid("camada-3"),
        volume_db: -4.0,
    })
    .unwrap();
    let (t, s) = take("t1", "fala-1", 0, 4_000);
    e.add_take(t, s).unwrap();
    assert!(e.undo());
    let p = e.project();
    assert_eq!(camada(p, "camada-3").volume_db, 0.0, "desfez o volume");
    assert_eq!(p.takes.len(), 1, "o take continua");
    assert_eq!(p.active_takes.get(&fid("fala-1")), Some(&tid("t1")));
    assert!(p.sources.iter().any(|s| s.id.as_str() == "arq-t1"));
    assert!(e.redo());
    assert_eq!(e.project().takes.len(), 1);
}

#[test]
fn rf_dub_07_desfazer_nao_volta_para_antes_da_fala_com_take() {
    let mut e = editor();
    e.apply(Edit::SetLayerMute {
        layer: lid("camada-3"),
        muted: true,
    })
    .unwrap();
    e.apply(Edit::AddLine {
        character: pid("piloto"),
        start_ms: 20_000,
        end_ms: 21_000,
        text: "Nova".into(),
    })
    .unwrap();
    let (t, s) = take("t1", "fala-4", 17_000, 5_000);
    e.add_take(t, s).unwrap();
    // O único passo que sobra é o que veio depois de criar a fala: nenhum.
    assert!(!e.can_undo());
    assert!(e.project().validate().is_ok());
}

#[test]
fn rf_edt_03_take_ativo_exige_take_da_mesma_fala() {
    let mut e = editor();
    let (t1, s1) = take("t1", "fala-1", 0, 4_000);
    let (t2, s2) = take("t2", "fala-1", 0, 4_000);
    let (t3, s3) = take("t3", "fala-2", 2_000, 2_000);
    e.add_take(t1, s1).unwrap();
    e.add_take(t2, s2).unwrap();
    e.add_take(t3, s3).unwrap();
    e.apply(Edit::SetActiveTake {
        line: fid("fala-1"),
        take: tid("t1"),
    })
    .unwrap();
    assert_eq!(
        e.project().active_takes.get(&fid("fala-1")),
        Some(&tid("t1"))
    );
    let err = e
        .apply(Edit::SetActiveTake {
            line: fid("fala-1"),
            take: tid("t3"),
        })
        .unwrap_err();
    assert!(matches!(err, EditError::TakeFromOtherLine { .. }));
    assert!(e.undo());
    assert_eq!(
        e.project().active_takes.get(&fid("fala-1")),
        Some(&tid("t2"))
    );
}

#[test]
fn rf_sco_04_nota_do_take_sobrevive_ao_desfazer() {
    let mut e = editor();
    let (t, s) = take("t1", "fala-1", 0, 4_000);
    e.add_take(t, s).unwrap();
    e.apply(Edit::SetTakeGain {
        take: tid("t1"),
        gain_db: 2.0,
    })
    .unwrap();
    let nota = StoredScore {
        total: 87,
        rules_version: 1,
        components: [("sync".to_string(), 90u8)].into_iter().collect(),
        hint: "Entre um pouco antes.".into(),
    };
    e.set_take_score(&tid("t1"), nota.clone()).unwrap();
    assert!(e.undo());
    assert_eq!(e.project().takes[0].gain_db, 0.0);
    assert_eq!(e.project().takes[0].score.as_ref(), Some(&nota));
    assert!(e.redo());
    assert_eq!(e.project().takes[0].score.as_ref(), Some(&nota));
    assert_eq!(
        e.set_take_score(&tid("tx"), nota).unwrap_err(),
        EditError::TakeNotFound(tid("tx"))
    );
}

// ---------- estado salvo ----------

#[test]
fn rf_prj_02_projeto_sujo_ate_salvar() {
    let mut e = editor();
    assert!(!e.is_dirty());
    e.apply(Edit::SetLayerMute {
        layer: lid("camada-1"),
        muted: true,
    })
    .unwrap();
    assert!(e.is_dirty());
    e.mark_saved();
    assert!(!e.is_dirty());
    e.undo();
    assert!(e.is_dirty());
    e.redo();
    assert!(!e.is_dirty());
}

#[test]
fn rf_edt_07_mensagens_de_erro_em_portugues() {
    let msgs = [
        EditError::LayerNotFound(lid("x")).to_string(),
        EditError::ZeroDuration.to_string(),
        EditError::EmptyName.to_string(),
        EditError::LineHasTakes {
            line: fid("fala-1"),
            count: 2,
        }
        .to_string(),
    ];
    assert_eq!(msgs[0], "A camada «x» não existe no projeto.");
    assert_eq!(msgs[1], "O trecho não pode ficar com duração zero.");
    assert_eq!(msgs[2], "O nome não pode ficar vazio.");
    assert!(msgs[3].contains("não pode ser excluída"));
}

// ---------- RF-EDT-17 recuperar parte do corte pela borda ----------

#[test]
fn rf_edt_17_borda_recupera_audio_cortado() {
    let mut e = editor();
    // divide em 12 s e em 15 s e apaga o pedaço do meio (o "corte")
    e.apply(Edit::SplitClip {
        layer: lid("camada-1"),
        clip: cid("clipe-1"),
        at_ms: 12_000,
    })
    .unwrap();
    e.apply(Edit::SplitClip {
        layer: lid("camada-1"),
        clip: cid("clipe-4"),
        at_ms: 15_000,
    })
    .unwrap();
    let meio = camada(e.project(), "camada-1").clips[1].id.clone();
    e.apply(Edit::DeleteClip {
        layer: lid("camada-1"),
        clip: meio,
    })
    .unwrap();
    // arrasta a borda direita do primeiro pedaço 1 s para a direita: volta 12–13 s do arquivo
    e.apply(Edit::TrimClip {
        layer: lid("camada-1"),
        clip: cid("clipe-1"),
        source_in_ms: 0,
        start_ms: 0,
        duration_ms: 13_000,
    })
    .unwrap();
    // arrasta a borda esquerda do último pedaço 1 s para a esquerda: volta 14–15 s do arquivo
    let ultimo = camada(e.project(), "camada-1").clips[1].clone();
    assert_eq!((ultimo.start_ms, ultimo.source_in_ms), (15_000, 15_000));
    e.apply(Edit::TrimClip {
        layer: lid("camada-1"),
        clip: ultimo.id.clone(),
        source_in_ms: 14_000,
        start_ms: 14_000,
        duration_ms: ultimo.duration_ms + 1_000,
    })
    .unwrap();
    let clips = &camada(e.project(), "camada-1").clips;
    assert_eq!((clips[0].start_ms, clips[0].duration_ms), (0, 13_000));
    assert_eq!(
        (
            clips[1].start_ms,
            clips[1].source_in_ms,
            clips[1].duration_ms
        ),
        (14_000, 14_000, 16_000)
    );
    // não dá para passar por cima do vizinho
    let err = e.apply(Edit::TrimClip {
        layer: lid("camada-1"),
        clip: cid("clipe-1"),
        source_in_ms: 0,
        start_ms: 0,
        duration_ms: 14_500,
    });
    assert!(err.is_err());
}

// ---------- RF-DUB-12 nova rodada começa do zero ----------

#[test]
fn rf_dub_12_nova_rodada_descarta_os_takes() {
    let mut e = editor();
    let fontes_antes = e.project().sources.len();
    let (t, s) = take("t1", "fala-1", 0, 4_000);
    e.add_take(t, s).unwrap();
    e.apply(Edit::MoveTake {
        take: tid("t1"),
        start_ms: 30,
    })
    .unwrap();
    let arquivos = e.clear_takes();
    assert_eq!(arquivos.len(), 1, "o arquivo do take deixa de ser usado");
    let p = e.project();
    assert!(p.takes.is_empty() && p.active_takes.is_empty());
    assert_eq!(p.sources.len(), fontes_antes);
    // desfazer não traz o take de volta
    assert!(e.undo());
    assert!(e.project().takes.is_empty());
}
