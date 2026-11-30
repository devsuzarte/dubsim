// Relógio da interface: recebe o evento `relogio` do núcleo (~30/s) e estima a posição a
// cada quadro de tela (requestAnimationFrame), sem passar pelo estado do React. Assim o
// cursor, o tempo e o vídeo andam lisos e a tela não é redesenhada 30 vezes por segundo
// (prioridade do vídeo, RNF-EXP-08). O relógio mestre continua sendo o áudio no Rust.
import { useEffect, useRef } from "react";
import type { Nucleo } from "../servicos/nucleo";
import type { Relogio } from "../tipos/estudio";

interface Amostra {
  posicao: number;
  tocando: boolean;
  /** performance.now() quando a amostra chegou */
  em: number;
}

type Ouvinte = (posicaoMs: number, tocando: boolean) => void;

class RelogioInterpolado {
  private ultima: Amostra = { posicao: 0, tocando: false, em: 0 };
  private ouvintes = new Set<Ouvinte>();
  private quadro = 0;
  private cancelarNucleo: Promise<() => void> | null = null;

  constructor(private nucleo: Nucleo) {}

  private garantirAssinatura() {
    if (this.cancelarNucleo) return;
    this.cancelarNucleo = this.nucleo.aoRelogio((r: Relogio) => this.receber(r));
  }

  receber(r: Relogio) {
    const agora = performance.now();
    const estimada = this.posicao(agora);
    // Evita "voltar no tempo" por atraso do evento: só aceita recuo maior que 120 ms
    // (seek de verdade) ou parada.
    const recuoPequeno = this.ultima.tocando && r.tocando && r.posicao_ms < estimada && estimada - r.posicao_ms < 120;
    this.ultima = {
      posicao: recuoPequeno ? estimada : r.posicao_ms,
      tocando: r.tocando,
      em: agora,
    };
    if (!r.tocando) this.avisar(agora);
  }

  /** Posição estimada agora (ms). */
  posicao(agora = performance.now()): number {
    const u = this.ultima;
    if (!u.tocando) return u.posicao;
    // limite de 250 ms sem eventos: não extrapola além disso
    return u.posicao + Math.min(250, Math.max(0, agora - u.em));
  }

  tocando(): boolean {
    return this.ultima.tocando;
  }

  /** Posição imposta pela interface (seek com o player parado). */
  definir(posicaoMs: number) {
    this.ultima = { posicao: posicaoMs, tocando: this.ultima.tocando, em: performance.now() };
    this.avisar(performance.now());
  }

  ouvir(f: Ouvinte): () => void {
    this.garantirAssinatura();
    this.ouvintes.add(f);
    f(this.posicao(), this.tocando());
    if (!this.quadro) this.quadro = requestAnimationFrame(this.laco);
    return () => {
      this.ouvintes.delete(f);
      if (this.ouvintes.size === 0 && this.quadro) {
        cancelAnimationFrame(this.quadro);
        this.quadro = 0;
      }
    };
  }

  private avisar(agora: number) {
    const p = this.posicao(agora);
    const t = this.tocando();
    for (const f of this.ouvintes) f(p, t);
  }

  private laco = (agora: number) => {
    if (this.ultima.tocando) this.avisar(agora);
    this.quadro = this.ouvintes.size > 0 ? requestAnimationFrame(this.laco) : 0;
  };
}

const porNucleo = new WeakMap<Nucleo, RelogioInterpolado>();

export function relogioDe(nucleo: Nucleo): RelogioInterpolado {
  let r = porNucleo.get(nucleo);
  if (!r) {
    r = new RelogioInterpolado(nucleo);
    porNucleo.set(nucleo, r);
  }
  return r;
}

/** Chama `f` a cada quadro enquanto toca (e quando para), com a posição estimada. */
export function useQuadroDoRelogio(nucleo: Nucleo, f: Ouvinte) {
  const ref = useRef(f);
  ref.current = f;
  useEffect(() => relogioDe(nucleo).ouvir((p, t) => ref.current(p, t)), [nucleo]);
}
