// Tipos de apresentação do editor (seleção, ferramenta e alvo de clique).

/**
 * Ferramenta escolhida na barra (revisão de 01/12/2026): o clique na linha do tempo faz a
 * ação da ferramenta. "fala": um clique no início, outro no fim, Enter confirma.
 */
export type Ferramenta = "selecionar" | "cortar" | "fala" | "excluir" | "volume" | "efeito" | "editar";

export type Selecao =
  | { tipo: "clipe"; camada: string; clipe: string }
  | { tipo: "camada"; camada: string }
  | { tipo: "fala"; fala: string }
  /** faixa F inteira (efeitos de voz do personagem) */
  | { tipo: "personagem"; personagem: string }
  | null;

/** O que foi clicado na linha do tempo. */
export type Alvo =
  | { tipo: "clipe"; camada: string; clipe: string }
  | { tipo: "camada"; camada: string }
  | { tipo: "fala"; fala: string }
  | { tipo: "personagem"; personagem: string };

/** Trecho da ferramenta Fala: no A0 (camada) ou numa faixa F (personagem). */
export interface Intervalo {
  camada?: string;
  personagem?: string;
  inicio: number;
  fim: number;
  /** só o primeiro clique foi dado */
  pendente?: boolean;
}
