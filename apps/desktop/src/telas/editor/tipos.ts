// Tipos de apresentação do editor (seleção e ferramenta).
/** "fala": arrastar sobre o áudio (por cima dos clipes) escolhe o trecho da fala. */
export type Ferramenta = "selecionar" | "cortar" | "fala" | "volume" | "efeito";

export type Selecao =
  | { tipo: "clipe"; camada: string; clipe: string }
  | { tipo: "camada"; camada: string }
  | { tipo: "fala"; fala: string }
  | null;

/** Trecho escolhido arrastando numa camada (ferramenta Fala ou área vazia), para "Marcar fala". */
export interface Intervalo {
  camada: string;
  inicio: number;
  fim: number;
}
