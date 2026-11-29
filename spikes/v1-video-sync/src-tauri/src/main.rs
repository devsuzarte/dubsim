//! V1 (Fase 0) — vídeo H.264 1080p30 num `<video>` mudo do WebView2, escravizado ao
//! relógio de áudio do Rust (cpal). Critério C2 do ADR-0006.
//!
//! O Rust abre a saída de áudio, toca o me.wav da cena e emite a posição do relógio
//! (evento `relogio`, ~30 vezes por segundo). A interface corrige o vídeo e mede.
//! Protótipo descartável: não é código de produto.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod relogio;

use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, State};

/// Pasta de resultados: spikes/v1-video-sync/out (caminho fixado na compilação). Se não
/// der para criá-la (exe copiado para outra máquina, V8), usa `out` ao lado do exe.
fn pasta_out() -> PathBuf {
    let compilada = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("out");
    if std::fs::create_dir_all(&compilada).is_ok() {
        return compilada;
    }
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("out")))
        .unwrap_or_else(|| PathBuf::from("out"))
}

fn pasta_cena_padrao() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("out")
        .join("cena-teste")
}

struct App {
    inicio: Instant,
    estado: Mutex<Option<audio::Compartilhado>>,
    fluxo: Mutex<Option<cpal::Stream>>,
    gravacao: Mutex<Option<audio::Gravacao>>,
}

impl App {
    fn agora_ns(&self) -> u64 {
        audio::ns_desde(self.inicio, Instant::now())
    }
    fn estado(&self) -> Result<audio::Compartilhado, String> {
        self.estado
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "abra a cena primeiro".to_string())
    }
}

#[derive(Serialize, Clone)]
struct Relogio {
    /// Posição audível da cena (ms).
    pos_ms: f64,
    /// Instante desta leitura (ms desde o início do app, relógio monotônico do Rust).
    t_ms: f64,
    tocando: bool,
    latencia_saida_ms: f64,
    falhas_buffer: u64,
    erros_fluxo: Vec<String>,
    gravacao_perdidos: Option<u64>,
}

fn ler_relogio(app: &App) -> Option<Relogio> {
    let est = app.estado.lock().unwrap().clone()?;
    let perdidos = app
        .gravacao
        .lock()
        .unwrap()
        .as_ref()
        .map(|g| *g.perdidos.lock().unwrap());
    let agora = app.agora_ns();
    let e = est.lock().unwrap();
    Some(Relogio {
        pos_ms: e.posicao_ms(agora),
        t_ms: agora as f64 / 1e6,
        tocando: e.tocando,
        latencia_saida_ms: e.latencia_saida_ms,
        falhas_buffer: e.falhas_buffer,
        erros_fluxo: e.erros_fluxo.clone(),
        gravacao_perdidos: perdidos,
    })
}

#[derive(Serialize)]
struct InfoCena {
    pasta: String,
    video: String,
    scene_json: serde_json::Value,
    duracao_audio_ms: f64,
    taxa_me: u32,
    saida_nome: String,
    saida_taxa: u32,
    saida_canais: u16,
    saida_formato: String,
    pasta_resultados: String,
}

#[tauri::command]
fn pasta_padrao() -> String {
    pasta_cena_padrao().display().to_string()
}

#[tauri::command]
fn abrir_cena(app: State<'_, App>, pasta: String) -> Result<InfoCena, String> {
    let dir = PathBuf::from(&pasta);
    let video = dir.join("video.mp4");
    if !video.exists() {
        return Err(format!("video.mp4 não encontrado em {}", dir.display()));
    }
    let scene_json: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("scene.json")).map_err(|e| format!("scene.json: {e}"))?,
    )
    .map_err(|e| format!("scene.json: {e}"))?;
    let (fonte, canais, taxa) = audio::ler_me(&dir.join("me.wav")).map_err(|e| e.to_string())?;
    *app.fluxo.lock().unwrap() = None;
    let est = Arc::new(Mutex::new(audio::Estado {
        fonte,
        canais_fonte: canais,
        taxa_fonte: taxa,
        cursor: 0.0,
        tocando: false,
        ancora: None,
        latencia_saida_ms: 0.0,
        falhas_buffer: 0,
        erros_fluxo: Vec::new(),
        ultimo_callback_ns: 0,
        buffer_quadros: 0,
    }));
    let (fluxo, info) =
        audio::abrir_saida(est.clone(), app.inicio).map_err(|e| format!("saída de áudio: {e}"))?;
    let duracao = est.lock().unwrap().duracao_ms();
    *app.estado.lock().unwrap() = Some(est);
    *app.fluxo.lock().unwrap() = Some(fluxo);
    Ok(InfoCena {
        pasta: dir.display().to_string(),
        video: video.display().to_string(),
        scene_json,
        duracao_audio_ms: duracao,
        taxa_me: taxa,
        saida_nome: info.nome,
        saida_taxa: info.taxa,
        saida_canais: info.canais,
        saida_formato: info.formato,
        pasta_resultados: pasta_out().display().to_string(),
    })
}

#[tauri::command]
fn tocar(app: State<'_, App>) -> Result<(), String> {
    let est = app.estado()?;
    est.lock().unwrap().tocando = true;
    Ok(())
}

#[tauri::command]
fn pausar(app: State<'_, App>) -> Result<(), String> {
    let est = app.estado()?;
    let mut e = est.lock().unwrap();
    e.tocando = false;
    e.ancora = None;
    Ok(())
}

#[tauri::command]
fn buscar(app: State<'_, App>, ms: f64) -> Result<(), String> {
    let est = app.estado()?;
    let mut e = est.lock().unwrap();
    let alvo = ms.clamp(0.0, e.duracao_ms());
    e.cursor = relogio::ms_para_amostras(alvo, e.taxa_fonte);
    e.ancora = None;
    Ok(())
}

/// Leitura pontual do relógio (usada para sincronizar os relógios Rust e JS).
#[tauri::command]
fn agora(app: State<'_, App>) -> Option<Relogio> {
    ler_relogio(&app)
}

#[tauri::command]
fn gravacao(app: State<'_, App>, ligar: bool) -> Result<String, String> {
    let mut g = app.gravacao.lock().unwrap();
    if !ligar {
        *g = None;
        return Ok(String::new());
    }
    std::fs::create_dir_all(pasta_out()).map_err(|e| e.to_string())?;
    let arq = pasta_out().join("v1-gravacao-teste.wav");
    let nova = audio::iniciar_gravacao(&arq).map_err(|e| format!("entrada de áudio: {e}"))?;
    let nome = nova.nome.clone();
    *g = Some(nova);
    Ok(nome)
}

#[tauri::command]
fn salvar_resultado(nome: String, conteudo: String, acrescentar: bool) -> Result<String, String> {
    let dir = pasta_out();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let limpo: String = nome
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c))
        .collect();
    let p = dir.join(limpo);
    if acrescentar {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&p)
            .map_err(|e| e.to_string())?;
        f.write_all(conteudo.as_bytes())
            .map_err(|e| e.to_string())?;
    } else {
        std::fs::write(&p, conteudo).map_err(|e| e.to_string())?;
    }
    Ok(p.display().to_string())
}

#[tauri::command]
fn carimbo() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

fn main() {
    tauri::Builder::default()
        .manage(App {
            inicio: Instant::now(),
            estado: Mutex::new(None),
            fluxo: Mutex::new(None),
            gravacao: Mutex::new(None),
        })
        .setup(|app| {
            let h = app.handle().clone();
            // Emissor do relógio: ~30 vezes por segundo.
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(33));
                let st = h.state::<App>();
                if let Some(r) = ler_relogio(&st) {
                    let _ = h.emit("relogio", r);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            pasta_padrao,
            abrir_cena,
            tocar,
            pausar,
            buscar,
            agora,
            gravacao,
            salvar_resultado,
            carimbo
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}
