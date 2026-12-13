// Espelho em TypeScript dos tipos CONTRATO de `dubsim-session` (docs/dev/contratos-fase0.md).
// Os nomes dos campos seguem o JSON gerado pelo serde no Rust (snake_case).
// Campos podem ser acrescentados no Rust; os existentes não mudam de nome nem de tipo.
// O teste `contrato_session_view_campos_do_espelho_ts` em `src-tauri/src/tests.rs`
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
  /** foto do jogador (data URL), se ele tiver uma */
  avatar?: string | null;
}

/** `SessionView`: fotografia do estado da sessão enviada pelo núcleo. */
export interface SessionView {
  session_id: string;
  protocol_version: number;
  scene: string;
  state: SessionState;
  host: string;
  participants: ParticipantView[];
  /** espectadores: assistem à dublagem, à estreia e à nota sem dublar */
  spectators: ParticipantView[];
  /** personagem -> participante dono */
  assignments: Record<string, string>;
  max_participants: number;
  /** personagens fora da sessão (ficam com a voz original) */
  excluded: string[];
  /** participantes que avisaram que terminaram de gravar */
  finished: string[];
  /** takes entregues ao anfitrião, com conferência de integridade */
  takes: TakeEntregue[];
  consolidation: RelatorioConsolidacao | null;
  /** número de eventos já aplicados (muda a cada alteração da sessão) */
  applied_events: number;
  /** quantas vezes a estreia foi tocada para todos (cada aumento = tocar do início) */
  premiere_plays: number;
  /** participantes que pediram para ver a nota */
  ready_for_results: string[];
  /** roteiro da cena da sala (personagens e falas), antes de ter a cena baixada */
  script: RoteiroSessao;
  /** quem já tem a cena e quem está baixando; sem entrada = tem a cena */
  scene_status: Record<string, SituacaoCena>;
  /** cenas indicadas pelos participantes */
  suggestions: CenaIndicada[];
  /** quem caiu e ainda não voltou (continua na sala, com personagens e gravações) */
  offline: string[];
  /** quem já tem a dublagem final neste PC (sala de espera) */
  final_ready: string[];
  /** quanto do vídeo final já chegou em cada PC (0 a 99); quem está em final_ready tem tudo */
  final_progress: Record<string, number>;
  /** sala de espera: quem está pronto para assistir */
  ready_to_watch: string[];
}

/** `Script` (dubsim-domain) */
export interface RoteiroSessao {
  scene: string;
  /** revisão do conteúdo da cena */
  version: string;
  name: string;
  duration_ms: number;
  characters: { id: string; name: string }[];
  lines: { id: string; character: string; start_ms: number; end_ms: number; text: string }[];
}

/** `SceneStatus` */
export interface SituacaoCena {
  ready: boolean;
  progress: number;
}

/** `SceneSuggestion` */
export interface CenaIndicada {
  by: string;
  scene: string;
  version: string;
  name: string;
  duration_ms: number;
  characters: number;
  lines: number;
}

/** `DeliveredTake` */
export interface TakeEntregue {
  line: string;
  take: string;
  participant: string;
  sha256: string;
}

/** `ConsolidationReport` (detalhes em crates/dubsim-session/src/event.rs) */
export interface RelatorioConsolidacao {
  trigger: string;
  filled: unknown[];
  empty: string[];
  excluded: string[];
}
