// Janela sobreposta (popup) para editar sem empurrar o layout da tela.
// Fecha com Esc, com o botão de fechar ou clicando fora; devolve o foco ao fechar.
import { useEffect, useRef, type ReactNode } from "react";
import { Icone } from "./Icone";
import { tr } from "../i18n";

interface Props {
  titulo: string;
  aberto: boolean;
  aoFechar: () => void;
  children: ReactNode;
  largura?: "estreita" | "media" | "larga";
}

export function Modal({ titulo, aberto, aoFechar, children, largura = "media" }: Props) {
  const caixa = useRef<HTMLDivElement | null>(null);
  const anterior = useRef<Element | null>(null);
  // `aoFechar` costuma ser uma função nova a cada render: guardada numa ref, o efeito de
  // foco roda só ao abrir (senão cada tecla digitada jogava o foco para o primeiro campo)
  const fechar = useRef(aoFechar);
  fechar.current = aoFechar;

  useEffect(() => {
    if (!aberto) return;
    anterior.current = document.activeElement;
    const primeiro = caixa.current?.querySelector<HTMLElement>("input, select, textarea, button:not(.modal__fechar)");
    (primeiro ?? caixa.current)?.focus();
    const aoTeclar = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        fechar.current();
      }
    };
    window.addEventListener("keydown", aoTeclar, true);
    return () => {
      window.removeEventListener("keydown", aoTeclar, true);
      if (anterior.current instanceof HTMLElement) anterior.current.focus();
    };
  }, [aberto]);

  if (!aberto) return null;
  return (
    <div className="modal" onMouseDown={(e) => e.target === e.currentTarget && aoFechar()}>
      <div
        className={`modal__caixa modal__caixa--${largura}`}
        role="dialog"
        aria-modal="true"
        aria-label={titulo}
        ref={caixa}
        tabIndex={-1}
      >
        <header className="modal__topo">
          <h2 className="modal__titulo">{titulo}</h2>
          <button type="button" className="botao-icone botao-icone--pequeno modal__fechar" aria-label={tr("Fechar")} onClick={aoFechar}>
            <Icone nome="fechar" tamanho={16} />
          </button>
        </header>
        <div className="modal__corpo">{children}</div>
      </div>
    </div>
  );
}
