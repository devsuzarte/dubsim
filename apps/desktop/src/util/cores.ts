// Paleta do design aprovado e cores fixas por jogador e personagem (docs/03 §1, princípio 6).
import type { Camada, Projeto } from "../tipos/projeto";

// Cores ligadas às variáveis CSS do tema (Personalizar): mudam junto com a predefinição.
export const COR = {
  fundo: "var(--fundo)",
  superficie: "var(--sup)",
  superficie2: "var(--sup2)",
  superficie3: "var(--sup3)",
  borda: "var(--borda)",
  borda2: "var(--borda2)",
  texto: "var(--texto)",
  secundario: "var(--suave)",
  laranja: "var(--laranja)",
  ciano: "var(--ciano)",
  amarelo: "var(--amarelo)",
  apagado: "var(--apagado)",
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
