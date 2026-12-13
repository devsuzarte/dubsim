//! Pacote de cena `.dub` (RF-PRJ-09 e RF-PRJ-10).

mod comum;

use std::fs;
use std::path::Path;

use comum::*;
use dubsim_project::*;

/// Grava na pasta os arquivos que o projeto referencia (conteúdo fictício).
fn materializar(dir: &Path, p: &Project) {
    for rel in p
        .sources
        .iter()
        .map(|s| s.file.clone())
        .chain(p.video.iter().map(|v| v.file.clone()))
    {
        let alvo = dir.join(&rel);
        fs::create_dir_all(alvo.parent().unwrap()).unwrap();
        fs::write(&alvo, format!("conteudo de {rel}")).unwrap();
    }
    save(dir, p).unwrap();
}

fn cena_com_take() -> Project {
    let mut p = cena();
    let (t, s) = take("t1", "fala-1", 1_000, 4_000);
    p.sources.push(s);
    p.active_takes.insert(t.line.clone(), t.id.clone());
    p.takes.push(t);
    p
}

#[test]
fn rf_prj_09_rf_prj_10_ida_e_volta_sem_gravacoes() {
    let t = tempfile::tempdir().unwrap();
    let origem = t.path().join("origem");
    let p = cena_com_take();
    materializar(&origem, &p);
    let arquivo = t.path().join("cena.dub");
    let m = exportar_pacote(&origem, &p, &arquivo, false).unwrap();
    assert!(!m.inclui_gravacoes);
    assert_eq!((m.personagens, m.falas), (2, p.lines.len()));
    assert_eq!(ler_manifesto(&arquivo).unwrap(), m);

    let destino = t.path().join("biblioteca").join("Ponte");
    let q = importar_pacote(&arquivo, &destino).unwrap();
    assert!(
        q.takes.is_empty() && q.active_takes.is_empty(),
        "sem gravações por padrão"
    );
    assert!(!q.sources.iter().any(|s| s.id.as_str() == "arq-t1"));
    assert_eq!(q.layers, p.layers);
    assert_eq!(q.lines, p.lines);
    assert_eq!(q.characters, p.characters);
    assert_eq!(
        fs::read_to_string(destino.join("video.mp4")).unwrap(),
        "conteudo de video.mp4"
    );
    assert!(destino.join("audio/fundo.wav").is_file());
    assert!(
        !destino.join("audio/arq-t1.wav").exists(),
        "gravação fica fora"
    );
    assert_eq!(load(&destino).unwrap(), q);
}

#[test]
fn rf_prj_09_inclui_gravacoes_quando_pedido() {
    let t = tempfile::tempdir().unwrap();
    let origem = t.path().join("origem");
    let p = cena_com_take();
    materializar(&origem, &p);
    let arquivo = t.path().join("com-takes.dub");
    exportar_pacote(&origem, &p, &arquivo, true).unwrap();
    let q = importar_pacote(&arquivo, &t.path().join("copia")).unwrap();
    assert_eq!(q, p);
    assert!(t.path().join("copia/audio/arq-t1.wav").is_file());
}

#[test]
fn rf_prj_09_arquivo_faltando_nao_gera_pacote() {
    let t = tempfile::tempdir().unwrap();
    let origem = t.path().join("origem");
    let p = cena();
    materializar(&origem, &p);
    fs::remove_file(origem.join("audio/fundo.wav")).unwrap();
    let arquivo = t.path().join("x.dub");
    let r = exportar_pacote(&origem, &p, &arquivo, false);
    assert!(matches!(r, Err(PacoteError::ArquivoFaltando(_))), "{r:?}");
    assert!(!arquivo.exists());
    assert!(!t.path().join("x.dub.parcial").exists());
}

#[test]
fn rf_prj_10_arquivo_que_nao_e_pacote_e_recusado_sem_sobras() {
    let t = tempfile::tempdir().unwrap();
    let falso = t.path().join("falso.dub");
    fs::write(&falso, b"nao sou zip").unwrap();
    let destino = t.path().join("destino");
    let r = importar_pacote(&falso, &destino);
    assert!(matches!(r, Err(PacoteError::Invalido { .. })), "{r:?}");
    assert!(!destino.exists());
}

#[test]
fn rf_prj_05_pacote_de_versao_futura_e_recusado() {
    use std::io::Write;
    let t = tempfile::tempdir().unwrap();
    let arquivo = t.path().join("futuro.dub");
    let mut z = zip::ZipWriter::new(fs::File::create(&arquivo).unwrap());
    z.start_file("dub.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(
        br#"{"formato":"dub","versao":99,"nome":"X","projeto_id":"x","inclui_gravacoes":false,"personagens":0,"falas":0,"duracao_ms":0}"#,
    )
    .unwrap();
    z.finish().unwrap();
    let r = importar_pacote(&arquivo, &t.path().join("d"));
    assert!(
        matches!(r, Err(PacoteError::VersaoFutura { encontrada: 99, .. })),
        "{r:?}"
    );
}

#[test]
fn rf_prj_14_a_capa_escolhida_vai_no_pacote() {
    let t = tempfile::tempdir().unwrap();
    let origem = t.path().join("origem");
    let p = cena();
    materializar(&origem, &p);
    fs::write(origem.join("capa.webp"), b"RIFF capa").unwrap();
    let arquivo = t.path().join("cena.dub");
    exportar_pacote(&origem, &p, &arquivo, false).unwrap();
    let destino = t.path().join("biblioteca").join("Ponte");
    importar_pacote(&arquivo, &destino).unwrap();
    assert_eq!(fs::read(destino.join("capa.webp")).unwrap(), b"RIFF capa");

    // sem capa, o pacote continua válido (e a cena usa o primeiro quadro do vídeo)
    let sem = t.path().join("sem-capa");
    materializar(&sem, &p);
    let arquivo2 = t.path().join("sem.dub");
    exportar_pacote(&sem, &p, &arquivo2, false).unwrap();
    let destino2 = t.path().join("biblioteca").join("Sem");
    importar_pacote(&arquivo2, &destino2).unwrap();
    assert!(!destino2.join("capa.webp").exists());
}

#[test]
fn rf_lan_17_estreia_so_com_as_gravacoes_monta_por_cima_da_cena() {
    let t = tempfile::tempdir().unwrap();
    // anfitrião: a cena com a gravação de todos
    let host = t.path().join("host");
    let p = cena_com_take();
    materializar(&host, &p);
    let arquivo = t.path().join("final.dub");
    let m = exportar_gravacoes(&host, &p, &arquivo).unwrap();
    assert!(m.so_gravacoes && m.inclui_gravacoes);
    // o pacote não leva o vídeo nem as mídias da cena
    let zip = zip::ZipArchive::new(fs::File::open(&arquivo).unwrap()).unwrap();
    let nomes: Vec<&str> = zip.file_names().collect();
    assert!(nomes.contains(&"audio/arq-t1.wav"), "{nomes:?}");
    assert!(!nomes.contains(&"video.mp4") && !nomes.contains(&"audio/fundo.wav"));

    // participante: já tem a cena (sem gravações) na biblioteca
    let base = t.path().join("biblioteca");
    let sem = dubsim_project::pacote::projeto_para_pacote(&p, false);
    materializar(&base, &sem);
    fs::remove_file(base.join("audio/arq-t1.wav")).ok();
    let destino = t.path().join("final");
    let q = aplicar_gravacoes(&arquivo, &base, &destino).unwrap();
    assert_eq!(q, p);
    assert!(destino.join("video.mp4").is_file());
    assert!(destino.join("audio/arq-t1.wav").is_file());
    // a cena da biblioteca continua sem gravações
    assert!(load(&base).unwrap().takes.is_empty());

    // pacote normal não serve aqui; de outra cena também não
    let normal = t.path().join("normal.dub");
    exportar_pacote(&host, &p, &normal, true).unwrap();
    assert!(aplicar_gravacoes(&normal, &base, &t.path().join("x")).is_err());
    assert!(!t.path().join("x").exists());
}
