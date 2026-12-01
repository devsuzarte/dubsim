// Formatação para exibição (apresentação apenas; nenhuma regra de negócio).
import type { VideoRef } from "../tipos/projeto";

function dois(n: number): string {
  return String(Math.floor(n)).padStart(2, "0");
}

/** 75_400 -> "01:15". */
export function mmss(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${dois(s / 60)}:${dois(s % 60)}`;
}

/** Quadros por segundo do vídeo (30 quando não há vídeo). */
export function fpsDe(video: VideoRef | null | undefined): number {
  if (!video || video.fps_num <= 0 || video.fps_den <= 0) return 30;
  return video.fps_num / video.fps_den;
}

/** Duração de um quadro em segundos. */
export function quadroS(video: VideoRef | null | undefined): number {
  return 1 / fpsDe(video);
}

/** Código de tempo hh:mm:ss:qq (quadros), como no design do editor. */
export function codigoDeTempo(ms: number, fps = 30): string {
  const total = Math.max(0, ms) / 1000;
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = Math.floor(total % 60);
  const q = Math.floor((total - Math.floor(total)) * fps);
  return `${dois(h)}:${dois(m)}:${dois(s)}:${dois(q)}`;
}

/** mm:ss:qq para o relógio do Estúdio. */
export function relogioCurto(ms: number, fps = 30): string {
  const total = Math.max(0, ms) / 1000;
  const m = Math.floor(total / 60);
  const s = Math.floor(total % 60);
  const q = Math.floor((total - Math.floor(total)) * fps);
  return `${dois(m)}:${dois(s)}:${dois(q)}`;
}

/** "-3 dB", "+2 dB", "0 dB". */
export function db(v: number): string {
  const r = Math.round(v * 10) / 10;
  return `${r > 0 ? "+" : ""}${r.toLocaleString("pt-BR")} dB`;
}

/** "0,4 s". */
export function segundos(ms: number): string {
  return `${(ms / 1000).toLocaleString("pt-BR", { maximumFractionDigits: 1 })} s`;
}

/** Intervalo "bonito" para as marcas da régua, conforme a duração. */
export function passoDaRegua(duracaoMs: number, marcasDesejadas = 7): number {
  const passos = [1000, 2000, 5000, 10_000, 15_000, 30_000, 60_000, 120_000, 300_000, 600_000];
  const alvo = duracaoMs / Math.max(1, marcasDesejadas - 1);
  return passos.find((p) => p >= alvo) ?? passos[passos.length - 1]!;
}

/** Texto de erro vindo do núcleo (rejeição da Promise, já em PT-BR). */
export function mensagemDeErro(erro: unknown): string {
  if (typeof erro === "string") return erro;
  if (erro instanceof Error) return erro.message;
  if (erro && typeof erro === "object" && "message" in erro) {
    const m = (erro as { message: unknown }).message;
    if (typeof m === "string") return m;
  }
  return "Erro desconhecido.";
}

/** Iniciais para avatares: "Jogador 2" -> "J2", "Ana Lima" -> "AL". */
export function sigla(nome: string): string {
  // só palavras que começam com letra ou número: "Amigo (simulado)" -> "AS", não "A("
  const partes = nome
    .trim()
    .split(/\s+/)
    .map((p) => p.replace(/^[^\p{L}\p{N}]+/u, ""))
    .filter(Boolean);
  if (partes.length === 0) return "?";
  if (partes.length === 1) return partes[0]!.slice(0, 2).toUpperCase();
  const [a, b] = [partes[0]!, partes[partes.length - 1]!];
  // número no fim: "Jogador 1" -> "J1", "Dublador 0427" -> "D27"
  return (a[0]! + (/^\d+$/.test(b) ? b.slice(-2) : b[0]!)).toUpperCase();
}
