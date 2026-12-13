// Medidor do microfone (evento `nivel_entrada`). Atualiza o DOM direto, sem re-render,
// porque o núcleo manda o nível muitas vezes por segundo.
import { tr } from "../i18n";
import { useRef } from "react";
import { useEventoNucleo } from "../estado/contexto";
import type { NivelEntrada } from "../tipos/estudio";

const BARRAS = 12;
/** no medidor largo cada barra vale um pedaço da faixa; as cores seguem a proporção */
const BARRAS_LARGO = 32;
/** faixa exibida: -60 dBFS (nada aceso) a 0 dBFS (tudo aceso) */
const PISO_DB = -60;

function aceso(rms: number, total: number): number {
  const f = (Math.max(PISO_DB, Math.min(0, rms)) - PISO_DB) / -PISO_DB;
  return Math.round(f * total);
}

function corDaBarra(i: number, total: number): string {
  const f = i / total;
  if (f < 8 / 12) return "var(--ciano)";
  if (f < 10 / 12) return "var(--amarelo)";
  return "var(--laranja)";
}

interface Props {
  participante: string | null;
  rotulo?: string;
  compacto?: boolean;
  /** ocupa a largura toda, com todas as barras do mesmo tamanho (lobby) */
  largo?: boolean;
}

export function MedidorMic({ participante, rotulo, compacto, largo }: Props) {
  rotulo ??= tr("Nível do microfone");
  const ref = useRef<HTMLDivElement | null>(null);
  const pico = useRef({ n: 0, ate: 0 });

  useEventoNucleo<NivelEntrada>(
    (n, f) => n.aoNivelEntrada(f),
    (nivel) => {
      if (!participante || nivel.participante !== participante) return;
      const el = ref.current;
      if (!el) return;
      const barras = el.children;
      const total = barras.length;
      const n = aceso(nivel.rms_db, total);
      const agora = performance.now();
      const np = aceso(nivel.pico_db, total);
      if (np >= pico.current.n || agora > pico.current.ate) pico.current = { n: np, ate: agora + 600 };
      for (let i = 0; i < total; i++) {
        const b = barras[i] as HTMLElement;
        const ligado = i < n || i === pico.current.n - 1;
        b.style.background = ligado ? corDaBarra(i, total) : "var(--apagado)";
      }
      el.setAttribute("aria-valuenow", String(Math.round(nivel.rms_db)));
    },
  );

  return (
    <div
      ref={ref}
      className={`medidor${compacto ? " medidor--compacto" : ""}${largo ? " medidor--largo" : ""}`}
      role="meter"
      aria-label={rotulo}
      aria-valuemin={PISO_DB}
      aria-valuemax={0}
      aria-valuenow={PISO_DB}
    >
      {Array.from({ length: largo ? BARRAS_LARGO : BARRAS }, (_, i) => (
        <div key={i} className="medidor__barra" style={largo ? undefined : { height: `${4 + i}px` }} />
      ))}
    </div>
  );
}
