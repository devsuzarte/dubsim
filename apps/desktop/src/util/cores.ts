// Paleta do design aprovado e cores fixas por jogador e personagem (docs/03 §1, princípio 6).
import type { Camada, Projeto } from "../tipos/projeto";

export const COR = {
  fundo: "#0B0C10",
  superficie: "#14161C",
  superficie2: "#1A1D25",
  superficie3: "#1C1F27",
  borda: "#22252E",
  borda2: "#2E323D",
  texto: "#F2F1EE",
  secundario: "#A3A7B3",
  laranja: "#FF6A2B",
  ciano: "#49D3E6",
  amarelo: "#FFC24B",
  apagado: "#2A2E38",
} as const;

/** Cor de cada jogador pela ordem na sessão: J1 laranja, J2 ciano (design da Sala). */
const CORES_JOGADOR = [COR.laranja, COR.ciano, COR.amarelo, "#B79CFF"];
export function corDoJogador(indice: number): string {
  return CORES_JOGADOR[((indice % CORES_JOGADOR.length) + CORES_JOGADOR.length) % CORES_JOGADOR.length]!;
}

/** Cor de cada personagem pela ordem no projeto (design: Capitã laranja, Piloto ciano). */
const CORES_PERSONAGEM = [COR.laranja, COR.ciano, COR.amarelo, "#B79CFF", "#7BE0A0"];
export function corDoPersonagem(projeto: Projeto | null | undefined, personagemId: string): string {
  if (!projeto) return COR.secundario;
  const i = projeto.characters.findIndex((c) => c.id === personagemId);
  if (i < 0) return COR.secundario;
  return CORES_PERSONAGEM[i % CORES_PERSONAGEM.length]!;
}

/** Cor da camada no editor. */
export function corDaCamada(projeto: Projeto, camada: Camada): string {
  switch (camada.kind.type) {
    case "character":
      return corDoPersonagem(projeto, camada.kind.character);
    case "original":
      return "#6B7080";
    default:
      return COR.secundario;
  }
}

/** Cor da classificação na tela de resultado. */
export function corDaClassificacao(c: string | null | undefined): string {
  switch (c) {
    case "S":
    case "A":
      return COR.ciano;
    case "B":
      return COR.laranja;
    case "C":
      return COR.amarelo;
    default:
      return COR.secundario;
  }
}
