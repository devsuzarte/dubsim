// Estado de apresentação do app: tela atual, último ProjetoAberto e SessionView recebidos do
// núcleo, perfil e jogadores deste PC. Nada aqui decide regra de jogo: tudo o que é mostrado
// veio do núcleo (retorno de comando ou evento).
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import type { Cancelar, Nucleo } from "../servicos/nucleo";
import type { ProjetoAberto } from "../tipos/projeto";
import type { JogadorLocal, ModoSessao, Perfil } from "../tipos/estudio";
import type { SessionView } from "../tipos/sessao";
import { mensagemDeErro } from "../util/formato";
import { avisar } from "../util/notificar";

export type Tela =
  | { nome: "inicio" }
  | { nome: "editor" }
  | { nome: "estudio"; fala?: string }
  | { nome: "sala"; aba: "amigos" | "entrar" }
  | { nome: "espera" }
  | { nome: "resultado" };

export interface EventoDeJogo {
  id: number;
  titulo: string;
  detalhe?: string;
  tom?: "laranja" | "ciano" | "amarelo";
}

export interface EstadoApp {
  nucleo: Nucleo;
  simulado: boolean;
  tela: Tela;
  navegar: (t: Tela) => void;
  projeto: ProjetoAberto | null;
  definirProjeto: (p: ProjetoAberto | null) => void;
  sessao: SessionView | null;
  definirSessao: (s: SessionView | null) => void;
  modo: ModoSessao | null;
  /** jogadores deste computador, na ordem J1, J2 (ids de participante da sessão) */
  locais: JogadorLocal[];
  definirModo: (m: ModoSessao | null, locais: JogadorLocal[]) => void;
  perfil: Perfil | null;
  recarregarPerfil: () => Promise<void>;
  /** eventos de jogo temporários (RF-EXP-06); ficam na fila enquanto `eventosPausados` */
  eventos: EventoDeJogo[];
  anunciar: (e: Omit<EventoDeJogo, "id">) => void;
  dispensar: (id: number) => void;
  eventosPausados: boolean;
  pausarEventos: (pausar: boolean) => void;
}

const Contexto = createContext<EstadoApp | null>(null);

export function useApp(): EstadoApp {
  const c = useContext(Contexto);
  if (!c) throw new Error("useApp fora do ProvedorApp");
  return c;
}

export function useNucleo(): Nucleo {
  return useApp().nucleo;
}

interface Props {
  nucleo: Nucleo;
  simulado: boolean;
  telaInicial?: Tela;
  /** Para testes: projeto já aberto ao montar. */
  projetoInicial?: ProjetoAberto | null;
  children: ReactNode;
}

export function ProvedorApp({ nucleo, simulado, telaInicial, projetoInicial, children }: Props) {
  const [tela, setTela] = useState<Tela>(telaInicial ?? { nome: "inicio" });
  const [projeto, setProjeto] = useState<ProjetoAberto | null>(projetoInicial ?? null);
  const [sessao, setSessao] = useState<SessionView | null>(null);
  const [modo, setModo] = useState<ModoSessao | null>(null);
  const [locais, setLocais] = useState<JogadorLocal[]>([]);
  const [perfil, setPerfil] = useState<Perfil | null>(null);
  const [eventos, setEventos] = useState<EventoDeJogo[]>([]);
  const [eventosPausados, setEventosPausados] = useState(false);
  const proximoEvento = useRef(1);

  const recarregarPerfil = useCallback(async () => {
    try {
      setPerfil(await nucleo.perfilAtual());
    } catch {
      setPerfil(null);
    }
  }, [nucleo]);

  // Assinaturas globais: projeto e sessão podem mudar por iniciativa do núcleo
  // (take novo, outro participante na LAN etc.).
  useEffect(() => {
    let vivo = true;
    const cancelar: Cancelar[] = [];
    const guardar = (p: Promise<Cancelar>) =>
      p
        .then((c) => (vivo ? cancelar.push(c) : c()))
        .catch(() => {
          /* sem eventos disponíveis */
        });
    guardar(nucleo.aoProjeto((p) => setProjeto(p)));
    guardar(nucleo.aoSessao((s) => setSessao(s)));
    void recarregarPerfil();
    return () => {
      vivo = false;
      cancelar.forEach((c) => c());
    };
  }, [nucleo, recarregarPerfil]);

  const anunciar = useCallback((e: Omit<EventoDeJogo, "id">) => {
    const id = proximoEvento.current++;
    setEventos((lista) => [...lista.slice(-2), { ...e, id }]);
  }, []);
  const dispensar = useCallback((id: number) => setEventos((l) => l.filter((e) => e.id !== id)), []);
  const definirModo = useCallback((m: ModoSessao | null, l: JogadorLocal[]) => {
    setModo(m);
    setLocais(l);
  }, []);

  const valor = useMemo<EstadoApp>(
    () => ({
      nucleo,
      simulado,
      tela,
      navegar: setTela,
      projeto,
      definirProjeto: setProjeto,
      sessao,
      definirSessao: setSessao,
      modo,
      locais,
      definirModo,
      perfil,
      recarregarPerfil,
      eventos,
      anunciar,
      dispensar,
      eventosPausados,
      pausarEventos: setEventosPausados,
    }),
    [nucleo, simulado, tela, projeto, sessao, modo, locais, definirModo, perfil, recarregarPerfil, eventos, anunciar, dispensar, eventosPausados],
  );

  return <Contexto.Provider value={valor}>{children}</Contexto.Provider>;
}

export interface OpcoesAcao {
  /** mostra o erro só no componente (via `erro`), sem toast */
  inline?: boolean;
  /** título do toast de erro */
  titulo?: string;
}

/**
 * Executa um comando do núcleo mostrando o erro em PT-BR que ele devolver (toast vermelho,
 * ou só no componente com `{ inline: true }`).
 * `rodar` devolve o resultado ou `undefined` em caso de erro.
 */
export function useAcao() {
  const [erro, setErro] = useState<string | null>(null);
  const [ocupado, setOcupado] = useState(false);
  const montado = useRef(true);
  useEffect(() => {
    montado.current = true;
    return () => {
      montado.current = false;
    };
  }, []);
  const rodar = useCallback(async <T,>(f: () => Promise<T>, opcoes?: OpcoesAcao): Promise<T | undefined> => {
    setErro(null);
    setOcupado(true);
    try {
      return await f();
    } catch (e) {
      const msg = mensagemDeErro(e);
      if (montado.current) setErro(msg);
      // erro de campo aparece no próprio componente; o resto vira toast vermelho
      if (!opcoes?.inline) avisar.falha(msg, opcoes?.titulo);
      return undefined;
    } finally {
      if (montado.current) setOcupado(false);
    }
  }, []);
  return { rodar, erro, setErro, ocupado };
}

/** Assina um evento do núcleo enquanto o componente estiver montado. */
export function useEventoNucleo<T>(
  assinar: (n: Nucleo, f: (v: T) => void) => Promise<Cancelar>,
  ao: (v: T) => void,
) {
  const nucleo = useNucleo();
  const aoRef = useRef(ao);
  aoRef.current = ao;
  const assinarRef = useRef(assinar);
  useEffect(() => {
    let vivo = true;
    let cancelar: Cancelar | null = null;
    assinarRef
      .current(nucleo, (v) => {
        if (vivo) aoRef.current(v);
      })
      .then((c) => {
        if (vivo) cancelar = c;
        else c();
      })
      .catch(() => {
        /* sem eventos */
      });
    return () => {
      vivo = false;
      cancelar?.();
    };
  }, [nucleo]);
}
