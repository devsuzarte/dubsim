// Tipos de apresentação do editor (seleção e ferramenta).
export type Ferramenta = "selecionar" | "cortar" | "volume" | "efeito";

export type Selecao =
  | { tipo: "clipe"; camada: string; clipe: string }
  | { tipo: "camada"; camada: string }
  | { tipo: "fala"; fala: string }
  | { tipo: "take"; take: string }
  | null;

/** Trecho escolhido arrastando numa camada vazia, para "Marcar fala". */
export interface Intervalo {
  camada: string;
  inicio: number;
  fim: number;
}
