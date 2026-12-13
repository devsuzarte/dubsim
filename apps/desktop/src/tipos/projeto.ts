// Espelho em TypeScript do modelo de `dubsim-project` (crates/dubsim-project/src/model.rs e edit.rs).
// Campos em snake_case, iguais ao JSON do serde. CONTRATO: docs/dev/contratos-mvp.md.

export type Ms = number;

export interface Personagem {
  id: string;
  name: string;
}

export interface Fala {
  id: string;
  character: string;
  start_ms: Ms;
  end_ms: Ms;
  text: string;
}

export interface VideoRef {
  file: string;
  duration_ms: Ms;
  width: number;
  height: number;
  fps_num: number;
  fps_den: number;
}

export interface FonteDeMidia {
  id: string;
  file: string;
  duration_ms: Ms;
  sample_rate: number;
  channels: number;
}

export type TipoCamada =
  | { type: "original" }
  | { type: "character"; character: string }
  | { type: "background" };

/** Cadeia de efeitos (formato de `dubsim-effects`, RF-FX-01). */
export interface CadeiaEfeitos {
  versao: number;
  efeitos: EfeitoConfig[];
}

export type EfeitoConfig =
  | { id: string; bypass: boolean; tipo: "compressor"; parametros: ParametrosCompressor }
  | { id: string; bypass: boolean; tipo: "reverb"; parametros: ParametrosReverb }
  | { id: string; bypass: boolean; tipo: "autotune"; parametros: ParametrosAutotune };

export interface ParametrosCompressor {
  limiar_db: number;
  razao: number;
  ganho_db: number;
  ataque_ms: number;
  liberacao_ms: number;
  joelho_db: number;
}

export interface ParametrosReverb {
  tamanho: number;
  amortecimento: number;
  mistura: number;
  pre_atraso_ms: number;
}

export type Tonica = "C" | "C#" | "D" | "D#" | "E" | "F" | "F#" | "G" | "G#" | "A" | "A#" | "B";

export interface ParametrosAutotune {
  tonica: Tonica;
  escala: "maior" | "menor" | "cromatica";
  velocidade: number;
  intensidade: number;
  freq_min_hz: number;
  freq_max_hz: number;
  limiar_yin: number;
}

export interface Clipe {
  id: string;
  source: string;
  source_in_ms: Ms;
  start_ms: Ms;
  duration_ms: Ms;
  gain_db: number;
  /** RF-EDT-18: numa camada de personagem, o clipe é esta fala */
  line?: string | null;
}

export interface Camada {
  id: string;
  name: string;
  kind: TipoCamada;
  volume_db: number;
  muted: boolean;
  solo: boolean;
  effects: CadeiaEfeitos;
  clips: Clipe[];
}

/** Nota guardada de um take (RF-SCO-01, 02, 04). */
export interface NotaTake {
  total: number;
  rules_version: number;
  /** "sync", "coverage", "technical": 0 a 100 */
  components: Record<string, number>;
  hint: string;
}

export interface Take {
  id: string;
  line: string;
  participant: string;
  source: string;
  start_ms: Ms;
  trim_in_ms: Ms;
  duration_ms: Ms;
  gain_db: number;
  effects: CadeiaEfeitos;
  score: NotaTake | null;
}

export interface Projeto {
  format_version: number;
  id: string;
  name: string;
  duration_ms: Ms;
  video: VideoRef | null;
  sources: FonteDeMidia[];
  layers: Camada[];
  characters: Personagem[];
  lines: Fala[];
  takes: Take[];
  /** fala -> take ativo */
  active_takes: Record<string, string>;
  /** personagem (faixa F) -> efeitos de voz das gravações dele; ausente = nenhum */
  character_effects?: Record<string, CadeiaEfeitos>;
  /** fala -> efeitos de voz só dela (somados aos do personagem) */
  line_effects?: Record<string, CadeiaEfeitos>;
}

/** Edição pedida ao editor (enum `Edit` do Rust). */
export type Edicao =
  | { type: "split_clip"; layer: string; clip: string; at_ms: Ms }
  | { type: "delete_clip"; layer: string; clip: string }
  | { type: "move_clip"; layer: string; clip: string; to_layer: string; start_ms: Ms }
  | { type: "trim_clip"; layer: string; clip: string; source_in_ms: Ms; start_ms: Ms; duration_ms: Ms }
  | { type: "set_clip_gain"; layer: string; clip: string; gain_db: number }
  | { type: "add_layer"; name: string; kind: TipoCamada }
  | { type: "delete_layer"; layer: string }
  | { type: "rename_layer"; layer: string; name: string }
  | { type: "set_layer_kind"; layer: string; kind: TipoCamada }
  | { type: "set_layer_volume"; layer: string; volume_db: number }
  | { type: "set_layer_mute"; layer: string; muted: boolean }
  | { type: "set_layer_solo"; layer: string; solo: boolean }
  | { type: "set_layer_effects"; layer: string; effects: CadeiaEfeitos }
  | { type: "rename_project"; name: string }
  | { type: "split_line"; line: string; at_ms: Ms }
  | { type: "add_layer_from_source"; source: string; name: string }
  | { type: "delete_source"; source: string }
  | { type: "add_character"; name: string }
  | { type: "rename_character"; character: string; name: string }
  | { type: "delete_character"; character: string }
  | { type: "add_line"; character: string; start_ms: Ms; end_ms: Ms; text: string }
  | { type: "update_line"; line: string; character: string; start_ms: Ms; end_ms: Ms; text: string }
  | { type: "delete_line"; line: string }
  | { type: "move_take"; take: string; start_ms: Ms }
  | { type: "trim_take"; take: string; trim_in_ms: Ms; duration_ms: Ms }
  | { type: "set_take_gain"; take: string; gain_db: number }
  | { type: "set_take_effects"; take: string; effects: CadeiaEfeitos }
  | { type: "set_character_effects"; character: string; effects: CadeiaEfeitos }
  | { type: "set_line_effects"; line: string; effects: CadeiaEfeitos }
  | { type: "set_active_take"; line: string; take: string };

/** Projeto aberto no app: pasta absoluta + modelo + estado do desfazer. */
export interface ProjetoAberto {
  pasta: string;
  projeto: Projeto;
  pode_desfazer: boolean;
  pode_refazer: boolean;
  /** true quando há alterações não salvas */
  alterado: boolean;
}

export interface ProjetoResumo {
  pasta: string;
  nome: string;
  duracao_ms: Ms;
  personagens: number;
  falas: number;
  /** classificação da última cena concluída ("S", "A", ...), se houver */
  classificacao: string | null;
  atualizado_em_ms: number;
  /** código da cena (o mesmo depois de editada) e revisão do conteúdo */
  cena_id?: string;
  versao?: string;
  /** capa (caminho no PC): a escolhida ou o primeiro quadro do vídeo */
  capa?: string | null;
}

/** Pasta onde as cenas e gravações são guardadas (configuração do app, 13/12/2026). */
export interface PastaDasCenas {
  /** onde as próximas cenas e gravações vão */
  atual: string;
  /** Documentos\\DUBSIM */
  padrao: string;
  /** pastas usadas antes: as cenas delas continuam na biblioteca */
  anteriores: string[];
}
