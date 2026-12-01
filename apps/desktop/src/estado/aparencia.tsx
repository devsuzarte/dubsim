// Personalização (Perfil e aparência → Sistema / Usuário): predefinições de cor, cores
// livres, imagem de fundo com opacidade e desfoque, e idioma. "Sistema" vale para todos os
// perfis deste PC; "Usuário" vale só para o perfil atual (ou segue o sistema).
// O núcleo só guarda o JSON (aparencia_ler / aparencia_salvar).
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { definirIdioma, type Idioma } from "../i18n";
import type { Nucleo } from "../servicos/nucleo";

export interface Aparencia {
  predefinicao: string;
  destaque: string;
  secundaria: string;
  fundo: string;
  superficie: string;
  texto: string;
  /** imagem de fundo (caminho no PC ou URL de dados no modo simulado) */
  imagem: string | null;
  /** 0 a 1 */
  opacidade: number;
  /** desfoque da imagem em px */
  desfoque: number;
  idioma: Idioma;
}

export interface AparenciaUsuario {
  usar_sistema: boolean;
  aparencia: Aparencia;
}

export interface ArquivoAparencia {
  versao: 1;
  sistema: Aparencia;
  usuarios: Record<string, AparenciaUsuario>;
}

type Cores = Pick<Aparencia, "destaque" | "secundaria" | "fundo" | "superficie" | "texto">;

export const PREDEFINICOES: { id: string; nome: string; cores: Cores }[] = [
  { id: "estudio", nome: "Estúdio", cores: { fundo: "#0b0c10", superficie: "#14161c", texto: "#f2f1ee", destaque: "#ff6a2b", secundaria: "#49d3e6" } },
  { id: "meia-noite", nome: "Meia-noite", cores: { fundo: "#0a0f1f", superficie: "#121a30", texto: "#e8ecf8", destaque: "#7c9cff", secundaria: "#5ee6c8" } },
  { id: "neon", nome: "Neon", cores: { fundo: "#0d0714", superficie: "#181026", texto: "#f5eefe", destaque: "#ff3fa4", secundaria: "#9b6bff" } },
  { id: "floresta", nome: "Floresta", cores: { fundo: "#0a110d", superficie: "#121d17", texto: "#eef4ee", destaque: "#f2a541", secundaria: "#59d18c" } },
  { id: "areia", nome: "Areia (claro)", cores: { fundo: "#f2eee6", superficie: "#fffdf8", texto: "#1d1d22", destaque: "#d9541a", secundaria: "#0f7c8c" } },
];

export const APARENCIA_PADRAO: Aparencia = {
  predefinicao: "estudio",
  ...PREDEFINICOES[0]!.cores,
  imagem: null,
  opacidade: 0.35,
  desfoque: 0,
  idioma: "pt-BR",
};

function arquivoPadrao(): ArquivoAparencia {
  return { versao: 1, sistema: { ...APARENCIA_PADRAO }, usuarios: {} };
}

/** Garante todos os campos (arquivo antigo, valores fora do intervalo). */
export function normalizar(a: Partial<Aparencia> | null | undefined): Aparencia {
  const r = { ...APARENCIA_PADRAO, ...(a ?? {}) };
  r.opacidade = Math.min(1, Math.max(0, Number(r.opacidade) || 0));
  r.desfoque = Math.min(20, Math.max(0, Number(r.desfoque) || 0));
  if (r.idioma !== "en-US") r.idioma = "pt-BR";
  for (const k of ["destaque", "secundaria", "fundo", "superficie", "texto"] as const) {
    if (!/^#[0-9a-f]{6}$/i.test(r[k])) r[k] = APARENCIA_PADRAO[k];
  }
  return r;
}

function lerArquivo(v: unknown): ArquivoAparencia {
  if (!v || typeof v !== "object") return arquivoPadrao();
  const o = v as Partial<ArquivoAparencia>;
  const usuarios: Record<string, AparenciaUsuario> = {};
  for (const [id, u] of Object.entries(o.usuarios ?? {})) {
    usuarios[id] = { usar_sistema: u?.usar_sistema !== false, aparencia: normalizar(u?.aparencia) };
  }
  return { versao: 1, sistema: normalizar(o.sistema), usuarios };
}

// ---- cores derivadas

function rgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}
function hex([r, g, b]: [number, number, number]): string {
  return `#${[r, g, b].map((v) => Math.round(v).toString(16).padStart(2, "0")).join("")}`;
}
/** mistura `a` com `b` (0 = só a, 1 = só b) */
export function misturar(a: string, b: string, f: number): string {
  const x = rgb(a);
  const y = rgb(b);
  return hex([x[0] + (y[0] - x[0]) * f, x[1] + (y[1] - x[1]) * f, x[2] + (y[2] - x[2]) * f]);
}
function luminancia(h: string): number {
  const [r, g, b] = rgb(h).map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** Variáveis CSS do tema (as mesmas de estilos.css). */
export function variaveis(a: Aparencia): Record<string, string> {
  const claro = luminancia(a.fundo) > 0.5;
  return {
    "--fundo": a.fundo,
    "--sup": a.superficie,
    "--sup2": misturar(a.superficie, a.texto, 0.035),
    "--sup3": misturar(a.superficie, a.texto, 0.06),
    "--borda": misturar(a.superficie, a.texto, claro ? 0.12 : 0.08),
    "--borda2": misturar(a.superficie, a.texto, claro ? 0.2 : 0.14),
    "--texto": a.texto,
    "--suave": misturar(a.texto, a.fundo, 0.38),
    "--laranja": a.destaque,
    "--ciano": a.secundaria,
    "--apagado": misturar(a.superficie, a.texto, 0.12),
    "--sobre-destaque": luminancia(a.destaque) > 0.4 ? "#111111" : "#ffffff",
    "--sobre-secundaria": luminancia(a.secundaria) > 0.4 ? "#111111" : "#ffffff",
    "color-scheme": claro ? "light" : "dark",
  };
}

export function aplicarTema(a: Aparencia) {
  if (typeof document === "undefined") return;
  const raiz = document.documentElement;
  for (const [k, v] of Object.entries(variaveis(a))) {
    if (k === "color-scheme") raiz.style.colorScheme = v;
    else raiz.style.setProperty(k, v);
  }
  raiz.dataset.tema = a.predefinicao;
}

// ---- contexto

interface EstadoAparencia {
  arquivo: ArquivoAparencia;
  /** a aparência em uso (usuário ou sistema) */
  efetiva: Aparencia;
  /** salva (e aplica) o arquivo inteiro */
  salvar: (a: ArquivoAparencia) => Promise<void>;
  /** só mostra, sem salvar (prévia enquanto edita) */
  previa: (a: Aparencia | null) => void;
  urlDaImagem: (img: string | null) => string;
}

const Contexto = createContext<EstadoAparencia | null>(null);

export function useAparencia(): EstadoAparencia {
  const c = useContext(Contexto);
  if (!c) throw new Error("useAparencia fora do ProvedorAparencia");
  return c;
}

export function efetivaDe(arquivo: ArquivoAparencia, perfilId: string | null | undefined): Aparencia {
  const u = perfilId ? arquivo.usuarios[perfilId] : undefined;
  return u && !u.usar_sistema ? u.aparencia : arquivo.sistema;
}

export function ProvedorAparencia({
  nucleo,
  perfilId,
  children,
}: {
  nucleo: Nucleo;
  perfilId: string | null | undefined;
  children: ReactNode;
}) {
  const [arquivo, setArquivo] = useState<ArquivoAparencia>(arquivoPadrao);
  const [emPrevia, setEmPrevia] = useState<Aparencia | null>(null);

  useEffect(() => {
    let vivo = true;
    nucleo
      .lerAparencia()
      .then((v) => vivo && setArquivo(lerArquivo(v)))
      .catch(() => undefined);
    return () => {
      vivo = false;
    };
  }, [nucleo]);

  const efetiva = useMemo(() => efetivaDe(arquivo, perfilId), [arquivo, perfilId]);
  const mostrada = emPrevia ?? efetiva;

  useEffect(() => aplicarTema(mostrada), [mostrada]);
  // o idioma muda só ao salvar (trocar remonta as telas e fecharia o editor)
  useEffect(() => definirIdioma(efetiva.idioma), [efetiva.idioma]);

  const salvar = useCallback(
    async (a: ArquivoAparencia) => {
      const limpo = lerArquivo(a);
      await nucleo.salvarAparencia(limpo);
      setArquivo(limpo);
      setEmPrevia(null);
    },
    [nucleo],
  );

  const urlDaImagem = useCallback(
    (img: string | null) => (!img ? "" : /^(data:|blob:|https?:)/.test(img) ? img : nucleo.urlDeArquivo(img)),
    [nucleo],
  );

  const valor = useMemo<EstadoAparencia>(
    () => ({ arquivo, efetiva, salvar, previa: setEmPrevia, urlDaImagem }),
    [arquivo, efetiva, salvar, urlDaImagem],
  );

  const url = urlDaImagem(mostrada.imagem);
  return (
    <Contexto.Provider value={valor}>
      {url && (
        <div
          className="fundo-imagem"
          aria-hidden="true"
          style={{
            backgroundImage: `url("${url}")`,
            opacity: mostrada.opacidade,
            filter: mostrada.desfoque ? `blur(${mostrada.desfoque}px)` : undefined,
          }}
        />
      )}
      {children}
    </Contexto.Provider>
  );
}
