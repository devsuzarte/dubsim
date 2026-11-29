// Espelho em TypeScript dos tipos CONTRATO de `dubsim-session` (docs/dev/contratos-fase0.md).
// Os nomes dos campos seguem o JSON gerado pelo serde no Rust (snake_case).
// Campos podem ser acrescentados no Rust; os existentes não mudam de nome nem de tipo.
// O teste `contrato_session_view_campos_do_espelho_ts` em `src-tauri/src/lib.rs`
// falha se a lista de campos do Rust deixar de bater com esta.

/** `SessionState` serializado em snake_case (RF-SES-03). */
export type SessionState =
  | "lobby"
  | "character_selection"
  | "recording"
  | "consolidation"
  | "review"
  | "results"
  | "closed";

/** `ParticipantView`: participante visto pela interface. */
export interface ParticipantView {
  id: string;
  name: string;
}

/** `SessionView`: fotografia do estado da sessão enviada pelo núcleo. */
export interface SessionView {
  session_id: string;
  protocol_version: number;
  scene: string;
  state: SessionState;
  host: string;
  participants: ParticipantView[];
  /** personagem -> participante dono */
  assignments: Record<string, string>;
}
