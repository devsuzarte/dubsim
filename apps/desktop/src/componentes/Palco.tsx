// Palco das telas: troca de tela com cross-fade (RNF-EXP-07).
// A tela que sai é COPIADA (cloneNode) para uma camada inerte, sem eventos e sem React, e
// desaparece enquanto a nova entra. A nova tela é interativa desde o primeiro quadro: nada
// bloqueia clique nem tecla durante a transição. Com movimento reduzido, a cópia nem é feita
// e a nova tela só ganha opacidade, sem deslocamento nem escala (gsap.matchMedia).
import { useLayoutEffect, useRef, type ReactNode } from "react";
import { CURVA, comPreferencia, gsap } from "../animacao/gsap";

interface Props {
  chave: string;
  children: ReactNode;
}

export function Palco({ chave, children }: Props) {
  const telaRef = useRef<HTMLDivElement | null>(null);
  const saidaRef = useRef<HTMLDivElement | null>(null);
  const anteriorRef = useRef<HTMLDivElement | null>(null);
  const mmRef = useRef<gsap.MatchMedia | null>(null);
  const primeira = useRef(true);

  useLayoutEffect(() => {
    const nova = telaRef.current;
    const velha = anteriorRef.current;
    anteriorRef.current = nova;
    if (primeira.current) {
      primeira.current = false;
      return;
    }
    if (!nova || !velha || velha === nova) return;
    const camada = saidaRef.current;

    // Encerra a transição anterior no estado final antes de começar outra.
    mmRef.current?.revert();
    if (camada) camada.replaceChildren();

    const rolagem = window.scrollY;
    mmRef.current = comPreferencia(
      () => {
        if (camada) {
          const copia = velha.cloneNode(true) as HTMLElement;
          copia.setAttribute("aria-hidden", "true");
          copia.setAttribute("inert", "");
          copia.removeAttribute("data-tela");
          copia.style.top = `${-rolagem}px`;
          camada.appendChild(copia);
          gsap.to(copia, {
            opacity: 0,
            scale: 0.985,
            filter: "blur(6px)",
            duration: 0.32,
            ease: CURVA.saida,
            onComplete: () => copia.remove(),
          });
        }
        gsap.from(nova, {
          opacity: 0,
          y: 16,
          duration: 0.45,
          ease: CURVA.entrada,
          clearProps: "transform,opacity",
        });
      },
      () => {
        gsap.from(nova, { opacity: 0, duration: 0.18, clearProps: "opacity" });
      },
    );
    window.scrollTo?.(0, 0);
  }, [chave]);

  useLayoutEffect(
    () => () => {
      mmRef.current?.revert();
    },
    [],
  );

  return (
    <div className="palco">
      <div className="palco__saida" ref={saidaRef} aria-hidden="true" />
      <div key={chave} ref={telaRef} className="palco__tela" data-tela={chave}>
        {children}
      </div>
    </div>
  );
}
