//! Núcleo do app desktop, independente do Tauri para poder ser testado no Linux.
//!
//! Liga as crates (`dubsim-project`, `dubsim-audio`, `dubsim-media`, `dubsim-scoring`,
//! `dubsim-session`, `dubsim-net`) e fala com a interface só por retornos e pelo
//! [`Emissor`] de eventos. Nenhuma regra de negócio nova mora aqui: cada decisão é
//! delegada à crate dona (CLAUDE.md, regras 2 e 3).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dubsim_audio::{AudioEngine, EngineEvent, FolderLoader, SourceLoader};
use dubsim_domain::{LineId, Ms, ParticipantId, TakeId};
use dubsim_media::Ffmpeg;
use dubsim_project::{
    Edit, Editor, MediaSource, MixPurpose, Project, ProjectId, SourceId, StoredScore, Take,
    VideoRef,
};
use serde::Serialize;

use crate::dto::*;
use crate::sessao::Sessoes;

/// Taxa de amostragem interna da mixagem e da gravação.
pub const TAXA: u32 = 48_000;
/// Pré-roll e pós-roll da gravação (RF-DUB-05).
pub const PRE_ROLL_MS: Ms = 3_000;
pub const POS_ROLL_MS: Ms = 1_000;
/// A gravação foi parada no pré-roll, antes de o microfone começar a gravar.
pub const GRAVACAO_ANTES_DA_FALA: &str = "A gravação foi parada antes do início da fala.";

/// Nomes dos eventos (espelhados em `src/servicos/nucleo.ts`, `EVENTOS`).
pub mod evento {
    pub const RELOGIO: &str = "relogio";
    pub const NIVEL_ENTRADA: &str = "nivel_entrada";
    pub const GRAVACAO: &str = "gravacao_estado";
    pub const SESSAO: &str = "sessao_atualizada";
    pub const PROJETO: &str = "projeto_atualizado";
    pub const EXPORTACAO: &str = "exportacao_progresso";
    pub const DISPOSITIVOS: &str = "dispositivos_mudaram";
    /// Aviso para a interface mostrar (ex.: a cena da sala não pôde ser baixada).
    pub const AVISO: &str = "aviso";
}

/// Saída de eventos para a interface (Tauri no app, gravador nos testes).
pub trait Emissor: Send + Sync {
    fn emitir(&self, evento: &str, payload: serde_json::Value);
    /// Libera a pasta do projeto para o `<video>` (protocolo de assets do Tauri).
    fn liberar_pasta(&self, _pasta: &Path) {}
}

pub type Resultado<T> = Result<T, String>;

/// Foto do perfil e capa: formatos aceitos e limite (10 MB).
const FORMATOS_FOTO: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];
const MAX_FOTO_BYTES: u64 = 10 * 1024 * 1024;
/// Primeiro quadro do vídeo, usado como capa quando o usuário não escolhe uma.
const MINIATURA: &str = ".miniatura.jpg";
/// Lado da foto recortada do perfil, em pixels.
const LADO_FOTO: u32 = 256;

fn extensao_de_imagem(origem: &Path) -> Resultado<String> {
    let ext = origem
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if FORMATOS_FOTO.contains(&ext.as_str()) {
        Ok(ext)
    } else {
        Err("Use uma imagem PNG, JPG, WEBP ou GIF.".into())
    }
}

fn limite_de_imagem(origem: &Path) -> Resultado<()> {
    let tamanho = fs::metadata(origem)
        .map_err(|e| format!("Não foi possível ler a imagem: {e}"))?
        .len();
    if tamanho > MAX_FOTO_BYTES {
        return Err(format!(
            "A imagem tem {:.1} MB; o limite é 10 MB.",
            tamanho as f64 / 1_048_576.0
        ));
    }
    Ok(())
}

fn capa_escolhida(pasta: &Path) -> Option<PathBuf> {
    FORMATOS_FOTO
        .iter()
        .map(|e| pasta.join(format!("capa.{e}")))
        .find(|c| c.is_file())
}

fn remover_capas(pasta: &Path) {
    for e in FORMATOS_FOTO {
        let _ = fs::remove_file(pasta.join(format!("capa.{e}")));
    }
}

/// Nome do primeiro perfil, mudável depois ("Dublador 4821").
fn nome_generico() -> String {
    format!("Dublador {:04}", (agora_ms() / 7) % 10_000)
}

fn agora_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

const ARQUIVO_PASTAS: &str = "pastas.json";

fn ler_config_pastas(dados: &Path) -> ConfigPastas {
    fs::read(dados.join(ARQUIVO_PASTAS))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// A pasta escolhida para as cenas precisa ser absoluta e gravável (cria se faltar).
pub fn validar_pasta_das_cenas(pasta: &Path) -> Resultado<PathBuf> {
    if !pasta.is_absolute() {
        return Err("Escolha uma pasta completa (com a letra do disco).".into());
    }
    fs::create_dir_all(pasta).map_err(|e| format!("Não foi possível usar essa pasta: {e}"))?;
    let teste = pasta.join(".dubsim-teste-escrita");
    fs::write(&teste, b"ok").map_err(|_| {
        "O DUBSIM não consegue gravar nessa pasta. Escolha outra ou outro disco.".to_string()
    })?;
    let _ = fs::remove_file(&teste);
    // não usa canonicalize: no Windows ele devolve \\?\D:\..., caminho que o WebView não
    // abre ("Não foi possível carregar o vídeo", 13/12/2026)
    Ok(sem_prefixo_verbatim(pasta))
}

/// Tira o prefixo `\\?\` (e `\\?\UNC\`) que o `canonicalize` do Windows põe nos caminhos.
pub fn sem_prefixo_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(resto) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{resto}"))
    } else if let Some(resto) = s.strip_prefix(r"\\?\") {
        PathBuf::from(resto)
    } else {
        p.to_path_buf()
    }
}

fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Pastas usadas pelo app.
#[derive(Debug, Clone)]
pub struct Pastas {
    /// Onde novos projetos são criados (Documentos\DUBSIM).
    pub projetos: PathBuf,
    /// Dados do app (perfis, recentes, cache da LAN).
    pub dados: PathBuf,
}

/// Projeto aberto: pasta + editor + carregador de áudio.
pub struct ProjetoAtivo {
    pub pasta: PathBuf,
    pub editor: Editor,
    pub loader: Arc<FolderLoader>,
    /// Somente leitura (cópia recebida do host na LAN).
    pub somente_leitura: bool,
}

/// Que mixagem está carregada no motor.
#[derive(Debug, Clone, PartialEq, Eq)]
enum MixCarregada {
    Nenhuma,
    /// Cena inteira já renderizada: versão do projeto e se tem as gravações.
    Editor(u64, bool),
    Outra,
}

/// Resultado da última gravação de cada participante.
type SlotTake = Arc<Mutex<Option<Resultado<TakeGravado>>>>;

struct GravacaoAtiva {
    parar: Arc<AtomicBool>,
    resultado: SlotTake,
    fim: Option<thread::JoinHandle<()>>,
}

/// Estado do app.
pub struct App {
    pub emissor: Arc<dyn Emissor>,
    pub pastas: Pastas,
    pub projeto: Mutex<Option<ProjetoAtivo>>,
    motor: Mutex<Option<Arc<AudioEngine>>>,
    mix: Mutex<MixCarregada>,
    versao_projeto: AtomicU64,
    gravacoes: Mutex<BTreeMap<String, GravacaoAtiva>>,
    entradas: Mutex<BTreeMap<String, String>>,
    /// Participantes com microfone já aberto no motor.
    entradas_abertas: Mutex<std::collections::BTreeSet<String>>,
    exportando: Arc<AtomicBool>,
    cancelar_export: Mutex<Option<Arc<AtomicBool>>>,
    pub sessoes: Sessoes,
    perfis: Mutex<Option<dubsim_scoring::ProfileStore>>,
    perfil_atual: Mutex<Option<String>>,
    ultimo_registro: Mutex<Option<String>>,
    /// Pasta onde novas cenas (e seus takes) são guardadas; o usuário pode trocar
    /// (outro disco ou pasta, pedido de 13/12/2026). Começa em `pastas.projetos`.
    pasta_projetos: Mutex<PathBuf>,
}

/// Pasta das cenas mostrada nas configurações.
#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq)]
pub struct PastaDasCenas {
    /// Onde as próximas cenas e gravações serão guardadas.
    pub atual: String,
    /// Pasta padrão (Documentos\DUBSIM).
    pub padrao: String,
    /// Pastas usadas antes: as cenas delas continuam na biblioteca.
    pub anteriores: Vec<String>,
}

/// Configuração guardada em `dados/pastas.json`.
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
struct ConfigPastas {
    #[serde(default)]
    projetos: Option<PathBuf>,
    #[serde(default)]
    anteriores: Vec<PathBuf>,
}

impl App {
    pub fn new(emissor: Arc<dyn Emissor>, pastas: Pastas) -> Arc<Self> {
        let _ = fs::create_dir_all(&pastas.projetos);
        let _ = fs::create_dir_all(&pastas.dados);
        let escolhida = ler_config_pastas(&pastas.dados)
            .projetos
            .filter(|p| fs::create_dir_all(p).is_ok() && p.is_dir())
            .unwrap_or_else(|| pastas.projetos.clone());
        Arc::new(Self {
            pasta_projetos: Mutex::new(escolhida),
            emissor,
            pastas,
            projeto: Mutex::new(None),
            motor: Mutex::new(None),
            mix: Mutex::new(MixCarregada::Nenhuma),
            versao_projeto: AtomicU64::new(0),
            gravacoes: Mutex::new(BTreeMap::new()),
            entradas: Mutex::new(BTreeMap::new()),
            entradas_abertas: Mutex::new(Default::default()),
            exportando: Arc::new(AtomicBool::new(false)),
            cancelar_export: Mutex::new(None),
            sessoes: Sessoes::default(),
            perfis: Mutex::new(None),
            perfil_atual: Mutex::new(None),
            ultimo_registro: Mutex::new(None),
        })
    }

    /// Aviso em PT-BR para a interface (vira um toast).
    pub fn avisar(&self, titulo: &str, mensagem: &str) {
        self.avisar_em(None, titulo, mensagem);
    }

    /// Aviso ligado a uma parte da interface (`"cena"`: baixar a cena da sala, mostrado em
    /// popup na própria sala).
    pub fn avisar_em(&self, contexto: Option<&str>, titulo: &str, mensagem: &str) {
        self.emitir(
            evento::AVISO,
            &serde_json::json!({ "titulo": titulo, "mensagem": mensagem, "contexto": contexto }),
        );
    }

    pub fn emitir<T: Serialize>(&self, evento: &str, payload: &T) {
        if let Ok(v) = serde_json::to_value(payload) {
            self.emissor.emitir(evento, v);
        }
    }

    // ------------------------------------------------------------------ motor de áudio

    /// Cria o motor de áudio na primeira vez que for preciso.
    pub fn motor(self: &Arc<Self>) -> Resultado<Arc<AudioEngine>> {
        let mut g = trava(&self.motor);
        if let Some(m) = g.as_ref() {
            return Ok(m.clone());
        }
        let fraco = Arc::downgrade(self);
        let sink = Arc::new(move |ev: EngineEvent| {
            if let Some(app) = fraco.upgrade() {
                app.ao_evento_do_motor(ev);
            }
        });
        let motor = Arc::new(
            AudioEngine::new(sink).map_err(|e| format!("Não foi possível abrir o áudio: {e}"))?,
        );
        *g = Some(motor.clone());
        Ok(motor)
    }

    fn ao_evento_do_motor(&self, ev: EngineEvent) {
        match ev {
            EngineEvent::Clock {
                position_ms,
                playing,
            } => self.emitir(
                evento::RELOGIO,
                &Relogio {
                    posicao_ms: position_ms,
                    tocando: playing,
                },
            ),
            EngineEvent::Level {
                participant,
                rms_db,
                peak_db,
            } => self.emitir(
                evento::NIVEL_ENTRADA,
                &NivelEntrada {
                    participante: participant.to_string(),
                    rms_db,
                    pico_db: peak_db,
                },
            ),
            EngineEvent::DevicesChanged(d) => {
                self.emitir(evento::DISPOSITIVOS, &converter_dispositivos(&d))
            }
            EngineEvent::Error(msg) => {
                eprintln!("[áudio] {msg}");
            }
        }
    }

    // ------------------------------------------------------------------ projeto

    fn aberto(&self, p: &ProjetoAtivo) -> ProjetoAberto {
        ProjetoAberto {
            pasta: p.pasta.to_string_lossy().into_owned(),
            projeto: p.editor.project().clone(),
            pode_desfazer: p.editor.can_undo(),
            pode_refazer: p.editor.can_redo(),
            alterado: p.editor.is_dirty(),
        }
    }

    /// Aplica `f` ao projeto aberto e avisa a interface.
    fn com_projeto<T>(
        self: &Arc<Self>,
        f: impl FnOnce(&mut ProjetoAtivo) -> Resultado<T>,
    ) -> Resultado<(T, ProjetoAberto)> {
        let (r, aberto) = {
            let mut g = trava(&self.projeto);
            let p = g.as_mut().ok_or("Nenhum projeto aberto.")?;
            let r = f(p)?;
            (r, self.aberto(p))
        };
        self.versao_projeto.fetch_add(1, Ordering::SeqCst);
        self.emitir(evento::PROJETO, &aberto);
        Ok((r, aberto))
    }

    pub fn projeto_aberto(&self) -> Resultado<ProjetoAberto> {
        let g = trava(&self.projeto);
        let p = g.as_ref().ok_or("Nenhum projeto aberto.")?;
        Ok(self.aberto(p))
    }

    fn ativar(
        self: &Arc<Self>,
        pasta: PathBuf,
        projeto: Project,
        somente_leitura: bool,
    ) -> ProjetoAberto {
        // sem o prefixo \\?\ do Windows: o WebView não carrega o vídeo por esse caminho
        let pasta = sem_prefixo_verbatim(&pasta);
        self.emissor.liberar_pasta(&pasta);
        let loader = Arc::new(FolderLoader::from_project(pasta.clone(), &projeto));
        let ativo = ProjetoAtivo {
            pasta,
            editor: Editor::new(projeto),
            loader,
            somente_leitura,
        };
        let aberto = self.aberto(&ativo);
        *trava(&self.projeto) = Some(ativo);
        self.versao_projeto.fetch_add(1, Ordering::SeqCst);
        *trava(&self.mix) = MixCarregada::Nenhuma;
        self.emitir(evento::PROJETO, &aberto);
        aberto
    }

    /// RF-EDT-10: cria um projeto a partir de um MP4.
    pub fn importar_mp4(self: &Arc<Self>, caminho: &Path) -> Resultado<ProjetoAberto> {
        let ffmpeg = Ffmpeg::locate().map_err(|e| e.to_string())?;
        let info = ffmpeg.probe(caminho).map_err(|e| e.to_string())?;
        let video = info
            .video
            .clone()
            .ok_or("O arquivo escolhido não tem vídeo. Escolha um MP4 com vídeo.")?;
        if info.audio.is_none() {
            return Err("O vídeo escolhido não tem áudio para dublar.".into());
        }
        let nome = caminho
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Projeto".into());
        let pasta = pasta_livre(&self.pasta_projetos(), &nome);
        let midia = pasta.join("midia");
        fs::create_dir_all(&midia)
            .map_err(|e| format!("Não foi possível criar a pasta do projeto: {e}"))?;
        let resultado = (|| -> Resultado<Project> {
            fs::copy(caminho, midia.join("video.mp4"))
                .map_err(|e| format!("Não foi possível copiar o vídeo: {e}"))?;
            let cancelar = AtomicBool::new(false);
            ffmpeg
                .extract_audio(caminho, &midia.join("original.wav"), &|_| {}, &cancelar)
                .map_err(|e| e.to_string())?;
            let wav = dubsim_audio::wav::read_wav(&midia.join("original.wav"))
                .map_err(|e| e.to_string())?;
            let duracao_audio = (wav.samples.len() as u64 / wav.channels.max(1) as u64) * 1000
                / wav.sample_rate.max(1) as u64;
            let original = MediaSource {
                id: SourceId::new("original"),
                file: "midia/original.wav".into(),
                duration_ms: duracao_audio,
                sample_rate: wav.sample_rate,
                channels: wav.channels,
            };
            let video_ref = VideoRef {
                file: "midia/video.mp4".into(),
                duration_ms: info.duration_ms,
                width: video.width,
                height: video.height,
                fps_num: video.fps_num,
                fps_den: video.fps_den,
            };
            let id = ProjectId::new(
                pasta
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or(nome.clone()),
            );
            let projeto = Project::from_import(id, nome.clone(), video_ref, original);
            dubsim_project::save(&pasta, &projeto).map_err(|e| e.to_string())?;
            Ok(projeto)
        })();
        let projeto = match resultado {
            Ok(p) => p,
            Err(e) => {
                let _ = fs::remove_dir_all(&pasta);
                return Err(e);
            }
        };
        let aberto = self.ativar(pasta.clone(), projeto, false);
        self.registrar_recente(&aberto);
        Ok(aberto)
    }

    /// RF-EDT-19: faixa de áudio extra (instrumental, música, efeito) a partir de qualquer
    /// arquivo que o FFmpeg leia (MP3, WAV, OGG, M4A, ou o áudio de um vídeo).
    pub fn importar_audio(self: &Arc<Self>, caminho: &Path) -> Resultado<ProjetoAberto> {
        let pasta = {
            let g = trava(&self.projeto);
            let p = g.as_ref().ok_or("Nenhum projeto aberto.")?;
            if p.somente_leitura {
                return Err(
                    "Este projeto é do anfitrião da sala e não pode ser editado aqui.".into(),
                );
            }
            p.pasta.clone()
        };
        let ffmpeg = Ffmpeg::locate().map_err(|e| e.to_string())?;
        let midia = pasta.join("midia");
        fs::create_dir_all(&midia).map_err(|e| e.to_string())?;
        let mut n = 1;
        while midia.join(format!("audio-{n}.wav")).exists() {
            n += 1;
        }
        let destino = midia.join(format!("audio-{n}.wav"));
        let cancelar = AtomicBool::new(false);
        ffmpeg
            .extract_audio(caminho, &destino, &|_| {}, &cancelar)
            .map_err(|e| {
                format!(
                    "Não foi possível ler o áudio de «{}»: {e}",
                    caminho.display()
                )
            })?;
        let wav = dubsim_audio::wav::read_wav(&destino).map_err(|e| e.to_string())?;
        let duracao = (wav.samples.len() as u64 / wav.channels.max(1) as u64) * 1000
            / wav.sample_rate.max(1) as u64;
        let fonte = MediaSource {
            id: SourceId::new(format!("audio-{n}")),
            file: format!("midia/audio-{n}.wav"),
            duration_ms: duracao,
            sample_rate: wav.sample_rate,
            channels: wav.channels,
        };
        let nome = caminho
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("Áudio {n}"));
        // o carregador de áudio do projeto precisa conhecer a fonte nova (bug de 01/12/2026:
        // "o arquivo de áudio 'audio-2' não está no projeto")
        let r = self.com_projeto(|p| {
            p.loader.add_source(fonte.clone());
            p.editor
                .add_audio_layer(fonte, &nome)
                .map_err(|e| e.to_string())
        });
        let (_, aberto) = match r {
            Ok(v) => v,
            Err(e) => {
                let _ = fs::remove_file(&destino);
                return Err(e);
            }
        };
        self.salvar_automatico();
        Ok(aberto)
    }

    /// Biblioteca: apaga a pasta da cena (só dentro da pasta de projetos do app).
    /// Pasta de uma cena da biblioteca (recusa caminhos fora dela).
    fn pasta_da_biblioteca(&self, pasta: &Path) -> Resultado<PathBuf> {
        let alvo = fs::canonicalize(pasta).map_err(|_| "Essa cena não existe mais.".to_string())?;
        if !self.dentro_da_biblioteca(&alvo) {
            return Err("Essa pasta não é uma cena da biblioteca.".into());
        }
        Ok(alvo)
    }

    pub fn remover_da_biblioteca(self: &Arc<Self>, pasta: &Path) -> Resultado<()> {
        let alvo = fs::canonicalize(pasta).map_err(|_| "Essa cena não existe mais.".to_string())?;
        if !self.dentro_da_biblioteca(&alvo) {
            return Err("Só dá para remover cenas da biblioteca do app.".into());
        }
        let aberta = trava(&self.projeto)
            .as_ref()
            .is_some_and(|p| fs::canonicalize(&p.pasta).ok().as_ref() == Some(&alvo));
        if aberta {
            if let Some(m) = trava(&self.motor).as_ref() {
                m.pause();
            }
            *trava(&self.projeto) = None;
            *trava(&self.mix) = MixCarregada::Nenhuma;
        }
        fs::remove_dir_all(&alvo).map_err(|e| format!("Não foi possível apagar a cena: {e}"))?;
        let chave = pasta.to_string_lossy().into_owned();
        let lista: Vec<ProjetoResumo> = self
            .recentes()
            .into_iter()
            .filter(|r| r.pasta != chave)
            .collect();
        if let Ok(b) = serde_json::to_vec_pretty(&lista) {
            let _ = fs::write(self.arquivo_recentes(), b);
        }
        Ok(())
    }

    /// Biblioteca: muda o nome da cena (aberta ou não).
    pub fn renomear_cena(self: &Arc<Self>, pasta: &Path, nome: &str) -> Resultado<()> {
        let aberta = trava(&self.projeto)
            .as_ref()
            .is_some_and(|p| p.pasta == pasta && !p.somente_leitura);
        if aberta {
            self.aplicar(Edit::RenameProject {
                name: nome.to_string(),
            })?;
            self.salvar()?;
            return Ok(());
        }
        let mut p = dubsim_project::load(pasta).map_err(|e| e.to_string())?;
        let nome = nome.trim();
        if nome.is_empty() {
            return Err("O nome não pode ficar vazio.".into());
        }
        p.name = nome.to_string();
        dubsim_project::save(pasta, &p).map_err(|e| e.to_string())
    }

    /// RF-PRJ-01 e 03: abre a pasta do projeto, recuperando o salvamento automático se for mais novo.
    pub fn abrir(self: &Arc<Self>, pasta: &Path) -> Resultado<ProjetoAberto> {
        let projeto = match dubsim_project::recover(pasta).map_err(|e| e.to_string())? {
            Some(p) => p,
            None => dubsim_project::load(pasta).map_err(|e| e.to_string())?,
        };
        let aberto = self.ativar(pasta.to_path_buf(), projeto, false);
        self.registrar_recente(&aberto);
        Ok(aberto)
    }

    pub fn salvar(self: &Arc<Self>) -> Resultado<ProjetoAberto> {
        let ((), aberto) = self.com_projeto(|p| {
            if p.somente_leitura {
                return Ok(());
            }
            dubsim_project::save(&p.pasta, p.editor.project()).map_err(|e| e.to_string())?;
            p.editor.mark_saved();
            Ok(())
        })?;
        self.registrar_recente(&aberto);
        Ok(aberto)
    }

    /// RF-LAN-14: procura na biblioteca a cena de id `cena` na revisão `versao`.
    pub fn procurar_cena(&self, cena: &str, versao: &str) -> Option<PathBuf> {
        let entradas = self
            .raizes_da_biblioteca()
            .into_iter()
            .filter_map(|r| fs::read_dir(r).ok())
            .flat_map(|d| d.flatten());
        for e in entradas {
            let pasta = e.path();
            if let Ok(p) = dubsim_project::load(&pasta) {
                if p.id.as_str() == cena && p.revision() == versao {
                    return Some(pasta);
                }
            }
        }
        None
    }

    /// Abre uma cena da biblioteca para uma rodada na sala: sem os takes de rodadas
    /// anteriores (apagados do disco) e, para quem não é o anfitrião, só leitura.
    pub fn abrir_cena_para_rodada(
        self: &Arc<Self>,
        pasta: &Path,
        somente_leitura: bool,
    ) -> Resultado<ProjetoAberto> {
        let projeto = dubsim_project::load(pasta).map_err(|e| e.to_string())?;
        let projeto = if projeto.takes.is_empty() {
            projeto
        } else {
            let mut ed = dubsim_project::Editor::new(projeto);
            for a in ed.clear_takes() {
                let _ = fs::remove_file(pasta.join(a));
            }
            let p = ed.project().clone();
            dubsim_project::save(pasta, &p).map_err(|e| e.to_string())?;
            p
        };
        let aberto = self.ativar(pasta.to_path_buf(), projeto, somente_leitura);
        Ok(aberto)
    }

    /// Guarda um pacote `.dub` recebido pela rede e o importa na biblioteca (fica no PC
    /// para não precisar baixar de novo). Devolve a pasta nova.
    pub fn importar_bytes_na_biblioteca(&self, bytes: &[u8]) -> Resultado<PathBuf> {
        let tmp = self.pastas.dados.join("tmp");
        fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let arquivo = tmp.join(format!("recebida-{}.dub", agora_ms()));
        crate::sessao::gravar_duravel(&arquivo, bytes)?;
        let r = (|| {
            let manifesto = dubsim_project::ler_manifesto(&arquivo).map_err(|e| e.to_string())?;
            let pasta = pasta_livre(&self.pasta_projetos(), &manifesto.nome);
            dubsim_project::importar_pacote(&arquivo, &pasta).map_err(|e| e.to_string())?;
            Ok(pasta)
        })();
        let _ = fs::remove_file(&arquivo);
        r
    }

    /// Pacote `.dub` (sem gravações) de uma cena da biblioteca, sem abri-la.
    pub fn pacote_da_biblioteca(&self, pasta: &Path) -> Resultado<Vec<u8>> {
        let projeto = dubsim_project::load(pasta).map_err(|e| e.to_string())?;
        let tmp = self.pastas.dados.join("tmp");
        fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let destino = tmp.join(format!("indicada-{}.dub", agora_ms()));
        dubsim_project::exportar_pacote(pasta, &projeto, &destino, false)
            .map_err(|e| e.to_string())?;
        let b = fs::read(&destino).map_err(|e| e.to_string());
        let _ = fs::remove_file(&destino);
        b
    }

    /// RF-DUB-12: cada rodada de dublagem começa do zero. Descarta os takes da rodada
    /// anterior (e os arquivos deles) e salva. A edição da cena fica como está.
    pub fn nova_rodada(self: &Arc<Self>) -> Resultado<()> {
        let tem_takes = trava(&self.projeto)
            .as_ref()
            .is_some_and(|p| !p.somente_leitura && !p.editor.project().takes.is_empty());
        if !tem_takes {
            return Ok(());
        }
        self.com_projeto(|p| {
            let arquivos = p.editor.clear_takes();
            dubsim_project::save(&p.pasta, p.editor.project()).map_err(|e| e.to_string())?;
            p.editor.mark_saved();
            for a in arquivos {
                let _ = fs::remove_file(p.pasta.join(a));
            }
            Ok(())
        })?;
        *trava(&self.mix) = MixCarregada::Nenhuma;
        Ok(())
    }

    fn gravando(&self) -> bool {
        trava(&self.gravacoes)
            .values()
            .any(|g| g.fim.as_ref().is_some_and(|h| !h.is_finished()))
    }

    /// Renderiza a prévia do editor em segundo plano depois de uma edição, para o
    /// play responder na hora (vídeo e áudio têm prioridade sobre a mixagem).
    fn pre_renderizar(self: &Arc<Self>) {
        if trava(&self.motor).is_none() || self.gravando() {
            return;
        }
        let app = self.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(250));
            if !app.gravando() && !trava(&app.motor).as_ref().is_some_and(|m| m.is_playing()) {
                let _ = app.carregar_mix(MixPurpose::Scene);
            }
        });
    }

    /// Salvamento automático (RF-PRJ-02), chamado depois de cada alteração.
    fn salvar_automatico(self: &Arc<Self>) {
        self.pre_renderizar();
        let g = trava(&self.projeto);
        if let Some(p) = g.as_ref() {
            if !p.somente_leitura && p.editor.is_dirty() {
                let _ = dubsim_project::save_autosave(&p.pasta, p.editor.project());
            }
        }
    }

    pub fn aplicar(self: &Arc<Self>, edicao: Edit) -> Resultado<ProjetoAberto> {
        let ((), aberto) = self.com_projeto(|p| {
            if p.somente_leitura {
                return Err(
                    "Este projeto é do anfitrião da sala e não pode ser editado aqui.".into(),
                );
            }
            p.editor.apply(edicao).map_err(|e| e.to_string())
        })?;
        self.salvar_automatico();
        Ok(aberto)
    }

    pub fn desfazer(self: &Arc<Self>) -> Resultado<ProjetoAberto> {
        let (_, aberto) = self.com_projeto(|p| Ok(p.editor.undo()))?;
        self.salvar_automatico();
        Ok(aberto)
    }

    pub fn refazer(self: &Arc<Self>) -> Resultado<ProjetoAberto> {
        let (_, aberto) = self.com_projeto(|p| Ok(p.editor.redo()))?;
        self.salvar_automatico();
        Ok(aberto)
    }

    pub fn forma_de_onda(&self, fonte: &str, pontos: usize) -> Resultado<Vec<f32>> {
        let loader = {
            let g = trava(&self.projeto);
            g.as_ref().ok_or("Nenhum projeto aberto.")?.loader.clone()
        };
        let audio = loader
            .load(&SourceId::new(fonte))
            .map_err(|e| e.to_string())?;
        Ok(dubsim_audio::peaks(&audio, pontos.clamp(1, 20_000)))
    }

    // ------------------------------------------------------------------ pacote .dub e biblioteca

    /// RF-PRJ-10: importa um pacote `.dub` para a biblioteca e abre a cena.
    pub fn importar_pacote(self: &Arc<Self>, caminho: &Path) -> Resultado<ProjetoAberto> {
        let manifesto = dubsim_project::ler_manifesto(caminho).map_err(|e| e.to_string())?;
        let pasta = pasta_livre(&self.pasta_projetos(), &manifesto.nome);
        let projeto =
            dubsim_project::importar_pacote(caminho, &pasta).map_err(|e| e.to_string())?;
        let aberto = self.ativar(pasta, projeto, false);
        self.registrar_recente(&aberto);
        Ok(aberto)
    }

    /// RF-PRJ-09: gera o pacote `.dub` do projeto aberto.
    pub fn exportar_pacote(
        self: &Arc<Self>,
        destino: &Path,
        incluir_gravacoes: bool,
    ) -> Resultado<()> {
        let (pasta, projeto, somente_leitura) = {
            let g = trava(&self.projeto);
            let p = g.as_ref().ok_or("Nenhum projeto aberto.")?;
            (
                p.pasta.clone(),
                p.editor.project().clone(),
                p.somente_leitura,
            )
        };
        if !somente_leitura {
            self.salvar()?;
        }
        dubsim_project::exportar_pacote(&pasta, &projeto, destino, incluir_gravacoes)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// RF-PRJ-11: todos os projetos da pasta do app, do mais recente ao mais antigo.
    pub fn biblioteca(&self) -> Vec<ProjetoResumo> {
        let classificacoes: BTreeMap<String, Option<String>> = self
            .recentes()
            .into_iter()
            .map(|r| (r.pasta, r.classificacao))
            .collect();
        let mut lista = Vec::new();
        let entradas = self
            .raizes_da_biblioteca()
            .into_iter()
            .filter_map(|r| fs::read_dir(r).ok())
            .flat_map(|d| d.flatten());
        for e in entradas {
            let pasta = e.path();
            let arquivo = pasta.join(dubsim_project::PROJECT_FILE);
            let Ok(p) = dubsim_project::load(&pasta) else {
                continue;
            };
            let atualizado = fs::metadata(&arquivo)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or_default();
            let chave = pasta.to_string_lossy().into_owned();
            lista.push(ProjetoResumo {
                classificacao: classificacoes.get(&chave).cloned().flatten(),
                pasta: chave,
                nome: p.name.clone(),
                duracao_ms: p.duration_ms,
                personagens: p.characters.len(),
                falas: p.lines.len(),
                atualizado_em_ms: atualizado,
                cena_id: p.id.as_str().to_string(),
                versao: p.revision(),
                capa: self.capa_da_cena(&pasta, &p),
            });
        }
        lista.sort_by_key(|r| std::cmp::Reverse(r.atualizado_em_ms));
        lista
    }

    /// Capa da cena: `capa.*` escolhida pelo usuário ou, sem ela, o primeiro quadro do
    /// vídeo (guardado em `.miniatura.jpg` na pasta da cena).
    fn capa_da_cena(&self, pasta: &Path, p: &dubsim_project::Project) -> Option<String> {
        self.emissor.liberar_pasta(pasta);
        if let Some(c) = capa_escolhida(pasta) {
            return Some(c.to_string_lossy().into_owned());
        }
        let mini = pasta.join(MINIATURA);
        if !mini.is_file() {
            let video = pasta.join(&p.video.as_ref()?.file);
            let ffmpeg = Ffmpeg::locate().ok()?;
            ffmpeg.frame_jpeg(&video, 0, &mini).ok()?;
        }
        Some(mini.to_string_lossy().into_owned())
    }

    /// Escolhe (ou tira, com `None`) a capa da cena. Sem capa, vale o primeiro quadro.
    pub fn definir_capa(&self, pasta: &Path, imagem: Option<&Path>) -> Resultado<()> {
        let pasta = self.pasta_da_biblioteca(pasta)?;
        if let Some(origem) = imagem {
            let ext = extensao_de_imagem(origem)?;
            limite_de_imagem(origem)?;
            let destino = pasta.join(format!("capa.{ext}"));
            let temp = pasta.join(format!("capa-nova.{ext}"));
            fs::copy(origem, &temp).map_err(|e| format!("Não foi possível copiar a capa: {e}"))?;
            remover_capas(&pasta);
            fs::rename(&temp, &destino).map_err(|e| e.to_string())?;
        } else {
            remover_capas(&pasta);
        }
        Ok(())
    }

    // ------------------------------------------------------------------ pasta das cenas

    /// Onde as próximas cenas (e os takes delas) serão guardadas.
    pub fn pasta_projetos(&self) -> PathBuf {
        sem_prefixo_verbatim(&trava(&self.pasta_projetos))
    }

    /// Pastas lidas pela biblioteca: a atual primeiro, depois a padrão e as usadas antes
    /// (as cenas que já estavam nelas não somem ao trocar de pasta).
    fn raizes_da_biblioteca(&self) -> Vec<PathBuf> {
        let mut r = vec![self.pasta_projetos(), self.pastas.projetos.clone()];
        r.extend(
            ler_config_pastas(&self.pastas.dados)
                .anteriores
                .iter()
                .map(|p| sem_prefixo_verbatim(p)),
        );
        let mut vistas = std::collections::BTreeSet::new();
        r.retain(|p| {
            let chave = fs::canonicalize(p).unwrap_or_else(|_| p.clone());
            p.is_dir() && vistas.insert(chave)
        });
        r
    }

    /// A pasta é uma cena dentro de uma das pastas da biblioteca?
    fn dentro_da_biblioteca(&self, alvo: &Path) -> bool {
        alvo.join(dubsim_project::PROJECT_FILE).is_file()
            && self.raizes_da_biblioteca().iter().any(|r| {
                fs::canonicalize(r).is_ok_and(|raiz| alvo != raiz && alvo.starts_with(&raiz))
            })
    }

    pub fn pasta_das_cenas(&self) -> PastaDasCenas {
        let atual = self.pasta_projetos();
        let anteriores = self
            .raizes_da_biblioteca()
            .into_iter()
            .filter(|p| p != &atual && p != &self.pastas.projetos)
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        PastaDasCenas {
            atual: atual.to_string_lossy().into_owned(),
            padrao: self.pastas.projetos.to_string_lossy().into_owned(),
            anteriores,
        }
    }

    /// Troca a pasta onde as próximas cenas e gravações serão guardadas (outro disco ou
    /// pasta). `None` volta à pasta padrão. As cenas já criadas ficam onde estão e
    /// continuam na biblioteca.
    pub fn definir_pasta_das_cenas(&self, pasta: Option<&Path>) -> Resultado<PastaDasCenas> {
        let nova = match pasta {
            None => self.pastas.projetos.clone(),
            Some(p) => validar_pasta_das_cenas(p)?,
        };
        let antiga = self.pasta_projetos();
        let mut cfg = ler_config_pastas(&self.pastas.dados);
        if antiga != nova && antiga != self.pastas.projetos && !cfg.anteriores.contains(&antiga) {
            cfg.anteriores.push(antiga);
        }
        cfg.anteriores.retain(|p| p != &nova);
        cfg.projetos = (nova != self.pastas.projetos).then(|| nova.clone());
        let _ = fs::create_dir_all(&self.pastas.dados);
        let bytes = serde_json::to_vec_pretty(&cfg).map_err(|e| e.to_string())?;
        fs::write(self.pastas.dados.join(ARQUIVO_PASTAS), bytes)
            .map_err(|e| format!("Não foi possível guardar a pasta escolhida: {e}"))?;
        *trava(&self.pasta_projetos) = nova;
        Ok(self.pasta_das_cenas())
    }

    // ------------------------------------------------------------------ recentes

    fn arquivo_recentes(&self) -> PathBuf {
        self.pastas.dados.join("recentes.json")
    }

    pub fn recentes(&self) -> Vec<ProjetoResumo> {
        let lista: Vec<ProjetoResumo> = fs::read(self.arquivo_recentes())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        lista
            .into_iter()
            .filter(|r| Path::new(&r.pasta).join("projeto.json").exists())
            .collect()
    }

    fn registrar_recente(&self, aberto: &ProjetoAberto) {
        self.registrar_recente_com(aberto, None);
    }

    fn registrar_recente_com(&self, aberto: &ProjetoAberto, classificacao: Option<String>) {
        let mut lista = self.recentes();
        let anterior = lista
            .iter()
            .find(|r| r.pasta == aberto.pasta)
            .and_then(|r| r.classificacao.clone());
        lista.retain(|r| r.pasta != aberto.pasta);
        let p = &aberto.projeto;
        lista.insert(
            0,
            ProjetoResumo {
                pasta: aberto.pasta.clone(),
                nome: p.name.clone(),
                duracao_ms: p.duration_ms,
                personagens: p.characters.len(),
                falas: p.lines.len(),
                classificacao: classificacao.or(anterior),
                atualizado_em_ms: agora_ms(),
                cena_id: p.id.as_str().to_string(),
                versao: p.revision(),
                capa: None,
            },
        );
        lista.truncate(20);
        if let Ok(b) = serde_json::to_vec_pretty(&lista) {
            let _ = fs::write(self.arquivo_recentes(), b);
        }
    }

    // ------------------------------------------------------------------ reprodução

    /// Renderiza e carrega no motor a mixagem pedida.
    fn carregar_mix(self: &Arc<Self>, finalidade: MixPurpose) -> Resultado<Arc<AudioEngine>> {
        self.carregar_mix_trecho(finalidade, None)
    }

    /// Como [`Self::carregar_mix`], mas renderizando só o trecho pedido (gravação e
    /// ensaio): o resto do buffer fica em silêncio, então a gravação começa sem esperar
    /// a mixagem da cena inteira.
    fn carregar_mix_trecho(
        self: &Arc<Self>,
        finalidade: MixPurpose,
        trecho: Option<(Ms, Ms)>,
    ) -> Resultado<Arc<AudioEngine>> {
        let motor = self.motor()?;
        let cache = match (&finalidade, trecho) {
            (MixPurpose::Editor, None) => Some(true),
            (MixPurpose::Scene, None) => Some(false),
            _ => None,
        };
        let versao = self.versao_projeto.load(Ordering::SeqCst);
        if let Some(com) = cache {
            if *trava(&self.mix) == MixCarregada::Editor(versao, com) {
                return Ok(motor);
            }
        }
        let (plano, loader) = {
            let g = trava(&self.projeto);
            let p = g.as_ref().ok_or("Nenhum projeto aberto.")?;
            (p.editor.project().mix_plan(finalidade), p.loader.clone())
        };
        let amostras = match trecho {
            None => dubsim_audio::render(&plano, loader.as_ref(), 0, plano.duration_ms, TAXA)
                .map_err(|e| e.to_string())?,
            Some((de, ate)) => {
                let ate = ate.min(plano.duration_ms).max(de);
                let parte = dubsim_audio::render(&plano, loader.as_ref(), de, ate, TAXA)
                    .map_err(|e| e.to_string())?;
                let inicio = (de * TAXA as u64 / 1000) as usize * 2;
                let mut v = vec![0.0f32; inicio];
                v.extend_from_slice(&parte);
                v
            }
        };
        motor.load_mix(Arc::new(amostras));
        *trava(&self.mix) = match cache {
            Some(com) => MixCarregada::Editor(versao, com),
            None => MixCarregada::Outra,
        };
        Ok(motor)
    }

    /// Toca a cena. `com_gravacoes`: estreia e nota (takes ativos no lugar da voz
    /// original); o editor toca a cena sem gravações.
    pub fn tocar(
        self: &Arc<Self>,
        de_ms: Ms,
        ate_ms: Option<Ms>,
        com_gravacoes: bool,
    ) -> Resultado<()> {
        let finalidade = if com_gravacoes {
            MixPurpose::Editor
        } else {
            MixPurpose::Scene
        };
        let motor = self.carregar_mix(finalidade)?;
        motor.play(de_ms, ate_ms);
        Ok(())
    }

    pub fn pausar(self: &Arc<Self>) -> Resultado<()> {
        if let Some(m) = trava(&self.motor).as_ref() {
            m.pause();
        }
        Ok(())
    }

    pub fn posicionar(self: &Arc<Self>, ms: Ms) -> Resultado<()> {
        let motor = self.motor()?;
        motor.seek(ms);
        self.emitir(
            evento::RELOGIO,
            &Relogio {
                posicao_ms: ms,
                tocando: motor.is_playing(),
            },
        );
        Ok(())
    }

    fn fala(&self, fala: &str) -> Resultado<dubsim_domain::Line> {
        let g = trava(&self.projeto);
        let p = g.as_ref().ok_or("Nenhum projeto aberto.")?;
        p.editor
            .project()
            .lines
            .iter()
            .find(|l| l.id.as_str() == fala)
            .cloned()
            .ok_or_else(|| format!("A fala «{fala}» não existe neste projeto."))
    }

    /// Ensaio: toca a fala com a voz original (RF-DUB-04).
    pub fn ouvir_original(self: &Arc<Self>, fala: &str) -> Resultado<()> {
        let linha = self.fala(fala)?;
        let motor = self.carregar_mix_trecho(
            MixPurpose::Rehearsal {
                line: linha.id.clone(),
            },
            Some((linha.start_ms.saturating_sub(500), linha.end_ms + 300)),
        )?;
        motor.play(linha.start_ms.saturating_sub(500), Some(linha.end_ms + 300));
        Ok(())
    }

    /// Ensaio só com o instrumental (A1, A2…; sem a voz original), para cantar junto
    /// (pedido de 13/12/2026).
    pub fn ouvir_instrumental(self: &Arc<Self>, fala: &str) -> Resultado<()> {
        let linha = self.fala(fala)?;
        let motor = self.carregar_mix_trecho(
            MixPurpose::Recording {
                line: linha.id.clone(),
            },
            Some((linha.start_ms.saturating_sub(500), linha.end_ms + 300)),
        )?;
        motor.play(linha.start_ms.saturating_sub(500), Some(linha.end_ms + 300));
        Ok(())
    }

    pub fn ouvir_take(self: &Arc<Self>, take: &str) -> Resultado<()> {
        let (inicio, fim) = {
            let g = trava(&self.projeto);
            let p = g.as_ref().ok_or("Nenhum projeto aberto.")?;
            let t = p
                .editor
                .project()
                .takes
                .iter()
                .find(|t| t.id.as_str() == take)
                .ok_or_else(|| format!("O take «{take}» não existe."))?;
            let inicio = t.start_ms + t.trim_in_ms;
            (inicio, inicio + t.duration_ms)
        };
        // a gravação pedida com as camadas de fundo (sem o A0 e sem outros takes). Começa
        // com o mesmo pré-roll da gravação (pedido de 02/12/2026): o jogador ouve a entrada
        // e confere se a voz encaixa no tempo.
        let de = inicio.saturating_sub(PRE_ROLL_MS);
        let motor = self.carregar_mix_trecho(
            MixPurpose::Take {
                take: dubsim_domain::TakeId::new(take),
            },
            Some((de, fim)),
        )?;
        motor.play(de, Some(fim));
        Ok(())
    }

    // ------------------------------------------------------------------ dispositivos

    pub fn dispositivos(self: &Arc<Self>) -> Resultado<Dispositivos> {
        Ok(converter_dispositivos(&self.motor()?.devices()))
    }

    pub fn escolher_entrada(self: &Arc<Self>, participante: &str, id: &str) -> Resultado<()> {
        self.motor()?
            .set_input(&ParticipantId::new(participante), Some(id))
            .map_err(|e| e.to_string())?;
        trava(&self.entradas).insert(participante.into(), id.into());
        trava(&self.entradas_abertas).insert(participante.into());
        self.guardar_microfone(participante, id);
        Ok(())
    }

    fn arquivo_microfones(&self) -> PathBuf {
        self.pastas.dados.join("microfones.json")
    }

    /// Microfone escolhido por jogador, guardado neste PC: o app não troca sozinho para o
    /// "padrão" do Windows a cada tela ou rodada.
    fn microfones_salvos(&self) -> BTreeMap<String, String> {
        fs::read(self.arquivo_microfones())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn guardar_microfone(&self, participante: &str, id: &str) {
        let mut m = self.microfones_salvos();
        m.insert(participante.to_string(), id.to_string());
        // o último escolhido vale para quem ainda não escolheu (ex.: novo id de sala)
        m.insert("*".into(), id.to_string());
        let _ = fs::create_dir_all(&self.pastas.dados);
        if let Ok(b) = serde_json::to_vec_pretty(&m) {
            let _ = fs::write(self.arquivo_microfones(), b);
        }
    }

    /// Microfone a usar para o jogador: o escolhido agora, o guardado deste jogador, o
    /// último escolhido neste PC ou, se nenhum desses estiver ligado, o padrão.
    fn microfone_de(&self, participante: &str, lista: &dubsim_audio::Devices) -> Option<String> {
        let ligado = |id: &String| lista.entradas.iter().any(|d| &d.id == id);
        let salvos = self.microfones_salvos();
        trava(&self.entradas)
            .get(participante)
            .cloned()
            .filter(ligado)
            .or_else(|| salvos.get(participante).cloned().filter(ligado))
            .or_else(|| salvos.get("*").cloned().filter(ligado))
            .or_else(|| {
                lista
                    .entradas
                    .iter()
                    .find(|d| d.padrao)
                    .map(|d| d.id.clone())
            })
            .or_else(|| lista.entradas.first().map(|d| d.id.clone()))
    }

    /// Abre o microfone do jogador (para o medidor de nível) sem trocar o que já está
    /// aberto. Devolve o id do microfone em uso.
    pub fn abrir_entrada(self: &Arc<Self>, participante: &str) -> Resultado<Option<String>> {
        if trava(&self.entradas_abertas).contains(participante) {
            if let Some(id) = trava(&self.entradas).get(participante).cloned() {
                return Ok(Some(id));
            }
        }
        let motor = self.motor()?;
        let Some(id) = self.microfone_de(participante, &motor.devices()) else {
            return Ok(None);
        };
        motor
            .set_input(&ParticipantId::new(participante), Some(&id))
            .map_err(|e| e.to_string())?;
        trava(&self.entradas).insert(participante.into(), id.clone());
        trava(&self.entradas_abertas).insert(participante.into());
        Ok(Some(id))
    }

    /// Entrada virtual (sem microfone) para testes de ponta a ponta.
    #[doc(hidden)]
    pub fn entrada_virtual(
        self: &Arc<Self>,
        participante: &str,
    ) -> Resultado<dubsim_audio::VirtualInput> {
        let v = self
            .motor()?
            .virtual_input(&ParticipantId::new(participante), TAXA)
            .map_err(|e| e.to_string())?;
        trava(&self.entradas_abertas).insert(participante.into());
        Ok(v)
    }

    /// Volume de escuta (0 a 2): só o que o jogador ouve; não muda takes nem exportação.
    pub fn volume_saida(self: &Arc<Self>, volume: f32) -> Resultado<()> {
        self.motor()?.set_output_volume(volume);
        Ok(())
    }

    pub fn escolher_saida(self: &Arc<Self>, id: &str) -> Resultado<()> {
        self.motor()?
            .set_output(Some(id))
            .map_err(|e| e.to_string())
    }

    // ------------------------------------------------------------------ gravação

    /// Grava uma fala: pré-roll com contagem, gravação, pós-roll, nota e take ativo.
    pub fn iniciar_gravacao(
        self: &Arc<Self>,
        participante: &str,
        fala: &str,
        ouvir_original: bool,
    ) -> Resultado<()> {
        if self.gravando() {
            return Err("Já existe uma gravação em andamento.".into());
        }
        let linha = self.fala(fala)?;
        self.sessoes
            .verificar_gravacao(self, participante, &linha)?;
        let finalidade = if ouvir_original {
            MixPurpose::RecordingWithGuide {
                line: linha.id.clone(),
            }
        } else {
            MixPurpose::Recording {
                line: linha.id.clone(),
            }
        };
        let motor = self.carregar_mix_trecho(
            finalidade,
            Some((
                linha.start_ms.saturating_sub(PRE_ROLL_MS),
                linha.end_ms + POS_ROLL_MS,
            )),
        )?;
        let participante_id = ParticipantId::new(participante);
        if !trava(&self.entradas_abertas).contains(participante) {
            let entrada = self.microfone_de(participante, &motor.devices());
            motor
                .set_input(&participante_id, entrada.as_deref())
                .map_err(|e| e.to_string())?;
            if let Some(id) = entrada {
                trava(&self.entradas).insert(participante.into(), id);
            }
            trava(&self.entradas_abertas).insert(participante.into());
        }

        let (pasta, take_id) = {
            let g = trava(&self.projeto);
            let p = g.as_ref().ok_or("Nenhum projeto aberto.")?;
            let n = p.editor.project().takes.len() + 1;
            let mut id = format!("take-{n}");
            let mut k = n;
            while p.editor.project().takes.iter().any(|t| t.id.as_str() == id)
                || p.pasta.join("takes").join(format!("{id}.wav")).exists()
            {
                k += 1;
                id = format!("take-{k}");
            }
            (p.pasta.clone(), id)
        };
        let dir_takes = pasta.join("takes");
        fs::create_dir_all(&dir_takes)
            .map_err(|e| format!("Não foi possível criar a pasta dos takes: {e}"))?;
        let arquivo = dir_takes.join(format!("{take_id}.wav"));

        let inicio = linha.start_ms.saturating_sub(PRE_ROLL_MS);
        let fim = linha.end_ms + POS_ROLL_MS;
        // O pré-roll e o pós-roll tocam, mas o microfone só grava a janela da fala
        // (pedido de 02/12/2026): a gravação começa no início da fala e para no fim dela.
        motor.play(inicio, Some(fim));

        let parar = Arc::new(AtomicBool::new(false));
        let slot: SlotTake = Arc::new(Mutex::new(None));
        let app = self.clone();
        let (p2, f2, parar2, slot2, motor2) = (
            participante.to_string(),
            linha.clone(),
            parar.clone(),
            slot.clone(),
            motor.clone(),
        );
        let fim_thread = thread::spawn(move || {
            let mut ultimo = None;
            let mut gravando = false;
            let mut gravado: Option<Resultado<dubsim_audio::RecordedTake>> = None;
            loop {
                let pos = motor2.position_ms();
                let falta = f2.start_ms.saturating_sub(pos);
                let contagem = if pos < f2.start_ms {
                    Some(falta.div_ceil(1000).min(3) as u8)
                } else {
                    None
                };
                if contagem != ultimo {
                    ultimo = contagem;
                    app.emitir(
                        evento::GRAVACAO,
                        &EstadoGravacao {
                            participante: p2.clone(),
                            fala: f2.id.to_string(),
                            fase: if contagem.is_some() {
                                "contagem"
                            } else {
                                "gravando"
                            },
                            contagem,
                            mensagem: None,
                        },
                    );
                }
                if !gravando && gravado.is_none() && pos >= f2.start_ms && pos < f2.end_ms {
                    match motor2.start_recording(&participante_id, &arquivo) {
                        Ok(()) => gravando = true,
                        Err(e) => {
                            gravado = Some(Err(e.to_string()));
                            break;
                        }
                    }
                }
                if gravando && pos >= f2.end_ms {
                    gravado = Some(
                        motor2
                            .stop_recording(&participante_id)
                            .map_err(|e| e.to_string()),
                    );
                    gravando = false;
                }
                if parar2.load(Ordering::SeqCst) || pos >= fim || !motor2.is_playing() {
                    break;
                }
                // perto do início ou do fim da fala, olha o relógio mais vezes
                let perto = if gravando {
                    f2.end_ms.saturating_sub(pos) < 40
                } else {
                    gravado.is_none() && falta < 40
                };
                thread::sleep(Duration::from_millis(if perto { 1 } else { 15 }));
            }
            motor2.pause();
            if gravando {
                gravado = Some(
                    motor2
                        .stop_recording(&participante_id)
                        .map_err(|e| e.to_string()),
                );
            }
            let r = match gravado {
                Some(Ok(g)) => app.concluir_take(&p2, &f2, TakeId::new(take_id), g),
                Some(Err(e)) => Err(e),
                None => Err(GRAVACAO_ANTES_DA_FALA.to_string()),
            };
            let estado = match &r {
                Ok(_) => EstadoGravacao {
                    participante: p2.clone(),
                    fala: f2.id.to_string(),
                    fase: "concluida",
                    contagem: None,
                    mensagem: None,
                },
                Err(e) if e == GRAVACAO_ANTES_DA_FALA => EstadoGravacao {
                    participante: p2.clone(),
                    fala: f2.id.to_string(),
                    fase: "cancelada",
                    contagem: None,
                    mensagem: None,
                },
                Err(e) => EstadoGravacao {
                    participante: p2.clone(),
                    fala: f2.id.to_string(),
                    fase: "erro",
                    contagem: None,
                    mensagem: Some(e.clone()),
                },
            };
            *trava(&slot2) = Some(r);
            app.emitir(evento::GRAVACAO, &estado);
        });
        trava(&self.gravacoes).insert(
            participante.into(),
            GravacaoAtiva {
                parar,
                resultado: slot,
                fim: Some(fim_thread),
            },
        );
        Ok(())
    }

    fn concluir_take(
        self: &Arc<Self>,
        participante: &str,
        linha: &dubsim_domain::Line,
        take_id: TakeId,
        gravado: dubsim_audio::RecordedTake,
    ) -> Resultado<TakeGravado> {
        let audio = dubsim_audio::wav::read_wav(&gravado.path).map_err(|e| e.to_string())?;
        let mono = mono(&audio.samples, audio.channels);
        let janela = dubsim_scoring::TakeWindow {
            line_start_ms: linha.start_ms as i64 - gravado.timeline_start_ms as i64,
            line_end_ms: linha.end_ms as i64 - gravado.timeline_start_ms as i64,
        };
        let nota = dubsim_scoring::score_take(
            &mono,
            audio.sample_rate,
            janela,
            &dubsim_scoring::Rules::v1(),
        );
        let guardada = StoredScore::from(&nota);
        let pasta = gravado
            .path
            .parent()
            .and_then(|p| p.parent())
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let relativo = gravado
            .path
            .strip_prefix(&pasta)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| format!("takes/{take_id}.wav"));
        let fonte = MediaSource {
            id: SourceId::new(take_id.as_str()),
            file: relativo,
            duration_ms: gravado.duration_ms,
            sample_rate: audio.sample_rate,
            channels: audio.channels,
        };
        let take = Take {
            id: take_id.clone(),
            line: linha.id.clone(),
            participant: ParticipantId::new(participante),
            source: fonte.id.clone(),
            start_ms: gravado.timeline_start_ms,
            trim_in_ms: 0,
            // o gravador para alguns ms depois do fim da fala: o take termina no fim dela
            duration_ms: match linha.end_ms.saturating_sub(gravado.timeline_start_ms) {
                0 => gravado.duration_ms,
                ate_o_fim => gravado.duration_ms.min(ate_o_fim),
            },
            gain_db: 0.0,
            effects: Default::default(),
            score: Some(guardada.clone()),
        };
        let ((), _) = self.com_projeto(|p| {
            p.editor
                .add_take(take.clone(), fonte.clone())
                .map_err(|e| e.to_string())?;
            p.editor
                .set_take_score(&take.id, guardada.clone())
                .map_err(|e| e.to_string())?;
            p.loader = Arc::new(FolderLoader::new(
                p.pasta.clone(),
                p.editor.project().sources.clone(),
            ));
            if !p.somente_leitura {
                dubsim_project::save(&p.pasta, p.editor.project()).map_err(|e| e.to_string())?;
                p.editor.mark_saved();
            }
            Ok(())
        })?;
        self.sessoes
            .take_entregue(self, participante, linha, &take, &gravado.path)?;
        Ok(TakeGravado {
            take,
            nota: guardada,
        })
    }

    /// Para a gravação (ou espera ela terminar sozinha) e devolve o take.
    pub fn parar_gravacao(self: &Arc<Self>, participante: &str) -> Resultado<TakeGravado> {
        let (parar, slot, fim) = {
            let mut g = trava(&self.gravacoes);
            let ativa = g
                .get_mut(participante)
                .ok_or("Nenhuma gravação deste jogador.")?;
            (
                ativa.parar.clone(),
                ativa.resultado.clone(),
                ativa.fim.take(),
            )
        };
        parar.store(true, Ordering::SeqCst);
        if let Some(h) = fim {
            let _ = h.join();
        }
        let r = trava(&slot)
            .clone()
            .unwrap_or_else(|| Err("A gravação não terminou.".into()));
        r
    }

    // ------------------------------------------------------------------ resultado e perfis

    fn com_perfis<T>(
        &self,
        f: impl FnOnce(&mut dubsim_scoring::ProfileStore, &mut Option<String>) -> Resultado<T>,
    ) -> Resultado<T> {
        let mut g = trava(&self.perfis);
        if g.is_none() {
            *g = Some(
                dubsim_scoring::ProfileStore::open(&self.pastas.dados.join("perfis"))
                    .map_err(|e| e.to_string())?,
            );
            // fotos de perfil visíveis para a interface (protocolo de assets)
            self.emissor
                .liberar_pasta(&self.pastas.dados.join("perfis").join("fotos"));
        }
        let store = g.as_mut().expect("aberto acima");
        let mut atual = trava(&self.perfil_atual);
        if atual.is_none() {
            let escolhido = fs::read_to_string(self.pastas.dados.join("perfil-atual.txt"))
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|id| store.get(id).is_some());
            *atual = match escolhido {
                Some(id) => Some(id),
                None => match store.list().into_iter().next() {
                    Some(p) => Some(p.id.clone()),
                    None => Some(
                        store
                            .create(&nome_generico())
                            .map_err(|e| e.to_string())?
                            .id,
                    ),
                },
            };
        }
        f(store, &mut atual)
    }

    /// Identificador deste computador (gerado uma vez e guardado nos dados do app). Junto
    /// com o perfil forma o id na sala da rede: estável para voltar à sala depois de cair.
    pub fn id_maquina(&self) -> String {
        let arquivo = self.pastas.dados.join("maquina.id");
        if let Ok(t) = fs::read_to_string(&arquivo) {
            let t = t.trim();
            if !t.is_empty() && t.len() <= 32 && t.chars().all(|c| c.is_ascii_alphanumeric()) {
                return t.to_string();
            }
        }
        let novo = format!(
            "{:x}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() ^ u128::from(std::process::id()) << 64)
                .unwrap_or_default()
                % 0xffff_ffff_ffff
        );
        let _ = fs::create_dir_all(&self.pastas.dados);
        let _ = fs::write(&arquivo, &novo);
        novo
    }

    fn arquivo_sala_recente(&self) -> PathBuf {
        self.pastas.dados.join("sala_recente.json")
    }

    /// Guarda a sala em que este PC entrou (para oferecer a volta ao abrir o app).
    pub fn guardar_sala_recente(&self, sala: &crate::dto::SalaRecente) {
        let _ = fs::create_dir_all(&self.pastas.dados);
        if let Ok(b) = serde_json::to_vec_pretty(sala) {
            let _ = fs::write(self.arquivo_sala_recente(), b);
        }
    }

    /// Sala em andamento de que este PC saiu sem querer (app fechado, queda), se for das
    /// últimas 12 horas.
    pub fn sala_recente(&self) -> Option<crate::dto::SalaRecente> {
        let s: crate::dto::SalaRecente =
            serde_json::from_slice(&fs::read(self.arquivo_sala_recente()).ok()?).ok()?;
        (agora_ms().saturating_sub(s.quando_ms) < 12 * 60 * 60 * 1000).then_some(s)
    }

    /// Saiu da sala de propósito (ou não quer voltar): não oferece mais a volta.
    pub fn esquecer_sala_recente(&self) {
        let _ = fs::write(self.arquivo_sala_recente(), b"null");
    }

    /// Foto do perfil atual como data URL (para mostrar aos amigos na sala). Sem foto ou
    /// grande demais (mais de 280 KB), `None`.
    pub fn foto_do_perfil(&self) -> Option<String> {
        let caminho = self.perfil_atual().ok()?.avatar?;
        let bytes = fs::read(&caminho).ok()?;
        if bytes.is_empty() || bytes.len() > 280 * 1024 {
            return None;
        }
        let tipo = match Path::new(&caminho)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref()
        {
            Some("png") => "image/png",
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("gif") => "image/gif",
            Some("webp") => "image/webp",
            _ => return None,
        };
        Some(format!("data:{tipo};base64,{}", base64(&bytes)))
    }

    pub fn perfil_atual(&self) -> Resultado<dubsim_scoring::Profile> {
        self.com_perfis(|s, atual| {
            let id = atual.clone().unwrap_or_default();
            s.get(&id).ok_or_else(|| "Perfil não encontrado.".into())
        })
    }

    pub fn perfis(&self) -> Resultado<Vec<dubsim_scoring::Profile>> {
        self.com_perfis(|s, _| Ok(s.list()))
    }

    pub fn criar_perfil(&self, nome: &str) -> Resultado<dubsim_scoring::Profile> {
        let p = self.com_perfis(|s, _| s.create(nome).map_err(|e| e.to_string()))?;
        self.escolher_perfil(&p.id)
    }

    pub fn escolher_perfil(&self, id: &str) -> Resultado<dubsim_scoring::Profile> {
        let p = self.com_perfis(|s, atual| {
            let p = s.get(id).ok_or("Perfil não encontrado.")?;
            *atual = Some(id.to_string());
            Ok(p)
        })?;
        let _ = fs::write(self.pastas.dados.join("perfil-atual.txt"), id);
        Ok(p)
    }

    /// Muda o nome do perfil atual.
    pub fn renomear_perfil(&self, nome: &str) -> Resultado<dubsim_scoring::Profile> {
        self.com_perfis(|s, atual| {
            let id = atual.clone().unwrap_or_default();
            s.rename(&id, nome).map_err(|e| e.to_string())
        })
    }

    /// Foto do perfil, passo 1: copia a imagem escolhida (até 10 MB) para a pasta de dados,
    /// onde a interface consegue mostrá-la no recorte. Devolve o caminho da cópia.
    pub fn preparar_foto(&self, origem: &Path) -> Resultado<String> {
        let ext = extensao_de_imagem(origem)?;
        limite_de_imagem(origem)?;
        let pasta = self.pastas.dados.join("perfis").join("fotos");
        fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
        let id = self.perfil_atual()?.id;
        let copia = pasta.join(format!("{id}-original-{}.{ext}", agora_ms()));
        fs::copy(origem, &copia).map_err(|e| format!("Não foi possível copiar a imagem: {e}"))?;
        self.emissor.liberar_pasta(&pasta);
        Ok(copia.to_string_lossy().into_owned())
    }

    /// Foto do perfil, passo 2: gira (quartos de volta), recorta e salva a foto do perfil
    /// atual. `original` é a cópia de [`App::preparar_foto`] (ou a original guardada).
    /// Sem `recorte`, usa a imagem inteira. GIF continua animado.
    pub fn definir_foto(
        &self,
        original: &Path,
        recorte: Option<dubsim_media::Recorte>,
        quartos: u8,
    ) -> Resultado<dubsim_scoring::Profile> {
        let pasta = self.pastas.dados.join("perfis").join("fotos");
        if !original.starts_with(&pasta) {
            return Err("Escolha a imagem de novo.".into());
        }
        let ext = extensao_de_imagem(original)?;
        limite_de_imagem(original)?;
        let id = self.perfil_atual()?.id;
        let saida_ext = if ext == "gif" { "gif" } else { "png" };
        let saida = pasta.join(format!("{id}-{}.{saida_ext}", agora_ms()));
        match (recorte, Ffmpeg::locate()) {
            (Some(r), Ok(ffmpeg)) => ffmpeg
                .crop_image(original, &saida, r, quartos, LADO_FOTO)
                .map_err(|e| format!("Não foi possível recortar a imagem: {e}"))?,
            _ => {
                let saida_copia = saida.with_extension(&ext);
                fs::copy(original, &saida_copia).map_err(|e| e.to_string())?;
                fs::rename(&saida_copia, &saida).ok();
            }
        }
        self.emissor.liberar_pasta(&pasta);
        let anterior = self.perfil_atual()?;
        let original_txt = original.to_string_lossy().into_owned();
        let p = self.com_perfis(|s, atual| {
            let id = atual.clone().unwrap_or_default();
            s.set_avatar(
                &id,
                Some(saida.to_string_lossy().into_owned()),
                Some(original_txt.clone()),
            )
            .map_err(|e| e.to_string())
        })?;
        // arquivos antigos saem (só os da nossa pasta)
        for velho in [anterior.avatar, anterior.avatar_original]
            .into_iter()
            .flatten()
        {
            let usado =
                Some(&velho) == p.avatar.as_ref() || Some(&velho) == p.avatar_original.as_ref();
            if !usado && Path::new(&velho).starts_with(&pasta) {
                let _ = fs::remove_file(velho);
            }
        }
        Ok(p)
    }

    // ------------------------------------------------------------------ aparência

    fn arquivo_aparencia(&self) -> PathBuf {
        self.pastas.dados.join("aparencia.json")
    }

    /// Personalização (sistema e por perfil): o app guarda o JSON da interface como está.
    pub fn aparencia(&self) -> serde_json::Value {
        self.emissor
            .liberar_pasta(&self.pastas.dados.join("aparencia"));
        fs::read(self.arquivo_aparencia())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(serde_json::Value::Null)
    }

    pub fn salvar_aparencia(&self, valor: &serde_json::Value) -> Resultado<()> {
        let b = serde_json::to_vec_pretty(valor).map_err(|e| e.to_string())?;
        if b.len() > 256 * 1024 {
            return Err("Personalização grande demais.".into());
        }
        fs::create_dir_all(&self.pastas.dados).map_err(|e| e.to_string())?;
        let temp = self.arquivo_aparencia().with_extension("json.tmp");
        fs::write(&temp, b).map_err(|e| e.to_string())?;
        fs::rename(&temp, self.arquivo_aparencia()).map_err(|e| e.to_string())
    }

    /// Imagem de fundo: copia (até 10 MB) para a pasta de dados e devolve o caminho.
    pub fn imagem_de_fundo(&self, origem: &Path) -> Resultado<String> {
        let ext = extensao_de_imagem(origem)?;
        limite_de_imagem(origem)?;
        let pasta = self.pastas.dados.join("aparencia");
        fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
        let destino = pasta.join(format!("fundo-{}.{ext}", agora_ms()));
        fs::copy(origem, &destino).map_err(|e| format!("Não foi possível copiar a imagem: {e}"))?;
        self.emissor.liberar_pasta(&pasta);
        Ok(destino.to_string_lossy().into_owned())
    }

    /// RF-SCO-03, 05, 07 e 08: nota da cena, desafios e XP do perfil atual.
    pub fn resultado_cena(self: &Arc<Self>) -> Resultado<ResultadoCena> {
        self.resultado_cena_com(true)
    }

    /// Como [`App::resultado_cena`]; `registrar = false` (espectador) não grava no perfil.
    pub fn resultado_cena_com(self: &Arc<Self>, registrar: bool) -> Resultado<ResultadoCena> {
        let aberto = self.projeto_aberto()?;
        let p = &aberto.projeto;
        let regras = dubsim_scoring::Rules::v1();
        let mut falas = Vec::new();
        let mut entradas = Vec::new();
        let mut somas: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for l in &p.lines {
            let take = p
                .active_takes
                .get(&l.id)
                .and_then(|id| p.takes.iter().find(|t| &t.id == id));
            let nota = take.and_then(|t| t.score.clone());
            let dur = l.end_ms.saturating_sub(l.start_ms);
            entradas.push((dur, nota.as_ref().map(|n| n.total)));
            if let Some(n) = &nota {
                for (k, v) in &n.components {
                    let e = somas.entry(k.clone()).or_default();
                    e.0 += *v as u64 * dur;
                    e.1 += dur;
                }
            }
            falas.push(ResultadoFala {
                fala: l.id.to_string(),
                personagem: l.character.to_string(),
                participante: take.map(|t| t.participant.to_string()),
                take: take.map(|t| t.id.to_string()),
                nota,
            });
        }
        let cena = dubsim_scoring::scene_score(&entradas, &regras);
        let componentes: BTreeMap<String, u8> = somas
            .into_iter()
            .map(|(k, (s, d))| (k, (s / d.max(1)) as u8))
            .collect();
        let entrada_desafios = dubsim_scoring::SceneResultInput {
            lines: p
                .lines
                .iter()
                .zip(&falas)
                .map(|(l, f)| dubsim_scoring::LineResultInput {
                    duration_ms: l.end_ms.saturating_sub(l.start_ms),
                    score: f.nota.as_ref().map(dubsim_scoring::LineScore::from_stored),
                })
                .collect(),
        };
        let desafios = dubsim_scoring::challenges_with(&entrada_desafios, &regras);
        let cumpridos = desafios.iter().filter(|d| d.concluido).count() as u32;
        // Registra no perfil uma vez por combinação de takes ativos.
        let chave = format!("{}|{:?}", aberto.pasta, p.active_takes);
        let mut xp_ganho = 0;
        if registrar
            && trava(&self.ultimo_registro).as_deref() != Some(chave.as_str())
            && !p.active_takes.is_empty()
        {
            let entrada = dubsim_scoring::ResultEntry {
                projeto: p.name.clone(),
                nota: cena.total,
                classificacao: cena.grade.clone(),
                em_ms: agora_ms(),
                desafios_cumpridos: cumpridos,
            };
            xp_ganho = self.com_perfis(|s, atual| {
                let id = atual.clone().unwrap_or_default();
                s.record(&id, entrada)
                    .map(|g| g.xp_ganho.min(u32::MAX as u64) as u32)
                    .map_err(|e| e.to_string())
            })?;
            *trava(&self.ultimo_registro) = Some(chave);
            self.registrar_recente_com(&aberto, Some(cena.grade.clone()));
        }
        Ok(ResultadoCena {
            nota: cena.total,
            classificacao: cena.grade,
            componentes,
            falas,
            xp_ganho,
            desafios: desafios
                .into_iter()
                .map(|d| Desafio {
                    id: d.id,
                    nome: d.nome,
                    concluido: d.concluido,
                })
                .collect(),
            regras_versao: regras.version,
        })
    }

    // ------------------------------------------------------------------ exportação

    fn progresso(&self, fase: &'static str, fracao: f32, destino: &Path, mensagem: Option<String>) {
        self.emitir(
            evento::EXPORTACAO,
            &ProgressoExportacao {
                fase,
                fracao,
                destino: destino.to_string_lossy().into_owned(),
                mensagem,
            },
        );
    }

    /// RF-PRJ-06 e 07: exporta MP4 (vídeo copiado + áudio AAC) ou WAV em segundo plano.
    pub fn exportar(self: &Arc<Self>, destino: PathBuf, mp4: bool) -> Resultado<()> {
        if self.exportando.swap(true, Ordering::SeqCst) {
            return Err("Já existe uma exportação em andamento.".into());
        }
        let preparacao = (|| -> Resultado<_> {
            let g = trava(&self.projeto);
            let p = g.as_ref().ok_or("Nenhum projeto aberto.")?;
            let projeto = p.editor.project();
            let video = projeto.video.as_ref().map(|v| p.pasta.join(&v.file));
            if mp4 && video.is_none() {
                return Err("Este projeto não tem vídeo para exportar em MP4.".into());
            }
            Ok((
                projeto.mix_plan(MixPurpose::Export),
                p.loader.clone(),
                p.pasta.clone(),
                video,
            ))
        })();
        let (plano, loader, pasta, video) = match preparacao {
            Ok(v) => v,
            Err(e) => {
                self.exportando.store(false, Ordering::SeqCst);
                return Err(e);
            }
        };
        let cancelar = Arc::new(AtomicBool::new(false));
        *trava(&self.cancelar_export) = Some(cancelar.clone());
        let app = self.clone();
        thread::spawn(move || {
            let r = (|| -> Resultado<bool> {
                app.progresso("mixando", 0.0, &destino, None);
                let amostras =
                    dubsim_audio::render(&plano, loader.as_ref(), 0, plano.duration_ms, TAXA)
                        .map_err(|e| e.to_string())?;
                if cancelar.load(Ordering::SeqCst) {
                    return Ok(false);
                }
                if !mp4 {
                    dubsim_audio::write_wav(&destino, TAXA, 2, &amostras)
                        .map_err(|e| e.to_string())?;
                    return Ok(true);
                }
                let dir = pasta.join("exportacao");
                fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let wav = dir.join("mix.wav");
                dubsim_audio::write_wav(&wav, TAXA, 2, &amostras).map_err(|e| e.to_string())?;
                app.progresso("codificando", 0.3, &destino, None);
                let ffmpeg = Ffmpeg::locate().map_err(|e| e.to_string())?;
                let video = video.expect("verificado acima");
                let res = ffmpeg.export_mp4(
                    &video,
                    &wav,
                    &destino,
                    &|f| {
                        app.progresso("codificando", 0.3 + 0.7 * f.clamp(0.0, 1.0), &destino, None)
                    },
                    &cancelar,
                );
                let _ = fs::remove_file(&wav);
                if cancelar.load(Ordering::SeqCst) {
                    return Ok(false);
                }
                res.map_err(|e| e.to_string())?;
                Ok(true)
            })();
            match r {
                Ok(true) => app.progresso("concluida", 1.0, &destino, None),
                Ok(false) => app.progresso("cancelada", 0.0, &destino, None),
                Err(e) => app.progresso("erro", 0.0, &destino, Some(e)),
            }
            app.exportando.store(false, Ordering::SeqCst);
        });
        Ok(())
    }

    pub fn cancelar_exportacao(&self) {
        if let Some(c) = trava(&self.cancelar_export).as_ref() {
            c.store(true, Ordering::SeqCst);
        }
    }

    // ------------------------------------------------------------------ usado pela LAN

    /// Abre como somente leitura a cópia do projeto recebida do anfitrião.
    pub fn abrir_copia_lan(self: &Arc<Self>, pasta: &Path) -> Resultado<ProjetoAberto> {
        let projeto = dubsim_project::load(pasta).map_err(|e| e.to_string())?;
        Ok(self.ativar(pasta.to_path_buf(), projeto, true))
    }

    /// Recebe no anfitrião o take de um participante remoto: guarda, pontua e ativa.
    pub fn receber_take_remoto(
        self: &Arc<Self>,
        participante: &str,
        linha_id: &LineId,
        take_id: &TakeId,
        bytes: &[u8],
        inicio_ms: Ms,
    ) -> Resultado<()> {
        let linha = self.fala(linha_id.as_str())?;
        let pasta = trava(&self.projeto)
            .as_ref()
            .ok_or("Nenhum projeto aberto.")?
            .pasta
            .clone();
        let dir = pasta.join("takes");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let id = format!("{participante}-{take_id}");
        let caminho = dir.join(format!("{id}.wav"));
        crate::sessao::gravar_duravel(&caminho, bytes)?;
        let audio = dubsim_audio::wav::read_wav(&caminho).map_err(|e| e.to_string())?;
        let mono = mono(&audio.samples, audio.channels);
        let duracao = (mono.len() as u64) * 1000 / audio.sample_rate.max(1) as u64;
        let janela = dubsim_scoring::TakeWindow {
            line_start_ms: linha.start_ms as i64 - inicio_ms as i64,
            line_end_ms: linha.end_ms as i64 - inicio_ms as i64,
        };
        let nota = StoredScore::from(&dubsim_scoring::score_take(
            &mono,
            audio.sample_rate,
            janela,
            &dubsim_scoring::Rules::v1(),
        ));
        let fonte = MediaSource {
            id: SourceId::new(id.clone()),
            file: format!("takes/{id}.wav"),
            duration_ms: duracao,
            sample_rate: audio.sample_rate,
            channels: audio.channels,
        };
        let take = Take {
            id: TakeId::new(id),
            line: linha.id.clone(),
            participant: ParticipantId::new(participante),
            source: fonte.id.clone(),
            start_ms: inicio_ms,
            trim_in_ms: 0,
            duration_ms: duracao,
            gain_db: 0.0,
            effects: Default::default(),
            score: Some(nota.clone()),
        };
        self.com_projeto(|p| {
            p.editor
                .add_take(take.clone(), fonte)
                .map_err(|e| e.to_string())?;
            p.editor
                .set_take_score(&take.id, nota)
                .map_err(|e| e.to_string())?;
            p.loader = Arc::new(FolderLoader::new(
                p.pasta.clone(),
                p.editor.project().sources.clone(),
            ));
            dubsim_project::save(&p.pasta, p.editor.project()).map_err(|e| e.to_string())?;
            p.editor.mark_saved();
            Ok(())
        })?;
        Ok(())
    }
}

/// Base64 padrão (com `=`), para as fotos em data URL.
pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Mistura os canais em mono para a pontuação.
pub fn mono(amostras: &[f32], canais: u16) -> Vec<f32> {
    let c = canais.max(1) as usize;
    if c == 1 {
        return amostras.to_vec();
    }
    amostras
        .chunks(c)
        .map(|q| q.iter().sum::<f32>() / c as f32)
        .collect()
}

/// Pasta nova e livre para um projeto (`Nome`, `Nome (2)`, ...).
pub fn pasta_livre(base: &Path, nome: &str) -> PathBuf {
    let limpo: String = nome
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let limpo = limpo.trim().trim_end_matches('.').to_string();
    let limpo = if limpo.is_empty() {
        "Projeto".to_string()
    } else {
        limpo
    };
    let mut caminho = base.join(&limpo);
    let mut n = 2;
    while caminho.exists() {
        caminho = base.join(format!("{limpo} ({n})"));
        n += 1;
    }
    caminho
}

fn converter_dispositivos(d: &dubsim_audio::Devices) -> Dispositivos {
    let conv = |v: &Vec<dubsim_audio::Device>| {
        v.iter()
            .map(|x| Dispositivo {
                id: x.id.clone(),
                nome: x.nome.clone(),
                padrao: x.padrao,
            })
            .collect()
    };
    Dispositivos {
        entradas: conv(&d.entradas),
        saidas: conv(&d.saidas),
    }
}
