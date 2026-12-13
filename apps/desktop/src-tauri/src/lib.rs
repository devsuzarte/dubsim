//! Shell Tauri do DUBSIM (ADR-0011 §1 e §2).
//!
//! Esta crate só liga a interface ao núcleo: cada comando abaixo chama o [`app::App`],
//! que delega às crates do núcleo. Nenhuma regra de negócio fica aqui nem no
//! TypeScript (CLAUDE.md, regra 2). Contrato dos comandos e eventos:
//! `docs/dev/contratos-mvp.md` §4 e `src/servicos/nucleo.ts`.

pub mod app;
pub mod dto;
pub mod firewall;
pub mod lan;
pub mod sessao;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use app::{App, Emissor, Pastas, Resultado};
use dto::*;
use dubsim_project::Edit;
use dubsim_session::{Command, SessionView};
use tauri::{AppHandle, Emitter, Manager, State};

/// Eventos da interface pelo `AppHandle` do Tauri.
struct EmissorTauri(AppHandle);

impl Emissor for EmissorTauri {
    fn emitir(&self, evento: &str, payload: serde_json::Value) {
        let _ = self.0.emit(evento, payload);
    }
    fn liberar_pasta(&self, pasta: &Path) {
        let _ = self.0.asset_protocol_scope().allow_directory(pasta, true);
    }
}

type Estado<'a> = State<'a, Arc<App>>;

/// Roda o trabalho fora da thread principal para a janela não travar.
async fn em_segundo_plano<T: Send + 'static>(
    f: impl FnOnce() -> Resultado<T> + Send + 'static,
) -> Resultado<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("Falha interna: {e}"))?
}

macro_rules! comando {
    ($nome:ident ( $($arg:ident : $tipo:ty),* ) -> $ret:ty => |$app:ident| $corpo:expr) => {
        #[tauri::command]
        async fn $nome(estado: Estado<'_>, $($arg: $tipo),*) -> Resultado<$ret> {
            let $app = estado.inner().clone();
            em_segundo_plano(move || $corpo).await
        }
    };
}

// Projeto e editor
comando!(projeto_importar_mp4(caminho_mp4: String) -> ProjetoAberto => |a| a.importar_mp4(Path::new(&caminho_mp4)));
comando!(projeto_abrir(pasta: String) -> ProjetoAberto => |a| a.abrir(Path::new(&pasta)));
comando!(projeto_salvar() -> ProjetoAberto => |a| a.salvar());
comando!(projeto_recentes() -> Vec<ProjetoResumo> => |a| Ok(a.recentes()));
comando!(biblioteca_listar() -> Vec<ProjetoResumo> => |a| Ok(a.biblioteca()));
comando!(pacote_importar(caminho_dub: String) -> ProjetoAberto => |a| a.importar_pacote(Path::new(&caminho_dub)));
comando!(pacote_exportar(destino: String, incluir_gravacoes: bool) -> () => |a| a.exportar_pacote(Path::new(&destino), incluir_gravacoes));
comando!(editor_aplicar(edicao: Edit) -> ProjetoAberto => |a| a.aplicar(edicao));
comando!(editor_desfazer() -> ProjetoAberto => |a| a.desfazer());
comando!(editor_refazer() -> ProjetoAberto => |a| a.refazer());
comando!(midia_importar_audio(caminho: String) -> ProjetoAberto => |a| a.importar_audio(Path::new(&caminho)));
comando!(biblioteca_remover(pasta: String) -> () => |a| a.remover_da_biblioteca(Path::new(&pasta)));
comando!(biblioteca_renomear(pasta: String, nome: String) -> () => |a| a.renomear_cena(Path::new(&pasta), &nome));
comando!(midia_forma_de_onda(fonte: String, pontos: usize) -> Vec<f32> => |a| a.forma_de_onda(&fonte, pontos));

// Reprodução
comando!(reproducao_tocar(de_ms: u64, ate_ms: Option<u64>, com_gravacoes: Option<bool>) -> () => |a| a.tocar(de_ms, ate_ms, com_gravacoes.unwrap_or(true)));
comando!(reproducao_pausar() -> () => |a| a.pausar());
comando!(reproducao_posicionar(ms: u64) -> () => |a| a.posicionar(ms));
comando!(estudio_ouvir_original(fala: String) -> () => |a| a.ouvir_original(&fala));
comando!(estudio_ouvir_instrumental(fala: String) -> () => |a| a.ouvir_instrumental(&fala));
comando!(config_pasta_das_cenas() -> app::PastaDasCenas => |a| Ok(a.pasta_das_cenas()));
comando!(config_definir_pasta_das_cenas(pasta: Option<String>) -> app::PastaDasCenas => |a| a.definir_pasta_das_cenas(pasta.as_deref().map(Path::new)));
comando!(estudio_ouvir_take(take: String) -> () => |a| a.ouvir_take(&take));

// Dispositivos
comando!(dispositivos_listar() -> Dispositivos => |a| a.dispositivos());
comando!(dispositivo_abrir_entrada(participante: String) -> Option<String> => |a| a.abrir_entrada(&participante));
comando!(dispositivo_escolher_entrada(participante: String, entrada_id: String) -> () => |a| a.escolher_entrada(&participante, &entrada_id));
comando!(dispositivo_escolher_saida(saida_id: String) -> () => |a| a.escolher_saida(&saida_id));
comando!(dispositivo_volume_saida(volume: f32) -> () => |a| a.volume_saida(volume));

// Sessão
comando!(sessao_iniciar(modo: String, jogadores: Vec<JogadorLocal>) -> SessionView => |a| {
    let modo = sessao::Modo::de_texto(&modo)?;
    a.sessoes.iniciar(&a, modo, &jogadores)
});
comando!(sessao_lan_entrar(codigo_ou_endereco: String, nome: String, espectador: Option<bool>) -> SessionView => |a| a.sessoes.entrar_lan(&a, &codigo_ou_endereco, &nome, espectador.unwrap_or(false)));
comando!(sessao_sair() -> () => |a| { a.esquecer_sala_recente(); a.sessoes.sair(); Ok(()) });
comando!(sala_recente() -> Option<SalaRecente> => |a| Ok(a.sala_recente()));
comando!(sala_recente_esquecer() -> () => |a| { a.esquecer_sala_recente(); Ok(()) });
comando!(sessao_lan_info() -> Option<InfoSalaLan> => |a| Ok(a.sessoes.info_lan()));
comando!(sala_baixar_cena() -> () => |a| a.sessoes.baixar_cena());
comando!(sala_indicar_cena(pasta: String) -> SessionView => |a| a.sessoes.indicar_cena(&a, Path::new(&pasta)));
comando!(sala_trocar_cena(pasta: String) -> SessionView => |a| a.sessoes.trocar_cena(&a, Path::new(&pasta)));
comando!(sala_usar_indicada(cena: String, versao: String) -> SessionView => |a| a.sessoes.usar_indicada(&a, &cena, &versao));
comando!(lan_firewall_estado() -> Option<bool> => |_a| Ok(firewall::liberado()));
comando!(lan_firewall_liberar() -> () => |a| firewall::liberar(&a.pastas.dados.join("tmp")));
comando!(sessao_comando(participante: String, comando: Command) -> SessionView => |a| a.sessoes.comando(&a, &participante, comando));

// Gravação e resultado
comando!(gravacao_iniciar(participante: String, fala: String, ouvir_original: Option<bool>) -> () => |a| a.iniciar_gravacao(&participante, &fala, ouvir_original.unwrap_or(true)));
comando!(gravacao_parar(participante: String) -> TakeGravado => |a| a.parar_gravacao(&participante));
comando!(cena_resultado() -> ResultadoCena => |a| { let registrar = !a.sessoes.espectador(); a.resultado_cena_com(registrar) });

// Exportação
comando!(exportar_mp4(destino: String) -> () => |a| a.exportar(PathBuf::from(destino), true));
comando!(exportar_wav(destino: String) -> () => |a| a.exportar(PathBuf::from(destino), false));
comando!(exportar_cancelar() -> () => |a| { a.cancelar_exportacao(); Ok(()) });

// Perfis
comando!(perfil_atual() -> dubsim_scoring::Profile => |a| a.perfil_atual());
comando!(perfis_listar() -> Vec<dubsim_scoring::Profile> => |a| a.perfis());
comando!(perfil_criar(nome: String) -> dubsim_scoring::Profile => |a| a.criar_perfil(&nome));
comando!(perfil_renomear(nome: String) -> dubsim_scoring::Profile => |a| a.renomear_perfil(&nome));
comando!(perfil_foto_preparar(caminho: String) -> String => |a| a.preparar_foto(Path::new(&caminho)));
comando!(perfil_foto(original: String, recorte: Option<dubsim_media::Recorte>, quartos: Option<u8>) -> dubsim_scoring::Profile => |a| a.definir_foto(Path::new(&original), recorte, quartos.unwrap_or(0)));
comando!(aparencia_ler() -> serde_json::Value => |a| Ok(a.aparencia()));
comando!(aparencia_salvar(valor: serde_json::Value) -> () => |a| a.salvar_aparencia(&valor));
comando!(aparencia_imagem_fundo(caminho: String) -> String => |a| a.imagem_de_fundo(Path::new(&caminho)));
comando!(biblioteca_capa(pasta: String, imagem: Option<String>) -> () => |a| a.definir_capa(Path::new(&pasta), imagem.as_deref().map(Path::new)));
comando!(perfil_escolher(id: String) -> dubsim_scoring::Profile => |a| a.escolher_perfil(&id));

/// Ponto de entrada do app desktop.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // atualização automática: baixa o instalador assinado das releases do GitHub
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let caminhos = app.path();
            let documentos = caminhos
                .document_dir()
                .or_else(|_| caminhos.home_dir())
                .unwrap_or_else(|_| PathBuf::from("."));
            let dados = caminhos
                .app_data_dir()
                .unwrap_or_else(|_| documentos.join(".dubsim"));
            // nome oficial: DUBSIM. Quem já tinha cenas na pasta antiga continua com ela.
            let antiga = documentos.join("Simulador de Dublagem");
            let pastas = Pastas {
                projetos: if antiga.is_dir() {
                    antiga
                } else {
                    documentos.join("DUBSIM")
                },
                dados,
            };
            let nucleo = App::new(Arc::new(EmissorTauri(app.handle().clone())), pastas);
            // Pacote .dub aberto pelo Windows (duplo clique, associação de arquivo, RF-PRJ-10).
            if let Some(pacote) = std::env::args()
                .skip(1)
                .find(|a| a.to_lowercase().ends_with(".dub"))
            {
                let n = nucleo.clone();
                std::thread::spawn(move || {
                    // espera a janela assinar os eventos antes de abrir o pacote
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    if let Err(e) = n.importar_pacote(Path::new(&pacote)) {
                        eprintln!("[pacote] {e}");
                    }
                });
            }
            app.manage(nucleo);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            projeto_importar_mp4,
            projeto_abrir,
            projeto_salvar,
            projeto_recentes,
            biblioteca_listar,
            pacote_importar,
            pacote_exportar,
            editor_aplicar,
            editor_desfazer,
            editor_refazer,
            midia_forma_de_onda,
            midia_importar_audio,
            biblioteca_remover,
            biblioteca_renomear,
            reproducao_tocar,
            reproducao_pausar,
            reproducao_posicionar,
            estudio_ouvir_original,
            estudio_ouvir_instrumental,
            config_pasta_das_cenas,
            config_definir_pasta_das_cenas,
            estudio_ouvir_take,
            dispositivos_listar,
            dispositivo_escolher_entrada,
            dispositivo_abrir_entrada,
            dispositivo_escolher_saida,
            dispositivo_volume_saida,
            sessao_iniciar,
            sessao_lan_entrar,
            sessao_lan_info,
            sessao_sair,
            sala_recente,
            sala_recente_esquecer,
            sala_baixar_cena,
            sala_indicar_cena,
            sala_trocar_cena,
            sala_usar_indicada,
            lan_firewall_estado,
            lan_firewall_liberar,
            sessao_comando,
            gravacao_iniciar,
            gravacao_parar,
            cena_resultado,
            exportar_mp4,
            exportar_wav,
            exportar_cancelar,
            perfil_atual,
            perfis_listar,
            perfil_criar,
            perfil_escolher,
            perfil_renomear,
            perfil_foto,
            perfil_foto_preparar,
            biblioteca_capa,
            aparencia_ler,
            aparencia_salvar,
            aparencia_imagem_fundo,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o DUBSIM");
}

#[cfg(test)]
mod tests;
