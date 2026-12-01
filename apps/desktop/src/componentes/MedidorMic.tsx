// Medidor do microfone (evento `nivel_entrada`). Atualiza o DOM direto, sem re-render,
// porque o núcleo manda o nível muitas vezes por segundo.
import { tr } from "../i18n";
import { useRef } from "react";
import { useEventoNucleo } from "../estado/contexto";
import type { NivelEntrada } from "../tipos/estudio";

const BARRAS = 12;
/** faixa exibida: -60 dBFS (nada aceso) a 0 dBFS (tudo aceso) */
const PISO_DB = -60;

function aceso(rms: number): number {
  const f = (Math.max(PISO_DB, Math.min(0, rms)) - PISO_DB) / -PISO_DB;
  return Math.round(f * BARRAS);
}

function corDaBarra(i: number): string {
  if (i < 8) return "var(--ciano)";
  if (i < 10) return "var(--amarelo)";
  return "var(--laranja)";
}

interface Props {
  participante: string | null;
  rotulo?: string;
  compacto?: boolean;
}

export function MedidorMic({ participante, rotulo, compacto }: Props) {
  rotulo ??= tr("Nível do microfone");
  const ref = useRef<HTMLDivElement | null>(null);
  const pico = useRef({ n: 0, ate: 0 });

  useEventoNucleo<NivelEntrada>(
    (n, f) => n.aoNivelEntrada(f),
    (nivel) => {
      if (!participante || nivel.participante !== participante) return;
      const el = ref.current;
      if (!el) return;
      const n = aceso(nivel.rms_db);
      const agora = performance.now();
      const np = aceso(nivel.pico_db);
      if (np >= pico.current.n || agora > pico.current.ate) pico.current = { n: np, ate: agora + 600 };
      const barras = el.children;
      for (let i = 0; i < barras.length; i++) {
        const b = barras[i] as HTMLElement;
        const ligado = i < n || i === pico.current.n - 1;
        b.style.background = ligado ? corDaBarra(i) : "var(--apagado)";
      }
      el.setAttribute("aria-valuenow", String(Math.round(nivel.rms_db)));
    },
  );

  return (
    <div
      ref={ref}
      className={`medidor${compacto ? " medidor--compacto" : ""}`}
      role="meter"
      aria-label={rotulo}
      aria-valuemin={PISO_DB}
      aria-valuemax={0}
      aria-valuenow={PISO_DB}
    >
      {Array.from({ length: BARRAS }, (_, i) => (
        <div key={i} className="medidor__barra" style={{ height: `${4 + i}px` }} />
      ))}
    </div>
  );
}
