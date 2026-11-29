// Ponte fina entre a interface e o núcleo Rust: só envia comandos e assina eventos.
// Nenhuma regra de sessão fica aqui (ADR-0011 §1).
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { SessionView } from "../tipos/sessao";

/** Nome do comando Tauri (deve bater com `#[tauri::command]` em src-tauri/src/lib.rs). */
export const COMANDO_CRIAR_SESSAO_SINGLE = "criar_sessao_single";
/** Nome do evento Tauri emitido pelo Rust a cada mudança da sessão. */
export const EVENTO_SESSAO_ATUALIZADA = "sessao_atualizada";

/** Pede ao núcleo uma sessão single player (RF-SES-02) e devolve a fotografia inicial. */
export function criarSessaoSingle(): Promise<SessionView> {
  return invoke<SessionView>(COMANDO_CRIAR_SESSAO_SINGLE);
}

/** Assina o evento `sessao_atualizada`; devolve a função que cancela a assinatura. */
export function ouvirSessaoAtualizada(
  aoAtualizar: (sessao: SessionView) => void,
): Promise<UnlistenFn> {
  return listen<SessionView>(EVENTO_SESSAO_ATUALIZADA, (evento) => aoAtualizar(evento.payload));
}
