//! Testes do shell sem a janela: contrato dos nomes com a interface e fluxos do [`App`].

use super::app::{evento, App, Emissor, Pastas};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Guarda os eventos emitidos para conferência.
#[derive(Default)]
pub struct Gravador(pub Mutex<Vec<(String, serde_json::Value)>>);

impl Emissor for Gravador {
    fn emitir(&self, e: &str, v: serde_json::Value) {
        self.0.lock().unwrap().push((e.to_string(), v));
    }
}

fn nomes_do_bloco(ts: &str, bloco: &str) -> Vec<String> {
    let inicio = ts.find(bloco).expect("bloco no nucleo.ts");
    let resto = &ts[inicio..];
    let fim = resto.find("} as const").expect("fim do bloco");
    resto[..fim]
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            let (_, v) = l.split_once(": \"")?;
            Some(v.trim_end_matches("\",").trim_end_matches('"').to_string())
        })
        .collect()
}

/// Todo comando listado em `COMANDOS` (nucleo.ts) existe como `#[tauri::command]` registrado.
#[test]
fn contrato_comandos_da_interface_existem_no_rust() {
    let ts = include_str!("../../src/servicos/nucleo.ts");
    let rs = include_str!("lib.rs");
    let comandos = nomes_do_bloco(ts, "export const COMANDOS");
    assert!(comandos.len() >= 30, "comandos lidos: {comandos:?}");
    for c in comandos {
        assert!(
            rs.contains(&format!("comando!({c}(")),
            "comando `{c}` sem implementação"
        );
        assert!(
            rs.contains(&format!("            {c},")),
            "comando `{c}` fora do generate_handler"
        );
    }
}

#[test]
fn contrato_eventos_da_interface_batem_com_o_rust() {
    let ts = include_str!("../../src/servicos/nucleo.ts");
    let eventos = nomes_do_bloco(ts, "export const EVENTOS");
    let rust = [
        evento::RELOGIO,
        evento::NIVEL_ENTRADA,
        evento::GRAVACAO,
        evento::SESSAO,
        evento::PROJETO,
        evento::EXPORTACAO,
        evento::DISPOSITIVOS,
        evento::AVISO,
    ];
    let mut a = eventos.clone();
    a.sort();
    let mut b: Vec<String> = rust.iter().map(|s| s.to_string()).collect();
    b.sort();
    assert_eq!(a, b);
}

pub fn app_de_teste(dir: &Path) -> (Arc<App>, Arc<Gravador>) {
    let g = Arc::new(Gravador::default());
    let app = App::new(
        g.clone(),
        Pastas {
            projetos: dir.join("projetos"),
            dados: dir.join("dados"),
        },
    );
    (app, g)
}

#[test]
fn rf_sco_06_perfil_padrao_criado_na_primeira_vez() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = app_de_teste(dir.path());
    let p = app.perfil_atual().expect("perfil");
    assert_eq!(app.perfil_atual().unwrap().id, p.id);
    let novo = app.criar_perfil("Ana").unwrap();
    assert_eq!(app.perfil_atual().unwrap().id, novo.id);
}

#[test]
fn perfil_nome_generico_renomear_e_foto() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = app_de_teste(dir.path());
    let p = app.perfil_atual().unwrap();
    assert!(
        p.nome.starts_with("Dublador "),
        "nome inicial genérico: {}",
        p.nome
    );
    assert_eq!(app.renomear_perfil("  Benjamin ").unwrap().nome, "Benjamin");
    assert!(app.renomear_perfil("   ").is_err());

    // passo 1: a imagem escolhida é copiada (até 10 MB) para a pasta de dados
    let grande = dir.path().join("grande.png");
    std::fs::write(&grande, vec![0u8; 10 * 1024 * 1024 + 1]).unwrap();
    assert!(app.preparar_foto(&grande).unwrap_err().contains("10 MB"));
    let txt = dir.path().join("a.txt");
    std::fs::write(&txt, b"x").unwrap();
    assert!(app.preparar_foto(&txt).is_err());
    assert!(
        app.definir_foto(&txt, None, 0).is_err(),
        "só aceita a cópia preparada"
    );

    let gif = dir.path().join("eu.gif");
    std::fs::write(&gif, b"GIF89a").unwrap();
    let copia = app.preparar_foto(&gif).unwrap();
    let sem_recorte = app.definir_foto(Path::new(&copia), None, 0).unwrap();
    let foto = sem_recorte.avatar.clone().expect("foto");
    assert!(Path::new(&foto).exists() && foto.ends_with(".gif"));
    assert_eq!(sem_recorte.avatar_original.as_deref(), Some(copia.as_str()));

    // passo 2 com recorte e giro (precisa do FFmpeg)
    let Ok(ffmpeg) = dubsim_media::Ffmpeg::locate() else {
        return;
    };
    let png = dir.path().join("eu.png");
    let ok = std::process::Command::new(ffmpeg.ffmpeg_path())
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
        ])
        .arg("color=c=red:s=64x48")
        .args(["-frames:v", "1"])
        .arg(&png)
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        return;
    }
    let copia = app.preparar_foto(&png).unwrap();
    let r = dubsim_media::Recorte {
        x: 0,
        y: 8,
        w: 48,
        h: 48,
    };
    let recortada = app.definir_foto(Path::new(&copia), Some(r), 1).unwrap();
    let nova = recortada.avatar.clone().unwrap();
    assert!(nova.ends_with(".png"));
    let info = ffmpeg.probe(Path::new(&nova)).unwrap();
    let v = info.video.expect("imagem");
    assert_eq!((v.width, v.height), (256, 256));
    assert!(
        !Path::new(&foto).exists(),
        "a foto antiga sai da pasta de dados"
    );
}

#[test]
fn capa_da_cena_escolhida_ou_primeiro_quadro() {
    let dir = tempfile::tempdir().unwrap();
    let Some(mp4) = mp4_de_teste(dir.path(), 2) else {
        return;
    };
    let (app, _) = app_de_teste(dir.path());
    let aberto = app.importar_mp4(&mp4).unwrap();
    let capa = app.biblioteca()[0].capa.clone().expect("primeiro quadro");
    assert!(capa.ends_with(".miniatura.jpg") && Path::new(&capa).is_file());
    let img = dir.path().join("capa.webp");
    std::fs::write(&img, b"RIFF").unwrap();
    app.definir_capa(Path::new(&aberto.pasta), Some(&img))
        .unwrap();
    assert!(app.biblioteca()[0]
        .capa
        .clone()
        .unwrap()
        .ends_with("capa.webp"));
    app.definir_capa(Path::new(&aberto.pasta), None).unwrap();
    assert!(app.biblioteca()[0]
        .capa
        .clone()
        .unwrap()
        .ends_with(".miniatura.jpg"));
    assert!(
        app.definir_capa(dir.path(), None).is_err(),
        "só cenas da biblioteca"
    );
}

// ------------------------------------------------------------------ ponta a ponta

use dubsim_domain::{CharacterId, ParticipantId};
use dubsim_project::Edit;
use dubsim_session::{Command, SessionState};
use std::time::{Duration, Instant};

/// MP4 curto gerado com o FFmpeg do sistema (pula o teste se não houver FFmpeg).
fn mp4_de_teste(dir: &Path, segundos: u32) -> Option<std::path::PathBuf> {
    let f = dubsim_media::Ffmpeg::locate().ok()?;
    let destino = dir.join("Cena de teste.mp4");
    let d = segundos.to_string();
    let ok = std::process::Command::new(f.ffmpeg_path())
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
        ])
        .arg(format!("testsrc=size=160x120:rate=30:duration={d}"))
        .args(["-f", "lavfi", "-i"])
        .arg(format!("sine=frequency=330:sample_rate=48000:duration={d}"))
        .args(["-c:v", "mpeg4", "-c:a", "aac", "-shortest"])
        .arg(&destino)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    ok.then_some(destino)
}

/// Importa o MP4 e marca a Capitã com uma fala de 1,0 s a 2,0 s.
fn preparar_cena(app: &Arc<App>, mp4: &Path) {
    let aberto = app.importar_mp4(mp4).expect("importar");
    assert_eq!(aberto.projeto.layers.len(), 1, "só o Áudio original");
    app.aplicar(Edit::AddCharacter {
        name: "Capitã".into(),
    })
    .unwrap();
    app.aplicar(Edit::AddLine {
        character: CharacterId::new("capita"),
        start_ms: 1_000,
        end_ms: 2_000,
        text: "Segurem firme!".into(),
    })
    .unwrap();
}

fn esperar(limite: Duration, mut f: impl FnMut() -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < limite {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    false
}

/// Empurra voz sintética (tom de 220 Hz) na entrada virtual enquanto o relógio roda.
fn falar(entrada: dubsim_audio::VirtualInput, ms: u64) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let bloco = 480; // 10 ms
        let mut n = 0u64;
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(ms) {
            let amostras: Vec<f32> = (0..bloco)
                .map(|i| {
                    let k = (n + i as u64) as f32;
                    0.3 * (2.0 * std::f32::consts::PI * 220.0 * k / 48_000.0).sin()
                })
                .collect();
            n += bloco as u64;
            entrada.push(&amostras);
            std::thread::sleep(Duration::from_millis(10));
        }
    })
}

#[test]
fn rf_edt_10_rf_dub_11_rf_prj_09_10_11_importar_gravar_pontuar_exportar() {
    let dir = tempfile::tempdir().unwrap();
    let Some(mp4) = mp4_de_teste(dir.path(), 3) else {
        eprintln!("teste pulado: FFmpeg indisponível");
        return;
    };
    let (app, eventos) = app_de_teste(dir.path());
    preparar_cena(&app, &mp4);

    // Sozinho: a sessão já começa gravando.
    let view = app
        .sessoes
        .iniciar(
            &app,
            crate::sessao::Modo::Sozinho,
            &[crate::dto::JogadorLocal {
                id: "j1".into(),
                nome: "Jogador 1".into(),
            }],
        )
        .unwrap();
    assert_eq!(view.state, SessionState::Recording);

    let voz = falar(app.entrada_virtual("j1").unwrap(), 3_500);
    app.iniciar_gravacao("j1", "fala-1", false).unwrap();
    assert!(
        esperar(Duration::from_secs(10), || {
            eventos
                .0
                .lock()
                .unwrap()
                .iter()
                .any(|(e, v)| e == evento::GRAVACAO && v["fase"] == "concluida")
        }),
        "a gravação terminou sozinha no pós-roll"
    );
    let gravado = app.parar_gravacao("j1").unwrap();
    voz.join().unwrap();
    assert!(gravado.nota.components.contains_key("sync"));
    let contagens: Vec<_> = eventos
        .0
        .lock()
        .unwrap()
        .iter()
        .filter(|(e, v)| e == evento::GRAVACAO && v["fase"] == "contagem")
        .map(|(_, v)| v["contagem"].as_u64().unwrap())
        .collect();
    assert!(!contagens.is_empty(), "houve contagem antes da fala");

    let aberto = app.projeto_aberto().unwrap();
    assert_eq!(aberto.projeto.takes.len(), 1);
    // o microfone só grava a janela da fala (1,0 s a 2,0 s), não o pré-roll nem o pós-roll
    let t = &aberto.projeto.takes[0];
    assert!(
        (950..=1_100).contains(&t.start_ms),
        "o take começa no início da fala, não 3 s antes (início {})",
        t.start_ms
    );
    assert!(
        t.start_ms + t.duration_ms <= 2_000,
        "o take termina no fim da fala (fim {})",
        t.start_ms + t.duration_ms
    );
    assert!(Path::new(&aberto.pasta)
        .join("takes")
        .join("take-1.wav")
        .is_file());

    let r = app.resultado_cena().unwrap();
    assert_eq!(r.falas.len(), 1);
    assert!(r.falas[0].nota.is_some());
    assert!(r.xp_ganho > 0, "primeiro resultado rende XP");
    assert_eq!(app.resultado_cena().unwrap().xp_ganho, 0, "sem XP repetido");

    // Exportar MP4 (RF-PRJ-06).
    let saida = dir.path().join("dublado.mp4");
    app.exportar(saida.clone(), true).unwrap();
    assert!(esperar(Duration::from_secs(30), || {
        eventos.0.lock().unwrap().iter().any(|(e, v)| {
            e == evento::EXPORTACAO && (v["fase"] == "concluida" || v["fase"] == "erro")
        })
    }));
    assert!(
        saida.is_file(),
        "MP4 exportado: {:?}",
        eventos.0.lock().unwrap().last()
    );

    // Pacote .dub de ida e volta e biblioteca (RF-PRJ-09 a 11).
    let pacote = dir.path().join("cena.dub");
    app.exportar_pacote(&pacote, false).unwrap();
    let importado = app.importar_pacote(&pacote).unwrap();
    assert!(importado.projeto.takes.is_empty(), "pacote sem gravações");
    assert_eq!(importado.projeto.lines.len(), 1);
    assert_ne!(importado.pasta, aberto.pasta);
    let bib = app.biblioteca();
    assert_eq!(bib.len(), 2, "{bib:?}");

    // Estreia antes da nota (RF-EXP-08) e nova rodada do zero (RF-DUB-12).
    app.abrir(Path::new(&aberto.pasta)).unwrap();
    let v = app
        .sessoes
        .iniciar(
            &app,
            crate::sessao::Modo::Sozinho,
            &[crate::dto::JogadorLocal {
                id: "j1".into(),
                nome: "Jogador 1".into(),
            }],
        )
        .unwrap();
    assert_eq!(v.state, SessionState::Recording);
    let depois = app.projeto_aberto().unwrap();
    assert!(
        depois.projeto.takes.is_empty(),
        "nova rodada começa sem takes"
    );
    assert!(
        !Path::new(&aberto.pasta)
            .join("takes")
            .join("take-1.wav")
            .exists(),
        "o arquivo do take da rodada anterior foi apagado"
    );
    let v = app
        .sessoes
        .comando(&app, "j1", Command::FinishRecording)
        .unwrap();
    assert_eq!(v.state, SessionState::Review);
    assert_eq!(
        v.premiere_plays, 1,
        "a estreia toca sozinha ao entrar na revisão"
    );
    let v = app
        .sessoes
        .comando(&app, "j1", Command::ReadyForResults)
        .unwrap();
    assert_eq!(v.state, SessionState::Results);
}

#[test]
fn rf_dub_11_cena_sem_falas_nao_abre_o_estudio() {
    let dir = tempfile::tempdir().unwrap();
    let Some(mp4) = mp4_de_teste(dir.path(), 1) else {
        return;
    };
    let (app, _) = app_de_teste(dir.path());
    app.importar_mp4(&mp4).unwrap();
    let r = app.sessoes.iniciar(
        &app,
        crate::sessao::Modo::Sozinho,
        &[crate::dto::JogadorLocal {
            id: "j1".into(),
            nome: "J".into(),
        }],
    );
    assert!(r.is_err());
}

#[test]
fn rf_edt_10_arquivo_que_nao_e_video_e_recusado_sem_criar_projeto() {
    let dir = tempfile::tempdir().unwrap();
    if dubsim_media::Ffmpeg::locate().is_err() {
        return;
    }
    let (app, _) = app_de_teste(dir.path());
    let falso = dir.path().join("falso.mp4");
    std::fs::write(&falso, b"nada").unwrap();
    assert!(app.importar_mp4(&falso).is_err());
    assert!(app.biblioteca().is_empty());
}

#[test]
fn rf_lan_rf_ses_08_sala_na_rede_entrega_cena_e_take_ao_anfitriao() {
    let dir = tempfile::tempdir().unwrap();
    let Some(mp4) = mp4_de_teste(dir.path(), 3) else {
        return;
    };
    let (host, _) = app_de_teste(&dir.path().join("host"));
    preparar_cena(&host, &mp4);
    host.sessoes
        .iniciar(
            &host,
            crate::sessao::Modo::LanHost,
            &[crate::dto::JogadorLocal {
                id: "anfitriao".into(),
                nome: "Anfitrião".into(),
            }],
        )
        .unwrap();
    let info = host.sessoes.info_lan().unwrap();
    assert_eq!(info.codigo.len(), 6);

    let (amigo, _) = app_de_teste(&dir.path().join("amigo"));
    let view = amigo
        .sessoes
        .entrar_lan(&amigo, &format!("127.0.0.1:{}", info.porta), "Amigo", false)
        .unwrap();
    let id_amigo = view
        .participants
        .iter()
        .find(|p| p.name == "Amigo")
        .unwrap()
        .id
        .to_string();
    // os perfis são locais (os dois PCs têm "perfil-1"): na sala cada PC tem o próprio id
    assert_ne!(id_amigo, "anfitriao");
    assert_eq!(
        amigo.sessoes.info_lan().unwrap().eu.as_deref(),
        Some(id_amigo.as_str())
    );
    assert_eq!(
        host.sessoes.info_lan().unwrap().eu.as_deref(),
        Some("anfitriao")
    );
    // RF-LAN-14: o amigo vê a sala (com o roteiro) antes de ter a cena; a cena só vem
    // quando ele pede, e até lá a gravação não começa
    assert_eq!(view.script.lines.len(), 1);
    assert!(
        esperar(Duration::from_secs(5), || {
            host.sessoes.view().is_some_and(|v| {
                v.scene_status
                    .get(&ParticipantId::new(&id_amigo))
                    .is_some_and(|s| !s.ready)
            })
        }),
        "o anfitrião sabe que o amigo ainda não tem a cena"
    );
    assert!(amigo.projeto_aberto().is_err(), "nada foi baixado sozinho");
    amigo.sessoes.baixar_cena().unwrap();
    assert!(
        esperar(Duration::from_secs(10), || {
            host.sessoes.view().is_some_and(|v| {
                v.scene_status
                    .get(&ParticipantId::new(&id_amigo))
                    .is_some_and(|s| s.ready)
            })
        }),
        "a cena chegou e o amigo avisou que está pronto"
    );
    assert_eq!(amigo.projeto_aberto().unwrap().projeto.lines.len(), 1);
    assert_eq!(
        amigo.biblioteca().len(),
        1,
        "a cena ficou na biblioteca do amigo (não precisa baixar de novo)"
    );

    // RF-SES-15: todo mundo entra assistindo; quem não pega personagem não precisa da cena
    // e não segura a gravação
    let (plateia, _) = app_de_teste(&dir.path().join("plateia"));
    let vp = plateia
        .sessoes
        .entrar_lan(
            &plateia,
            &format!("127.0.0.1:{}", info.porta),
            "Plateia",
            true,
        )
        .unwrap();
    let id_plateia = plateia.sessoes.info_lan().unwrap().eu.unwrap();
    assert!(vp.participants.iter().any(|x| x.name == "Plateia"));
    assert!(vp.dubbers().iter().all(|x| x.name != "Plateia"));
    assert!(plateia.sessoes.espectador());

    amigo
        .sessoes
        .comando(
            &amigo,
            &id_amigo,
            Command::ClaimCharacter {
                character: CharacterId::new("capita"),
            },
        )
        .unwrap();
    assert!(esperar(Duration::from_secs(5), || {
        host.sessoes
            .view()
            .is_some_and(|v| v.assignments.contains_key(&CharacterId::new("capita")))
    }));
    host.sessoes
        .comando(&host, "anfitriao", Command::StartRecording)
        .unwrap();
    assert!(esperar(Duration::from_secs(5), || {
        amigo
            .sessoes
            .view()
            .is_some_and(|v| v.state == SessionState::Recording)
    }));

    let voz = falar(amigo.entrada_virtual(&id_amigo).unwrap(), 3_500);
    amigo.iniciar_gravacao(&id_amigo, "fala-1", true).unwrap();
    std::thread::sleep(Duration::from_millis(3_200));
    let gravado = amigo.parar_gravacao(&id_amigo).unwrap();
    voz.join().unwrap();
    assert!(gravado.nota.total <= 100);
    assert!(
        esperar(Duration::from_secs(10), || {
            host.projeto_aberto().is_ok_and(|p| {
                p.projeto
                    .takes
                    .iter()
                    .any(|t| t.participant.as_str() == id_amigo)
            })
        }),
        "o take do amigo chegou íntegro ao anfitrião"
    );

    // Sala de espera: o único dublador terminou (o anfitrião não pegou personagem). O
    // anfitrião manda a dublagem final: só as gravações para quem tem a cena, a cena
    // inteira para quem não tem. A estreia só começa quando o anfitrião mandar.
    amigo
        .sessoes
        .comando(&amigo, &id_amigo, Command::FinishRecording)
        .unwrap();
    assert!(
        esperar(Duration::from_secs(25), || {
            host.sessoes.view().is_some_and(|v| {
                v.state == SessionState::Review
                    && v.final_ready.contains(&ParticipantId::new(&id_amigo))
                    && v.final_ready.contains(&ParticipantId::new(&id_plateia))
            })
        }),
        "a dublagem final chegou a todos"
    );
    assert_eq!(host.sessoes.view().unwrap().premiere_plays, 0);
    for (app, id) in [(&amigo, id_amigo.as_str()), (&plateia, id_plateia.as_str())] {
        app.sessoes.comando(app, id, Command::ReadyToWatch).unwrap();
    }
    assert!(esperar(Duration::from_secs(5), || {
        host.sessoes
            .view()
            .is_some_and(|v| v.ready_to_watch.len() == 2)
    }));
    host.sessoes
        .comando(&host, "anfitriao", Command::PlayPremiere)
        .unwrap();
    assert!(
        esperar(Duration::from_secs(5), || {
            amigo
                .sessoes
                .view()
                .is_some_and(|v| v.state == SessionState::Review && v.premiere_plays >= 1)
        }),
        "a estreia começou para o amigo"
    );
    assert!(
        amigo.projeto_aberto().is_ok_and(|p| p
            .projeto
            .takes
            .iter()
            .any(|t| t.participant.as_str() == id_amigo)),
        "o amigo recebeu a cena final com as gravações"
    );
    assert!(
        esperar(Duration::from_secs(10), || {
            plateia.projeto_aberto().is_ok_and(|p| {
                p.projeto
                    .takes
                    .iter()
                    .any(|t| t.participant.as_str() == id_amigo)
            })
        }),
        "o espectador recebeu a cena dublada para assistir à estreia"
    );
    host.sessoes
        .comando(&host, "anfitriao", Command::ReadyForResults)
        .unwrap();
    amigo
        .sessoes
        .comando(&amigo, &id_amigo, Command::ReadyForResults)
        .unwrap();
    plateia
        .sessoes
        .comando(&plateia, &id_plateia, Command::ReadyForResults)
        .unwrap();
    assert!(
        esperar(Duration::from_secs(5), || {
            amigo
                .sessoes
                .view()
                .is_some_and(|v| v.state == SessionState::Results)
        }),
        "a nota aparece quando todos pedem"
    );
    assert!(
        esperar(Duration::from_secs(5), || {
            plateia
                .sessoes
                .view()
                .is_some_and(|v| v.state == SessionState::Results)
        }),
        "o espectador vê a nota junto com todo mundo"
    );
    let r = plateia.resultado_cena_com(false).unwrap();
    assert!(r.nota <= 100);
    assert!(
        plateia.perfil_atual().unwrap().historico.is_empty(),
        "assistir não entra no histórico do espectador"
    );
}

#[test]
fn rf_lan_quem_cai_na_gravacao_volta_de_onde_parou() {
    let dir = tempfile::tempdir().unwrap();
    let Some(mp4) = mp4_de_teste(dir.path(), 3) else {
        return;
    };
    let (host, _) = app_de_teste(&dir.path().join("host"));
    preparar_cena(&host, &mp4);
    host.sessoes
        .iniciar(
            &host,
            crate::sessao::Modo::LanHost,
            &[crate::dto::JogadorLocal {
                id: "anfitriao".into(),
                nome: "Anfitrião".into(),
            }],
        )
        .unwrap();
    let alvo = format!("127.0.0.1:{}", host.sessoes.info_lan().unwrap().porta);
    let pasta_amigo = dir.path().join("amigo");
    let (amigo, _) = app_de_teste(&pasta_amigo);
    amigo
        .sessoes
        .entrar_lan(&amigo, &alvo, "Amigo", false)
        .unwrap();
    let id = amigo.sessoes.info_lan().unwrap().eu.unwrap();
    let pid = ParticipantId::new(&id);
    amigo.sessoes.baixar_cena().unwrap();
    assert!(esperar(Duration::from_secs(10), || host
        .sessoes
        .view()
        .is_some_and(|v| v
            .scene_status
            .get(&pid)
            .is_some_and(|s| s.ready))));
    amigo
        .sessoes
        .comando(
            &amigo,
            &id,
            Command::ClaimCharacter {
                character: CharacterId::new("capita"),
            },
        )
        .unwrap();
    assert!(esperar(Duration::from_secs(5), || host
        .sessoes
        .view()
        .is_some_and(|v| !v.assignments.is_empty())));
    host.sessoes
        .comando(&host, "anfitriao", Command::StartRecording)
        .unwrap();
    assert!(esperar(Duration::from_secs(5), || amigo
        .sessoes
        .view()
        .is_some_and(|v| v.state == SessionState::Recording)));

    // o app do amigo fecha de repente: ele continua na sala, marcado como fora do ar
    amigo.sessoes.derrubar();
    drop(amigo);
    assert!(
        esperar(Duration::from_secs(15), || host
            .sessoes
            .view()
            .is_some_and(|v| v.offline.contains(&pid))),
        "o anfitrião vê que o amigo caiu"
    );
    let v = host.sessoes.view().unwrap();
    assert_eq!(v.assignments.get(&CharacterId::new("capita")), Some(&pid));
    assert_eq!(v.state, SessionState::Recording);

    // abre o app de novo: ele lembra da sala em andamento e oferece a volta
    let (amigo, _) = app_de_teste(&pasta_amigo);
    let recente = amigo
        .sala_recente()
        .expect("a sala em andamento ficou guardada");
    assert_eq!(recente.alvo, alvo);
    let v = amigo
        .sessoes
        .entrar_lan(&amigo, &recente.alvo, &recente.nome, false)
        .unwrap();
    assert_eq!(
        amigo.sessoes.info_lan().unwrap().eu.as_deref(),
        Some(id.as_str())
    );
    assert_eq!(v.state, SessionState::Recording);
    assert_eq!(v.assignments.get(&CharacterId::new("capita")), Some(&pid));
    assert!(esperar(Duration::from_secs(10), || host
        .sessoes
        .view()
        .is_some_and(|v| !v.offline.contains(&pid))));
    assert!(
        esperar(Duration::from_secs(5), || amigo.projeto_aberto().is_ok()),
        "a cena abriu de novo para continuar gravando"
    );
    // só o anfitrião encerra do jeito que ficou
    host.sessoes
        .comando(&host, "anfitriao", Command::EndRecording)
        .unwrap();
    assert!(esperar(Duration::from_secs(5), || amigo
        .sessoes
        .view()
        .is_some_and(|v| v.state == SessionState::Review)));
    // saiu de propósito: não oferece mais a volta
    amigo.esquecer_sala_recente();
    assert!(amigo.sala_recente().is_none());

    // sai da sala e entra de novo com o mesmo código: recebe a sala inteira outra vez
    amigo.sessoes.sair();
    assert!(esperar(Duration::from_secs(5), || host
        .sessoes
        .view()
        .is_some_and(|v| !v.participants.iter().any(|x| x.id == pid))));
    let v = amigo
        .sessoes
        .entrar_lan(&amigo, &alvo, "Amigo", false)
        .expect("entrar de novo depois de sair");
    assert!(v.participants.iter().any(|x| x.id == pid));
}

/// Os campos do `SessionView` serializado batem com o espelho em `src/tipos/sessao.ts`.
#[test]
fn contrato_session_view_campos_do_espelho_ts() {
    let (h, _) = dubsim_session::HostSession::new(
        dubsim_domain::SessionId::new("s"),
        dubsim_domain::Script::demo(),
        dubsim_domain::ParticipantId::new("j1"),
        "J1",
        dubsim_session::SessionConfig::single_player(),
    );
    let v = serde_json::to_value(h.view()).unwrap();
    let mut rust: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
    rust.sort();
    let ts = include_str!("../../src/tipos/sessao.ts");
    let ini = ts.find("export interface SessionView").unwrap();
    let bloco = &ts[ini..ini + ts[ini..].find("\n}").unwrap()];
    let mut campos: Vec<String> = bloco
        .lines()
        .skip(1)
        .filter_map(|l| {
            let l = l.trim();
            (!l.starts_with("/") && !l.starts_with('*') && l.contains(':'))
                .then(|| l.split(':').next().unwrap().trim().to_string())
        })
        .collect();
    campos.sort();
    assert_eq!(campos, rust);
}

/// RF-PRJ-15: a pasta das cenas troca para outro lugar; as cenas antigas continuam na
/// biblioteca, a configuração sobrevive ao reinício e "padrão" volta a Documentos\DUBSIM.
#[test]
fn rf_prj_15_pasta_das_cenas_troca_e_mantem_as_antigas() {
    let dir = tempfile::tempdir().unwrap();
    let Some(mp4) = mp4_de_teste(dir.path(), 1) else {
        return;
    };
    let (app, _) = app_de_teste(dir.path());
    let antiga = app.importar_mp4(&mp4).unwrap();
    let padrao = app.pasta_das_cenas();
    assert_eq!(padrao.atual, padrao.padrao);

    let outro_disco = dir.path().join("outro-disco").join("Dublagens");
    let cfg = app.definir_pasta_das_cenas(Some(&outro_disco)).unwrap();
    assert!(outro_disco.is_dir(), "a pasta é criada se faltar");
    let nova = app.importar_mp4(&mp4).unwrap();
    assert!(
        Path::new(&nova.pasta).starts_with(super::app::sem_prefixo_verbatim(
            &std::fs::canonicalize(&outro_disco).unwrap()
        )),
        "a cena nova vai para a pasta escolhida: {}",
        nova.pasta
    );
    assert_ne!(cfg.atual, cfg.padrao);
    let pastas: Vec<String> = app.biblioteca().into_iter().map(|c| c.pasta).collect();
    assert_eq!(pastas.len(), 2, "as duas cenas aparecem: {pastas:?}");
    assert!(pastas.contains(&antiga.pasta));
    // remover funciona nas duas pastas
    app.remover_da_biblioteca(Path::new(&antiga.pasta)).unwrap();
    assert_eq!(app.biblioteca().len(), 1);

    // reiniciar o app lembra a pasta escolhida
    let (app2, _) = app_de_teste(dir.path());
    assert_eq!(app2.pasta_das_cenas().atual, cfg.atual);
    assert_eq!(app2.biblioteca().len(), 1);

    // voltar ao padrão: a cena do outro disco continua na biblioteca
    let volta = app2.definir_pasta_das_cenas(None).unwrap();
    assert_eq!(volta.atual, volta.padrao);
    assert_eq!(volta.anteriores, vec![cfg.atual.clone()]);
    assert_eq!(app2.biblioteca().len(), 1);
}

#[test]
fn rf_prj_15_pasta_relativa_ou_sem_escrita_e_recusada() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = app_de_teste(dir.path());
    assert!(app
        .definir_pasta_das_cenas(Some(Path::new("relativa/cenas")))
        .is_err());
    // um arquivo no lugar da pasta não serve
    let arquivo = dir.path().join("arquivo.txt");
    std::fs::write(&arquivo, b"x").unwrap();
    assert!(app.definir_pasta_das_cenas(Some(&arquivo)).is_err());
    let cfg = app.pasta_das_cenas();
    assert_eq!(cfg.atual, cfg.padrao, "nada mudou");
}

/// RF-PRJ-15: no Windows o `canonicalize` devolve `\\?\D:\...`; o WebView não carrega o vídeo
/// por esse caminho, então a pasta das cenas e a pasta do projeto aberto ficam sem o prefixo.
#[test]
fn rf_prj_15_pasta_sem_prefixo_verbatim_do_windows() {
    use super::app::sem_prefixo_verbatim;
    assert_eq!(
        sem_prefixo_verbatim(Path::new(r"\\?\D:\DUBSIM\Projects")),
        Path::new(r"D:\DUBSIM\Projects")
    );
    assert_eq!(
        sem_prefixo_verbatim(Path::new(r"\\?\UNC\servidor\cenas")),
        Path::new(r"\\servidor\cenas")
    );
    assert_eq!(
        sem_prefixo_verbatim(Path::new("/home/x/DUBSIM")),
        Path::new("/home/x/DUBSIM")
    );
}
