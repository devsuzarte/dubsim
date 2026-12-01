//! Testes de validação e conversão do projeto (RF-DUB-01, RF-DUB-02, RF-DUB-11).

mod comum;

use comum::*;
use dubsim_domain::{ScriptError, TakeId};
use dubsim_project::*;

#[test]
fn rf_dub_11_projeto_importado_sem_falas_e_recusado() {
    let errs = importado().validate().unwrap_err();
    assert_eq!(
        errs,
        vec![ProjectError::NoCharacters, ProjectError::NoLines]
    );
    assert!(errs[1].to_string().contains("marcar ao menos uma fala"));
}

#[test]
fn rf_dub_11_personagem_e_fala_tornam_o_projeto_jogavel() {
    let mut e = Editor::new(importado());
    e.apply(Edit::AddCharacter {
        name: "Capitã".into(),
    })
    .unwrap();
    assert_eq!(
        e.project().validate().unwrap_err(),
        vec![ProjectError::NoLines]
    );
    e.apply(Edit::AddLine {
        character: pid("capita"),
        start_ms: 5_000,
        end_ms: 8_000,
        text: "Liguem os motores!".into(),
    })
    .unwrap();
    assert_eq!(e.project().validate(), Ok(()));
    assert_eq!(cena().validate(), Ok(()));
}

#[test]
fn rf_dub_01_roteiro_usa_id_do_projeto() {
    let p = cena();
    let s = p.to_script();
    assert_eq!(s.scene.as_str(), "ponte");
    // versão = impressão digital do conteúdo (RF-LAN-14): muda quando a cena muda
    assert_eq!(s.version, p.revision());
    assert_eq!(s.version.len(), 16);
    let mut editada = p.clone();
    editada.lines[0].text.push('!');
    assert_ne!(editada.to_script().version, s.version);
    assert_eq!(s.name, p.name);
    assert_eq!(s.duration_ms, CENA_MS);
    assert_eq!(s.characters, p.characters);
    assert_eq!(s.lines, p.lines);
    assert_eq!(s.validate(), Ok(()));
}

#[test]
fn rf_dub_02_erros_do_roteiro_sao_repassados() {
    let mut p = cena();
    p.lines[2].end_ms = 31_000;
    p.characters[1].name = " ".into();
    let errs = p.validate().unwrap_err();
    assert!(
        errs.contains(&ProjectError::Script(ScriptError::LineBeyondDuration {
            line: fid("fala-3"),
            end_ms: 31_000,
            duration_ms: CENA_MS,
        }))
    );
    assert!(errs.iter().any(|e| matches!(
        e,
        ProjectError::Script(ScriptError::CharacterWithoutName { .. })
    )));
    assert!(errs
        .iter()
        .any(|e| e.to_string().contains("depois do fim do vídeo")));
}

#[test]
fn rf_edt_11_clipe_com_arquivo_inexistente_ou_alem_do_arquivo_e_invalido() {
    let mut p = cena();
    p.layers[2].clips[0].source = SourceId::new("sumiu");
    p.layers[1].clips[0].source_in_ms = 29_000;
    let errs = p.validate().unwrap_err();
    assert!(errs.contains(&ProjectError::ClipUnknownSource {
        layer: lid("camada-3"),
        clip: cid("clipe-3"),
        file: SourceId::new("sumiu"),
    }));
    assert!(errs.iter().any(
        |e| matches!(e, ProjectError::ClipBeyondSource { clip, .. } if clip.as_str() == "clipe-2")
    ));
    assert!(errs.iter().any(|e| e.to_string().contains("«sumiu»")));
}

#[test]
fn rf_edt_12_clipes_sobrepostos_e_ids_repetidos_sao_invalidos() {
    let mut p = cena();
    let mut extra = p.layers[1].clips[0].clone();
    extra.start_ms = 3_000;
    p.layers[1].clips.push(extra);
    let errs = p.validate().unwrap_err();
    assert!(errs.contains(&ProjectError::DuplicateClipId(cid("clipe-2"))));
    assert!(errs.contains(&ProjectError::ClipsOverlap {
        layer: lid("camada-2"),
        first: cid("clipe-2"),
        second: cid("clipe-2"),
    }));
}

#[test]
fn rf_edt_03_take_ativo_incoerente_e_invalido() {
    let mut p = cena();
    let (t, s) = take("t1", "fala-1", 0, 4_000);
    p.takes.push(t);
    p.sources.push(s);
    p.active_takes.insert(fid("fala-2"), TakeId::new("t1"));
    p.active_takes.insert(fid("fala-9"), TakeId::new("t1"));
    let errs = p.validate().unwrap_err();
    assert_eq!(errs.len(), 2);
    assert!(errs
        .iter()
        .all(|e| matches!(e, ProjectError::InvalidActiveTake { .. })));
}

#[test]
fn rf_dub_11_take_sem_fala_ou_sem_arquivo_e_invalido() {
    let mut p = cena();
    let (mut t, _) = take("t1", "fala-9", 0, 4_000);
    t.source = SourceId::new("nao-existe");
    p.takes.push(t);
    let errs = p.validate().unwrap_err();
    assert!(errs
        .iter()
        .any(|e| matches!(e, ProjectError::TakeUnknownLine { .. })));
    assert!(errs
        .iter()
        .any(|e| matches!(e, ProjectError::TakeUnknownSource { .. })));
}

#[test]
fn rf_edt_12_camada_de_personagem_inexistente_e_invalida() {
    let mut p = cena();
    p.layers[1].kind = LayerKind::Character {
        character: pid("fantasma"),
    };
    let errs = p.validate().unwrap_err();
    assert_eq!(
        errs,
        vec![ProjectError::LayerUnknownCharacter {
            layer: lid("camada-2"),
            character: pid("fantasma"),
        }]
    );
}
