//! Shell Tauri do Simulador de Dublagem (ADR-0011 §1 e §2).
//!
//! Esta crate só liga a interface ao núcleo: recebe comandos do WebView, chama
//! `dubsim-session` e devolve/emite o `SessionView`. Nenhuma regra de sessão
//! fica aqui nem no TypeScript; toda partida passa pelo núcleo (CLAUDE.md, regra 3).

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use dubsim_domain::{ParticipantId, Script, SessionId};
use dubsim_session::{new_single_player, HostSession, SessionView};
use tauri::{AppHandle, Emitter, State};

/// Nome do evento emitido a cada mudança da sessão (espelhado em `src/servicos/nucleo.ts`).
pub const EVENTO_SESSAO_ATUALIZADA: &str = "sessao_atualizada";

/// Identificador e nome do jogador local enquanto não há perfis (Fase 0).
const JOGADOR_LOCAL_ID: &str = "jogador-1";
const JOGADOR_LOCAL_NOME: &str = "Jogador 1";

/// Estado do app guardado pelo Tauri: a sessão ativa, se houver.
#[derive(Default)]
pub struct EstadoApp {
    sessao: Mutex<Option<HostSession>>,
}

impl EstadoApp {
    /// Cria (ou substitui) a sessão single player com a cena de demonstração e
    /// devolve a fotografia do núcleo. Separado do comando para ser testável sem WebView.
    pub fn criar_sessao_single(&self, session_id: SessionId) -> Result<SessionView, String> {
        let sessao = new_single_player(
            session_id,
            Script::demo(),
            ParticipantId::new(JOGADOR_LOCAL_ID),
            JOGADOR_LOCAL_NOME,
        );
        let view = sessao.view();
        let mut guarda = self
            .sessao
            .lock()
            .map_err(|_| "estado interno da sessão indisponível".to_string())?;
        *guarda = Some(sessao);
        Ok(view)
    }

    /// Fotografia da sessão ativa, se houver.
    pub fn view(&self) -> Option<SessionView> {
        self.sessao
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(HostSession::view))
    }
}

/// Identificador da sessão gerado pelo shell (o núcleo não usa relógio do sistema).
fn novo_session_id() -> SessionId {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    SessionId::new(format!("single-{ms}"))
}

/// Comando Tauri (tarefa 5.2): cria a sessão single player pelo núcleo (RF-SES-02),
/// emite `sessao_atualizada` e devolve o `SessionView`.
#[tauri::command]
fn criar_sessao_single(
    app: AppHandle,
    estado: State<'_, EstadoApp>,
) -> Result<SessionView, String> {
    let view = estado.criar_sessao_single(novo_session_id())?;
    app.emit(EVENTO_SESSAO_ATUALIZADA, &view)
        .map_err(|e| format!("falha ao avisar a interface: {e}"))?;
    Ok(view)
}

/// Ponto de entrada do app desktop.
pub fn run() {
    tauri::Builder::default()
        .manage(EstadoApp::default())
        .invoke_handler(tauri::generate_handler![criar_sessao_single])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Simulador de Dublagem");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rf_ses_02_criar_sessao_single_comeca_em_lobby_com_um_participante_host() {
        let estado = EstadoApp::default();
        let view = estado
            .criar_sessao_single(SessionId::new("single-teste"))
            .expect("sessão criada");

        assert_eq!(view.session_id.as_str(), "single-teste");
        assert_eq!(view.scene, Script::demo().scene);
        assert_eq!(view.participants.len(), 1);
        assert_eq!(view.participants[0].id.as_str(), JOGADOR_LOCAL_ID);
        assert_eq!(view.host.as_str(), JOGADOR_LOCAL_ID);
        assert_eq!(estado.view(), Some(view));
    }

    #[test]
    fn rf_ses_02_session_view_serializa_estado_lobby_em_snake_case() {
        let estado = EstadoApp::default();
        let view = estado
            .criar_sessao_single(SessionId::new("single-teste"))
            .expect("sessão criada");
        let json = serde_json::to_value(&view).expect("serializável");
        assert_eq!(json["state"], "lobby");
        assert_eq!(json["scene"], "demo-ponte");
    }

    /// Os campos do espelho TypeScript (`src/tipos/sessao.ts`) precisam existir no JSON
    /// do Rust. Campos novos no Rust são permitidos; renomear quebra este teste.
    #[test]
    fn contrato_session_view_campos_do_espelho_ts() {
        const CAMPOS_TS: [&str; 7] = [
            "session_id",
            "protocol_version",
            "scene",
            "state",
            "host",
            "participants",
            "assignments",
        ];
        let estado = EstadoApp::default();
        let view = estado
            .criar_sessao_single(SessionId::new("single-teste"))
            .expect("sessão criada");
        let json = serde_json::to_value(&view).expect("serializável");
        let objeto = json.as_object().expect("SessionView é objeto JSON");
        for campo in CAMPOS_TS {
            assert!(
                objeto.contains_key(campo),
                "campo `{campo}` ausente no SessionView"
            );
        }
        let participante = json["participants"][0].as_object().expect("participante");
        assert!(participante.contains_key("id") && participante.contains_key("name"));

        let ts = include_str!("../../src/tipos/sessao.ts");
        for campo in CAMPOS_TS {
            assert!(
                ts.contains(&format!("{campo}:")),
                "campo `{campo}` ausente em sessao.ts"
            );
        }
    }
}
