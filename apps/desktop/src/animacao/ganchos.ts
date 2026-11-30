// Ganchos de animação reutilizáveis. Todos respeitam RNF-EXP-07: duram até 600 ms,
// não bloqueiam a interação e, com movimento reduzido, viram transições só de opacidade
// (ou nenhuma), escolhidas por gsap.matchMedia.
import { useCallback, useLayoutEffect, useRef, type RefObject } from "react";
import {
  CURVA,
  DURACAO_MAXIMA,
  Flip,
  SplitText,
  comPreferencia,
  escalonar,
  gsap,
  movimentoReduzido,
  useGSAP,
} from "./gsap";

/**
 * Título com revelação por palavras e caracteres (SplitText com máscara por linha).
 * O texto continua acessível: o SplitText mantém o aria-label do elemento.
 */
export function useTituloRevelado(ref: RefObject<HTMLElement | null>, deps: unknown[] = []) {
  useGSAP(
    () => {
      const el = ref.current;
      if (!el) return;
      comPreferencia(
        () => {
          let divisao: SplitText | null = null;
          try {
            divisao = SplitText.create(el, { type: "lines,words", mask: "lines", aria: "auto" });
          } catch {
            divisao = null; // ambiente sem layout (testes): mostra o texto sem animar
          }
          if (!divisao) return;
          const n = divisao.words.length;
          gsap.from(divisao.words, {
            yPercent: 110,
            opacity: 0,
            duration: 0.42,
            ease: CURVA.entrada,
            stagger: escalonar(n, 0.42, 0.035),
          });
        },
        () => {
          gsap.from(el, { opacity: 0, duration: 0.2 });
        },
        el,
      );
    },
    { dependencies: deps, scope: ref },
  );
}

/** Entrada escalonada dos elementos que casam com `seletor` dentro de `ref`. */
export function useEntradaEscalonada(
  ref: RefObject<HTMLElement | null>,
  seletor: string,
  deps: unknown[] = [],
  deslocamento = 18,
) {
  useGSAP(
    () => {
      const el = ref.current;
      if (!el) return;
      const itens = Array.from(el.querySelectorAll<HTMLElement>(seletor));
      if (itens.length === 0) return;
      const duracao = 0.36;
      comPreferencia(
        () => {
          gsap.from(itens, {
            y: deslocamento,
            opacity: 0,
            duration: duracao,
            ease: CURVA.entrada,
            stagger: escalonar(itens.length, duracao),
            clearProps: "transform,opacity",
          });
        },
        () => {
          gsap.from(itens, { opacity: 0, duration: 0.2, clearProps: "opacity" });
        },
        el,
      );
    },
    { dependencies: deps, scope: ref },
  );
}

/**
 * Conta de `de` até `para` no texto do elemento. Com movimento reduzido mostra o valor
 * final na hora. O valor exibido final é sempre o valor recebido do núcleo.
 */
export function animarNumero(
  el: HTMLElement,
  de: number,
  para: number,
  formatar: (v: number) => string = (v) => String(Math.round(v)),
  duracao = DURACAO_MAXIMA,
): gsap.core.Tween | null {
  if (movimentoReduzido()) {
    el.textContent = formatar(para);
    return null;
  }
  const obj = { v: de };
  el.textContent = formatar(de);
  return gsap.to(obj, {
    v: para,
    duration: Math.min(duracao, DURACAO_MAXIMA),
    ease: "power2.out",
    onUpdate: () => {
      el.textContent = formatar(obj.v);
    },
    onComplete: () => {
      el.textContent = formatar(para);
    },
  });
}

/**
 * Indicador que "viaja" entre opções (abas, ferramentas) com Flip.
 * Uso: chame `capturar()` antes de mudar a opção ativa; o elemento com `data-flip-id`
 * dentro de `escopo` é animado da posição antiga para a nova quando `chave` muda.
 */
export function useIndicadorFlip(escopo: RefObject<HTMLElement | null>, chave: unknown) {
  const estado = useRef<Flip.FlipState | null>(null);
  const capturar = useCallback(() => {
    const el = escopo.current?.querySelector("[data-flip-id]");
    if (el) estado.current = Flip.getState(el);
  }, [escopo]);
  useLayoutEffect(() => {
    const s = estado.current;
    estado.current = null;
    if (!s || movimentoReduzido()) return;
    const alvo = escopo.current?.querySelector("[data-flip-id]");
    if (!alvo) return;
    Flip.from(s, { targets: alvo, duration: 0.4, ease: CURVA.entrada });
  }, [chave, escopo]);
  return capturar;
}

/** Pequeno "salto" de destaque (evento de jogo, nota nova). */
export function destacar(el: Element | null) {
  if (!el) return;
  if (movimentoReduzido()) {
    gsap.fromTo(el, { opacity: 0.4 }, { opacity: 1, duration: 0.2 });
    return;
  }
  gsap.fromTo(
    el,
    { scale: 0.86, opacity: 0 },
    { scale: 1, opacity: 1, duration: 0.45, ease: CURVA.salto, clearProps: "scale" },
  );
}

/** Tremida curta para indicar recusa (por exemplo, comando fora da vez, RF-LOC-05). */
export function sacudir(el: Element | null) {
  if (!el) return;
  if (movimentoReduzido()) {
    gsap.fromTo(el, { opacity: 0.3 }, { opacity: 1, duration: 0.3, repeat: 1 });
    return;
  }
  gsap.fromTo(
    el,
    { x: -6 },
    { x: 0, duration: 0.4, ease: "elastic.out(1.2, 0.3)", clearProps: "x" },
  );
}
