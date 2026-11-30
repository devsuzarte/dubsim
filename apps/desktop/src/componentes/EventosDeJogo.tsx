// Eventos de jogo destacados e temporários (RF-EXP-06): take excelente, desafio cumprido,
// nível novo. Ficam na fila enquanto uma fala está sendo gravada (`eventosPausados`) e
// aparecem no canto, nunca sobre o vídeo durante a fala.
import { useEffect, useRef } from "react";
import { useApp, type EventoDeJogo } from "../estado/contexto";
import { CURVA, comPreferencia, gsap } from "../animacao/gsap";

const DURACAO_VISIVEL_MS = 2200;

function Cartao({ evento, aoSair }: { evento: EventoDeJogo; aoSair: () => void }) {
  const ref = useRef<HTMLDivElement | null>(null);
  const sair = useRef(aoSair);
  sair.current = aoSair;
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const mm = comPreferencia(
      () => {
        gsap.from(el, { x: 40, opacity: 0, scale: 0.92, duration: 0.45, ease: CURVA.salto });
      },
      () => {
        gsap.from(el, { opacity: 0, duration: 0.2 });
      },
    );
    const t = setTimeout(() => sair.current(), DURACAO_VISIVEL_MS);
    return () => {
      clearTimeout(t);
      mm.revert();
    };
  }, []);
  return (
    <div ref={ref} className={`evento evento--${evento.tom ?? "laranja"}`}>
      <strong className="evento__titulo">{evento.titulo}</strong>
      {evento.detalhe && <span className="evento__detalhe">{evento.detalhe}</span>}
    </div>
  );
}

export function EventosDeJogo() {
  const { eventos, dispensar, eventosPausados } = useApp();
  return (
    <div className="eventos" role="status" aria-live="polite">
      {!eventosPausados &&
        eventos.map((e) => <Cartao key={e.id} evento={e} aoSair={() => dispensar(e.id)} />)}
    </div>
  );
}
