// Ponto único de entrada do GSAP: registra os plugins usados pela interface e define
// as curvas e limites de animação do app (RNF-EXP-07).
//
// Regras para quem anima:
// - nenhuma transição passa de DURACAO_MAXIMA (600 ms), somando o escalonamento;
// - animação nunca bloqueia clique nem tecla (sem pointer-events: none na tela ativa);
// - com movimento reduzido, use `comPreferencia` (gsap.matchMedia) e troque por opacidade.
import { gsap } from "gsap";
import { CustomEase } from "gsap/CustomEase";
import { Draggable } from "gsap/Draggable";
import { Flip } from "gsap/Flip";
import { InertiaPlugin } from "gsap/InertiaPlugin";
import { ScrambleTextPlugin } from "gsap/ScrambleTextPlugin";
import { SplitText } from "gsap/SplitText";
import { useGSAP } from "@gsap/react";

gsap.registerPlugin(useGSAP, CustomEase, Draggable, Flip, InertiaPlugin, ScrambleTextPlugin, SplitText);

/** Limite de cada transição, em segundos (RNF-EXP-07). */
export const DURACAO_MAXIMA = 0.6;

/** Consultas de mídia usadas em `gsap.matchMedia`. */
export const CONSULTA_REDUZIDO = "(prefers-reduced-motion: reduce)";
export const CONSULTA_NORMAL = "(prefers-reduced-motion: no-preference)";

/** Curvas da marca: entrada rápida com assentamento suave; pulso de gravação. */
export const CURVA = {
  entrada: CustomEase.create("dub-entrada", "M0,0 C0.12,0.72 0.2,1 1,1"),
  saida: CustomEase.create("dub-saida", "M0,0 C0.5,0 0.75,0.4 1,1"),
  pulso: CustomEase.create("dub-pulso", "M0,0 C0.3,0 0.25,1 0.5,1 0.75,1 0.7,0 1,0"),
  salto: CustomEase.create("dub-salto", "M0,0 C0.2,1.4 0.45,1.05 0.6,1 0.8,0.98 0.9,1 1,1"),
} as const;

/**
 * Escalonamento que cabe no limite: com `n` itens de `duracaoItem` segundos, devolve o
 * intervalo entre eles para que o último termine até DURACAO_MAXIMA.
 */
export function escalonar(n: number, duracaoItem: number, preferido = 0.06): number {
  if (n <= 1) return 0;
  const folga = Math.max(0, DURACAO_MAXIMA - duracaoItem);
  return Math.min(preferido, folga / (n - 1));
}

/** Verdadeiro quando o sistema pede movimento reduzido (consulta feita agora). */
export function movimentoReduzido(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  return window.matchMedia(CONSULTA_REDUZIDO).matches;
}

/**
 * Roda `normal` ou `reduzido` conforme a preferência de movimento, via gsap.matchMedia.
 * Se a preferência mudar, o GSAP reverte o que foi criado e roda o outro ramo.
 * Devolve o MatchMedia para `revert()`.
 */
export function comPreferencia(
  normal: () => void,
  reduzido: () => void,
  escopo?: Element,
): gsap.MatchMedia {
  const mm = gsap.matchMedia(escopo);
  mm.add({ reduzir: CONSULTA_REDUZIDO, normal: CONSULTA_NORMAL }, (contexto) => {
    const c = contexto.conditions as { reduzir?: boolean; normal?: boolean } | undefined;
    if (c?.reduzir) reduzido();
    else if (c?.normal) normal();
  });
  return mm;
}

export { gsap, CustomEase, Draggable, Flip, InertiaPlugin, ScrambleTextPlugin, SplitText, useGSAP };
