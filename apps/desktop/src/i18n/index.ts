// Idioma da interface (pt-BR e en-US). O texto em português é a chave: `tr("Salvar")`
// devolve "Save" em en-US e o próprio texto em pt-BR (ou quando falta tradução).
// Variáveis: `tr("Faixa «{nome}» adicionada", { nome })`.
// Trocar o idioma remonta o app (App usa o idioma como `key`).
import { EN } from "./en";

export type Idioma = "pt-BR" | "en-US";
export const IDIOMAS: { id: Idioma; nome: string }[] = [
  { id: "pt-BR", nome: "Português (Brasil)" },
  { id: "en-US", nome: "English (US)" },
];

let atual: Idioma = "pt-BR";
const ouvintes = new Set<(i: Idioma) => void>();

export function idiomaAtual(): Idioma {
  return atual;
}

export function definirIdioma(i: Idioma) {
  if (i !== "pt-BR" && i !== "en-US") i = "pt-BR";
  if (i === atual) return;
  atual = i;
  if (typeof document !== "undefined") document.documentElement.lang = i;
  ouvintes.forEach((f) => f(i));
}

export function aoMudarIdioma(f: (i: Idioma) => void): () => void {
  ouvintes.add(f);
  return () => ouvintes.delete(f);
}

export function tr(pt: string, vars?: Record<string, string | number>): string {
  const base = atual === "en-US" ? (EN[pt] ?? pt) : pt;
  if (!vars) return base;
  return base.replace(/\{(\w+)\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m));
}

/** Plural simples: `trn(n, "1 fala", "{n} falas")`. */
export function trn(n: number, um: string, varios: string): string {
  return tr(n === 1 ? um : varios, { n });
}
