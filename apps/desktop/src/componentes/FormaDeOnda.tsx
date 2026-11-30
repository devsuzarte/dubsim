// Forma de onda desenhada em SVG a partir dos picos que o núcleo calcula (`formaDeOnda`).
// Os picos da fonte inteira ficam em cache; cada clipe mostra só o seu trecho.
import { useEffect, useMemo, useRef, useState } from "react";
import { useNucleo } from "../estado/contexto";
import type { Nucleo } from "../servicos/nucleo";
import { CURVA, comPreferencia, gsap } from "../animacao/gsap";

/** pontos por segundo de áudio pedidos ao núcleo */
const RESOLUCAO = 8;
const MAX_PONTOS = 4000;

const caches = new WeakMap<Nucleo, Map<string, Promise<number[]>>>();

function picosDaFonte(nucleo: Nucleo, fonte: string, duracaoFonteMs: number): Promise<number[]> {
  let cache = caches.get(nucleo);
  if (!cache) {
    cache = new Map();
    caches.set(nucleo, cache);
  }
  const pontos = Math.max(16, Math.min(MAX_PONTOS, Math.round((duracaoFonteMs / 1000) * RESOLUCAO)));
  const chave = `${fonte}:${pontos}`;
  let p = cache.get(chave);
  if (!p) {
    p = nucleo.formaDeOnda(fonte, pontos).catch(() => [] as number[]);
    cache.set(chave, p);
  }
  return p;
}

interface Props {
  fonte: string;
  duracaoFonteMs: number;
  inicioMs?: number;
  duracaoMs?: number;
  cor?: string;
  className?: string;
}

export function FormaDeOnda({ fonte, duracaoFonteMs, inicioMs = 0, duracaoMs, cor = "currentColor", className }: Props) {
  const nucleo = useNucleo();
  const [picos, setPicos] = useState<number[]>([]);
  const ref = useRef<SVGPathElement | null>(null);

  useEffect(() => {
    let vivo = true;
    void picosDaFonte(nucleo, fonte, duracaoFonteMs).then((p) => {
      if (vivo) setPicos(p);
    });
    return () => {
      vivo = false;
    };
  }, [nucleo, fonte, duracaoFonteMs]);

  const trecho = useMemo(() => {
    if (picos.length === 0 || duracaoFonteMs <= 0) return [];
    const dur = duracaoMs ?? duracaoFonteMs - inicioMs;
    const a = Math.max(0, Math.floor((inicioMs / duracaoFonteMs) * picos.length));
    const b = Math.min(picos.length, Math.ceil(((inicioMs + dur) / duracaoFonteMs) * picos.length));
    return picos.slice(a, Math.max(a + 1, b));
  }, [picos, inicioMs, duracaoMs, duracaoFonteMs]);

  const d = useMemo(() => {
    const partes: string[] = [];
    trecho.forEach((h, i) => {
      const a = Math.max(2, h * 46);
      partes.push(`M${i + 0.15} ${50 - a}h0.7v${a * 2}h-0.7z`);
    });
    return partes.join("");
  }, [trecho]);

  useEffect(() => {
    const el = ref.current;
    if (!el || !d) return;
    const mm = comPreferencia(
      () => {
        gsap.from(el, { scaleY: 0.1, opacity: 0, transformOrigin: "50% 50%", duration: 0.4, ease: CURVA.entrada });
      },
      () => undefined,
    );
    return () => mm.revert();
  }, [d]);

  return (
    <svg
      className={className ?? "onda"}
      viewBox={`0 0 ${Math.max(1, trecho.length)} 100`}
      preserveAspectRatio="none"
      aria-hidden="true"
      focusable="false"
    >
      <path ref={ref} d={d} fill={cor} />
    </svg>
  );
}
