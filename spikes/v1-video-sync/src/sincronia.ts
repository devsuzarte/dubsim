// Lógica pura da V1: decisão de correção do vídeo, mapeamento de relógios e estatística.
// Sem DOM e sem Tauri, para ser testada com Vitest.

export type Modo = "hibrido" | "seek" | "taxa";

export interface Correcao {
  tipo: "nada" | "taxa" | "seek";
  /** playbackRate a aplicar (tipo "taxa" ou volta a 1 em "nada"). */
  taxa: number;
}

/** Acima disso o vídeo é reposicionado (seek) mesmo no modo híbrido. */
export const LIMITE_SEEK_QUADROS = 4;
/** Variação máxima de playbackRate no ajuste fino. */
export const TAXA_MAX = 0.05;

/**
 * Decide a correção a partir da diferença vídeo − áudio (ms).
 * ADR-0011 §4: corrigir quando a diferença passar de meio quadro.
 */
export function decidir(difMs: number, modo: Modo, quadroMs: number, taxaAtual = 1): Correcao {
  const abs = Math.abs(difMs);
  if (modo === "seek") {
    return abs > quadroMs / 2 ? { tipo: "seek", taxa: 1 } : { tipo: "nada", taxa: 1 };
  }
  if (modo === "hibrido" && abs > LIMITE_SEEK_QUADROS * quadroMs) {
    return { tipo: "seek", taxa: 1 };
  }
  if (abs > quadroMs / 2) {
    // vídeo adiantado (dif > 0) -> mais lento; corrige a diferença em ~1 s
    const ajuste = Math.max(-TAXA_MAX, Math.min(TAXA_MAX, difMs / 1000));
    return { tipo: "taxa", taxa: 1 - ajuste };
  }
  // histerese: volta a 1 só quando a diferença cai abaixo de 1/4 de quadro
  if (taxaAtual !== 1 && abs > quadroMs / 4) return { tipo: "nada", taxa: taxaAtual };
  return { tipo: "nada", taxa: 1 };
}

/**
 * Sincronização dos relógios (estilo NTP): com o instante JS de envio e de resposta e o
 * instante Rust lido no meio, devolve o deslocamento rust − js. Usa a amostra de menor
 * ida e volta.
 */
export function deslocamento(amostras: { envio: number; resposta: number; rust: number }[]): {
  desloc: number;
  idaVolta: number;
} {
  if (amostras.length === 0) throw new Error("sem amostras");
  const melhor = amostras.reduce((a, b) => (b.resposta - b.envio < a.resposta - a.envio ? b : a));
  return {
    desloc: melhor.rust - (melhor.envio + melhor.resposta) / 2,
    idaVolta: melhor.resposta - melhor.envio,
  };
}

export interface LeituraRelogio {
  pos_ms: number;
  t_ms: number;
  tocando: boolean;
}

/** Posição do áudio (ms) no instante JS `tJs` (performance.now), a partir da última leitura. */
export function audioEm(leitura: LeituraRelogio, desloc: number, tJs: number): number {
  if (!leitura.tocando) return leitura.pos_ms;
  return leitura.pos_ms + (tJs + desloc - leitura.t_ms);
}

/** Quadro que contém o instante `ms` (o que deve aparecer após um seek para `ms`). */
export function quadroEsperado(ms: number, fps: number): number {
  return Math.floor((ms * fps) / 1000 + 1e-6);
}

/** Índice do quadro exibido a partir do mediaTime (s) do requestVideoFrameCallback. */
export function quadroDeMediaTime(mediaTimeS: number, fps: number): number {
  return Math.round(mediaTimeS * fps);
}

/**
 * Dessincronia (ms) entre o áudio audível e o centro do quadro exibido.
 * Positivo: áudio à frente do vídeo.
 */
export function dessincronia(audioMs: number, mediaTimeS: number, quadroMs: number): number {
  return audioMs - (mediaTimeS * 1000 + quadroMs / 2);
}

export function percentil(v: number[], p: number): number {
  if (v.length === 0) return NaN;
  const s = [...v].sort((a, b) => a - b);
  const i = Math.min(s.length - 1, Math.max(0, Math.ceil((p / 100) * s.length) - 1));
  return s[i];
}

export function media(v: number[]): number {
  return v.length ? v.reduce((a, b) => a + b, 0) / v.length : NaN;
}

/** Inclinação (unidade de y por unidade de x) da regressão linear. */
export function inclinacao(x: number[], y: number[]): number {
  const n = Math.min(x.length, y.length);
  if (n < 2) return 0;
  const mx = media(x.slice(0, n));
  const my = media(y.slice(0, n));
  let num = 0;
  let den = 0;
  for (let i = 0; i < n; i++) {
    num += (x[i] - mx) * (y[i] - my);
    den += (x[i] - mx) ** 2;
  }
  return den === 0 ? 0 : num / den;
}

/** Quadros que não chegaram a ser apresentados, pelos saltos de presentedFrames. */
export function quadrosPulados(presented: number[]): number {
  let p = 0;
  for (let i = 1; i < presented.length; i++) {
    const d = presented[i] - presented[i - 1];
    if (d > 1) p += d - 1;
  }
  return p;
}

export function csv(cabecalho: string[], linhas: (string | number)[][]): string {
  const f = (x: string | number) =>
    typeof x === "number" ? (Number.isFinite(x) ? x.toFixed(3) : "") : `"${x.replace(/"/g, '""')}"`;
  return [cabecalho.join(","), ...linhas.map((l) => l.map(f).join(","))].join("\n") + "\n";
}
