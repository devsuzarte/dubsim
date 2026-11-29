//! Testes de persistência (RF-PRJ-01 a 05).

mod comum;

use std::fs;
use std::time::{Duration, SystemTime};

use comum::*;
use dubsim_project::*;

fn com_mtime(path: &std::path::Path, t: SystemTime) {
    let f = fs::File::options().write(true).open(path).unwrap();
    f.set_modified(t).unwrap();
}

/// Projeto editado: take movido, volumes alterados, take ativo e nota.
fn editado() -> Project {
    let mut e = Editor::new(cena());
    let (t, s) = take("t1", "fala-1", 0, 4_000);
    e.add_take(t, s).unwrap();
    e.apply(Edit::MoveTake {
        take: tid("t1"),
        start_ms: 120,
    })
    .unwrap();
    e.apply(Edit::SetLayerVolume {
        layer: lid("camada-3"),
        volume_db: -7.5,
    })
    .unwrap();
    e.apply(Edit::SetTakeGain {
        take: tid("t1"),
        gain_db: 1.25,
    })
    .unwrap();
    e.set_take_score(
        &tid("t1"),
        StoredScore {
            total: 91,
            rules_version: 1,
            components: [("sync".into(), 95), ("coverage".into(), 88)]
                .into_iter()
                .collect(),
            hint: "Ótimo ritmo.".into(),
        },
    )
    .unwrap();
    e.project().clone()
}

#[test]
fn rf_prj_01_salvar_e_reabrir_no_mesmo_estado() {
    let dir = tempfile::tempdir().unwrap();
    let pasta = dir.path().join("Ponte");
    let p = editado();
    save(&pasta, &p).unwrap();
    assert!(pasta.join(PROJECT_FILE).is_file());
    assert!(
        !pasta.join("projeto.json.tmp").exists(),
        "temporário removido pelo rename"
    );
    let lido = load(&pasta).unwrap();
    assert_eq!(lido, p);
    assert_eq!(lido.takes[0].start_ms, 120);
    assert_eq!(lido.takes[0].score.as_ref().unwrap().total, 91);
    assert_eq!(lido.active_takes.get(&fid("fala-1")), Some(&tid("t1")));
}

#[test]
fn rf_prj_01_abrir_pasta_sem_projeto() {
    let dir = tempfile::tempdir().unwrap();
    let err = load(dir.path()).unwrap_err();
    assert!(matches!(err, PersistError::NotFound { .. }));
    assert!(err.to_string().contains("Não foi encontrado"));
}

#[test]
fn rf_prj_03_gravacao_interrompida_nao_corrompe_o_projeto() {
    let dir = tempfile::tempdir().unwrap();
    let p = cena();
    save(dir.path(), &p).unwrap();
    // Simula queda no meio de um salvamento: temporário pela metade.
    fs::write(
        dir.path().join("projeto.json.tmp"),
        b"{\"format_version\": 1, \"id\"",
    )
    .unwrap();
    assert_eq!(load(dir.path()).unwrap(), p);
    // O próximo salvamento sobrescreve o temporário e conclui.
    let p2 = editado();
    save(dir.path(), &p2).unwrap();
    assert_eq!(load(dir.path()).unwrap(), p2);
}

#[test]
fn rf_prj_03_arquivo_corrompido_e_informado() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(PROJECT_FILE), b"isto nao e json").unwrap();
    let err = load(dir.path()).unwrap_err();
    assert!(matches!(err, PersistError::Corrupt { .. }));
    assert!(err.to_string().contains("corrompido"));
    fs::write(dir.path().join(PROJECT_FILE), b"{\"name\": \"x\"}").unwrap();
    assert!(matches!(
        load(dir.path()).unwrap_err(),
        PersistError::Corrupt { .. }
    ));
}

#[test]
fn rf_prj_05_recusa_versao_futura() {
    let dir = tempfile::tempdir().unwrap();
    let mut v = serde_json::to_value(cena()).unwrap();
    v["format_version"] = serde_json::json!(FORMAT_VERSION + 1);
    v["campo_novo"] = serde_json::json!("de uma versão futura");
    let bytes = serde_json::to_vec_pretty(&v).unwrap();
    let path = dir.path().join(PROJECT_FILE);
    fs::write(&path, &bytes).unwrap();
    let err = load(dir.path()).unwrap_err();
    assert!(matches!(
        err,
        PersistError::FutureVersion { found, supported } if found == u64::from(FORMAT_VERSION) + 1 && supported == FORMAT_VERSION
    ));
    let msg = err.to_string();
    assert!(msg.contains("Atualize o aplicativo"), "{msg}");
    assert_eq!(fs::read(&path).unwrap(), bytes, "arquivo não foi alterado");
}

#[test]
fn rf_prj_05_versao_inexistente_e_recusada() {
    let dir = tempfile::tempdir().unwrap();
    let mut v = serde_json::to_value(cena()).unwrap();
    v["format_version"] = serde_json::json!(0);
    fs::write(
        dir.path().join(PROJECT_FILE),
        serde_json::to_vec(&v).unwrap(),
    )
    .unwrap();
    assert!(matches!(
        load(dir.path()).unwrap_err(),
        PersistError::UnknownVersion { found: 0, .. }
    ));
}

#[test]
fn rf_prj_02_autosave_nao_mexe_no_projeto_salvo() {
    let dir = tempfile::tempdir().unwrap();
    let p = cena();
    save(dir.path(), &p).unwrap();
    save_autosave(dir.path(), &editado()).unwrap();
    assert!(dir.path().join(AUTOSAVE_FILE).is_file());
    assert_eq!(load(dir.path()).unwrap(), p);
}

#[test]
fn rf_prj_03_recupera_autosave_mais_novo() {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &cena()).unwrap();
    let novo = editado();
    save_autosave(dir.path(), &novo).unwrap();
    let agora = SystemTime::now();
    com_mtime(
        &dir.path().join(PROJECT_FILE),
        agora - Duration::from_secs(60),
    );
    com_mtime(&dir.path().join(AUTOSAVE_FILE), agora);
    assert_eq!(recover(dir.path()).unwrap(), Some(novo));
}

#[test]
fn rf_prj_03_autosave_mais_velho_nao_e_oferecido() {
    let dir = tempfile::tempdir().unwrap();
    save_autosave(dir.path(), &editado()).unwrap();
    save(dir.path(), &cena()).unwrap();
    let agora = SystemTime::now();
    com_mtime(
        &dir.path().join(AUTOSAVE_FILE),
        agora - Duration::from_secs(60),
    );
    com_mtime(&dir.path().join(PROJECT_FILE), agora);
    assert_eq!(recover(dir.path()).unwrap(), None);
}

#[test]
fn rf_prj_03_autosave_igual_ao_salvo_nao_e_oferecido() {
    let dir = tempfile::tempdir().unwrap();
    let p = editado();
    save(dir.path(), &p).unwrap();
    save_autosave(dir.path(), &p).unwrap();
    let agora = SystemTime::now();
    com_mtime(
        &dir.path().join(PROJECT_FILE),
        agora - Duration::from_secs(60),
    );
    com_mtime(&dir.path().join(AUTOSAVE_FILE), agora);
    assert_eq!(recover(dir.path()).unwrap(), None);
}

#[test]
fn rf_prj_03_autosave_corrompido_ou_ausente_nao_e_oferecido() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(recover(dir.path()).unwrap(), None);
    save(dir.path(), &cena()).unwrap();
    fs::write(
        dir.path().join(AUTOSAVE_FILE),
        b"{\"format_version\": 1, \"id\"",
    )
    .unwrap();
    let agora = SystemTime::now();
    com_mtime(
        &dir.path().join(PROJECT_FILE),
        agora - Duration::from_secs(60),
    );
    com_mtime(&dir.path().join(AUTOSAVE_FILE), agora);
    assert_eq!(recover(dir.path()).unwrap(), None);
}

#[test]
fn rf_prj_03_so_autosave_sem_projeto_salvo_e_recuperado() {
    let dir = tempfile::tempdir().unwrap();
    let p = editado();
    save_autosave(dir.path(), &p).unwrap();
    assert_eq!(recover(dir.path()).unwrap(), Some(p));
}
