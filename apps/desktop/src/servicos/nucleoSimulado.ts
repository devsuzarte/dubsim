// Núcleo SIMULADO, em memória, para desenvolver no navegador (`npm run dev`) e para os testes.
// Implementa a interface `Nucleo` com dados de demonstração. As regras reais (edição, sessão,
// gravação, pontuação, exportação) ficam no Rust; aqui há só uma imitação simples e crível,
// para a interface ter o que mostrar. Nada daqui vai para o app instalado.
import type { Cancelar, ComandoSessao, Nucleo } from "./nucleo";
import type {
  Camada,
  Clipe,
  Edicao,
  Fala,
  FonteDeMidia,
  NotaTake,
  Projeto,
  ProjetoAberto,
  ProjetoResumo,
  Take,
} from "../tipos/projeto";
import type {
  Desafio,
  Dispositivos,
  EstadoGravacao,
  InfoSalaLan,
  JogadorLocal,
  ModoSessao,
  NivelEntrada,
  Perfil,
  ProgressoExportacao,
  Relogio,
  ResultadoCena,
  ResultadoFala,
  TakeGravado,
} from "../tipos/estudio";
import type { SessionState, SessionView } from "../tipos/sessao";

export interface OpcoesSimulado {
  /** multiplica todos os atrasos simulados (0,01 nos testes deixa tudo 100x mais rápido) */
  escalaTempo?: number;
  /** começa sem nenhum projeto recente */
  semRecentes?: boolean;
}

const PASTA_BASE = "/simulado/Documentos/DUBSIM";
const PRE_ROLL_MS = 3000;
const POS_ROLL_MS = 1000;

type Ouvinte<T> = (v: T) => void;

class Canal<T> {
  private ouvintes = new Set<Ouvinte<T>>();
  ouvir(f: Ouvinte<T>): Promise<Cancelar> {
    this.ouvintes.add(f);
    return Promise.resolve(() => {
      this.ouvintes.delete(f);
    });
  }
  emitir(v: T) {
    for (const f of [...this.ouvintes]) f(v);
  }
  get tamanho() {
    return this.ouvintes.size;
  }
}

function clonar<T>(v: T): T {
  return structuredClone(v);
}

/** Pseudoaleatório determinístico a partir de um texto. */
function semente(texto: string): () => number {
  let h = 2166136261;
  for (let i = 0; i < texto.length; i++) {
    h ^= texto.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return () => {
    h ^= h << 13;
    h ^= h >>> 17;
    h ^= h << 5;
    return ((h >>> 0) % 100000) / 100000;
  };
}

function cadeiaVazia() {
  return { versao: 1, efeitos: [] };
}

function demoPonte(): Projeto {
  const camada = (id: string, name: string, kind: Camada["kind"], clips: Clipe[]): Camada => ({
    id,
    name,
    kind,
    volume_db: 0,
    muted: false,
    solo: false,
    effects: cadeiaVazia(),
    clips,
  });
  const clipe = (id: string, source: string, start: number, dur: number, line: string | null = null): Clipe => ({
    id,
    source,
    source_in_ms: start,
    start_ms: start,
    duration_ms: dur,
    gain_db: 0,
    line,
  });
  return {
    format_version: 1,
    id: "demo-ponte",
    name: "demo-ponte",
    duration_ms: 180_000,
    video: { file: "video/demo-ponte.mp4", duration_ms: 180_000, width: 1920, height: 1080, fps_num: 30, fps_den: 1 },
    sources: [
      { id: "src-original", file: "audio/original.wav", duration_ms: 180_000, sample_rate: 48_000, channels: 2 },
      { id: "src-fundo", file: "audio/fundo.wav", duration_ms: 180_000, sample_rate: 48_000, channels: 2 },
    ],
    // 01/12/2026: A0 (áudio original, guia) e A1 (fundo); as falas são marcações (F)
    layers: [
      camada("l-original", "Áudio original", { type: "original" }, [clipe("c-o1", "src-original", 0, 180_000)]),
      camada("l-fundo", "Fundo", { type: "background" }, [clipe("c-f1", "src-fundo", 0, 180_000)]),
    ],
    characters: [
      { id: "capita", name: "Capitã" },
      { id: "piloto", name: "Piloto" },
    ],
    lines: [
      { id: "f1", character: "capita", start_ms: 27_000, end_ms: 31_500, text: "Não temos tempo. Liguem os motores!" },
      { id: "f2", character: "capita", start_ms: 45_000, end_ms: 50_000, text: "Segurem firme, vamos atravessar a ponte." },
      { id: "f3", character: "piloto", start_ms: 92_000, end_ms: 96_000, text: "Sim, senhora. Motores no máximo!" },
      { id: "f4", character: "piloto", start_ms: 108_000, end_ms: 112_500, text: "A ponte não vai aguentar o nosso peso!" },
    ],
    takes: [],
    active_takes: {},
  };
}

function projetoImportado(id: string, nome: string, duracao: number): Projeto {
  return {
    format_version: 1,
    id,
    name: nome,
    duration_ms: duracao,
    video: { file: `video/${nome}.mp4`, duration_ms: duracao, width: 1920, height: 1080, fps_num: 30, fps_den: 1 },
    sources: [{ id: `${id}-audio`, file: "audio/original.wav", duration_ms: duracao, sample_rate: 48_000, channels: 2 }],
    layers: [
      {
        id: `${id}-l1`,
        name: "Áudio original",
        kind: { type: "original" },
        volume_db: 0,
        muted: false,
        solo: false,
        effects: cadeiaVazia(),
        clips: [{ id: `${id}-c1`, source: `${id}-audio`, source_in_ms: 0, start_ms: 0, duration_ms: duracao, gain_db: 0 }],
      },
    ],
    characters: [],
    lines: [],
    takes: [],
    active_takes: {},
  };
}

interface Documento {
  pasta: string;
  projeto: Projeto;
  desfazer: Projeto[];
  refazer: Projeto[];
  alterado: boolean;
  classificacao: string | null;
  atualizado: number;
  capa?: string | null;
}

interface Sessao {
  view: SessionView;
  modo: ModoSessao;
  excluidos: Set<string>;
  terminou: Set<string>;
  regravacoes: number;
  resultado: ResultadoCena | null;
}

interface GravacaoAtiva {
  participante: string;
  fala: Fala;
  inicio: number;
  timers: ReturnType<typeof setTimeout>[];
  gravando: boolean;
}

/** Cria um núcleo simulado novo (cada teste usa o seu). */
export function criarNucleoSimulado(opcoes: OpcoesSimulado = {}): Nucleo {
  const escala = opcoes.escalaTempo ?? 1;
  const depois = (ms: number, f: () => void) => setTimeout(f, Math.max(0, ms * escala));
  let contador = 0;
  const novoId = (prefixo: string) => `${prefixo}-${++contador}`;
  const pastaCenas = { atual: PASTA_BASE, padrao: PASTA_BASE, anteriores: [] as string[] };

  let aparencia: unknown = null;

  // ---- canais de evento
  const canal = {
    relogio: new Canal<Relogio>(),
    nivel: new Canal<NivelEntrada>(),
    gravacao: new Canal<EstadoGravacao>(),
    sessao: new Canal<SessionView>(),
    projeto: new Canal<ProjetoAberto>(),
    exportacao: new Canal<ProgressoExportacao>(),
    dispositivos: new Canal<Dispositivos>(),
  };

  // ---- documentos
  const documentos = new Map<string, Documento>();
  const registrar = (projeto: Projeto, classificacao: string | null, atualizado: number) => {
    const pasta = `${PASTA_BASE}/${projeto.name}`;
    documentos.set(pasta, { pasta, projeto, desfazer: [], refazer: [], alterado: false, classificacao, atualizado });
    return pasta;
  };
  if (!opcoes.semRecentes) {
    registrar(demoPonte(), "A", Date.now() - 3_600_000);
    registrar(projetoImportado("trailer-espacial", "trailer-espacial", 42_000), null, Date.now() - 86_400_000);
  }
  let atual: Documento | null = null;

  const aberto = (d: Documento): ProjetoAberto => ({
    pasta: d.pasta,
    projeto: clonar(d.projeto),
    pode_desfazer: d.desfazer.length > 0,
    pode_refazer: d.refazer.length > 0,
    alterado: d.alterado,
  });
  const exigirAberto = (): Documento => {
    if (!atual) throw "Nenhum projeto aberto.";
    return atual;
  };

  // ---- relógio (o mestre real é o motor de áudio no Rust)
  const relogio = { posicao: 0, tocando: false, base: 0, inicioReal: 0, ate: null as number | null };
  let tique: ReturnType<typeof setInterval> | null = null;
  const duracaoAtual = () => atual?.projeto.duration_ms ?? 0;
  const emitirRelogio = () => canal.relogio.emitir({ posicao_ms: Math.round(relogio.posicao), tocando: relogio.tocando });
  const pararTique = () => {
    if (tique) clearInterval(tique);
    tique = null;
  };
  const avancar = () => {
    if (!relogio.tocando) return;
    const agora = performance.now();
    relogio.posicao = relogio.base + (agora - relogio.inicioReal) / escala;
    const limite = relogio.ate ?? duracaoAtual();
    if (relogio.posicao >= limite) {
      relogio.posicao = limite;
      relogio.tocando = false;
      pararTique();
    }
    emitirRelogio();
  };
  const tocar = (de: number, ate: number | null) => {
    relogio.base = Math.max(0, Math.min(de, duracaoAtual()));
    relogio.posicao = relogio.base;
    relogio.inicioReal = performance.now();
    relogio.ate = ate;
    relogio.tocando = true;
    pararTique();
    tique = setInterval(avancar, 33);
    emitirRelogio();
  };
  const pausar = () => {
    avancar();
    relogio.tocando = false;
    pararTique();
    emitirRelogio();
  };

  // ---- dispositivos
  const dispositivos: Dispositivos = {
    entradas: [
      { id: "mic-usb-1", nome: "Microfone USB 1 (simulado)", padrao: true },
      { id: "mic-usb-2", nome: "Microfone USB 2 (simulado)", padrao: false },
      { id: "mic-notebook", nome: "Microfone do notebook (simulado)", padrao: false },
    ],
    saidas: [
      { id: "fone", nome: "Fone de ouvido (simulado)", padrao: true },
      { id: "caixas", nome: "Caixas de som (simulado)", padrao: false },
    ],
  };
  const entradaPorParticipante = new Map<string, string>();

  // ---- perfis
  const perfis: Perfil[] = [
    {
      id: "perfil-1",
      nome: "Dublador 0427",
      avatar: null,
      avatar_original: null,
      nivel: 3,
      xp: 1240,
      xp_nivel_atual: 1000,
      xp_proximo_nivel: 1500,
      medalhas: [],
      historico: [{ projeto: "demo-ponte", nota: 84, classificacao: "A", em_ms: Date.now() - 3_600_000 }],
    },
  ];
  let perfilAtual = perfis[0]!;

  // ---- sessão
  let sessao: Sessao | null = null;
  let lan: InfoSalaLan | null = null;
  const emitirSessao = () => {
    if (sessao) canal.sessao.emitir(clonar(sessao.view));
  };
  const mudarEstado = (s: SessionState) => {
    if (!sessao) return;
    sessao.view.state = s;
    if (s === "review" && sessao.modo === "lan_host") {
      // sala na rede: a dublagem final "chega" a todos; a estreia espera o anfitrião
      sessao.view.final_ready = sessao.view.participants.map((p) => p.id);
      const simulados = sessao.view.participants.filter((p) => p.id.endsWith("-simulado"));
      const id = sessao.view.session_id;
      depois(1200, () => {
        if (!sessao || sessao.view.session_id !== id || sessao.view.state !== "review") return;
        for (const p of simulados) if (!sessao.view.ready_to_watch.includes(p.id)) sessao.view.ready_to_watch.push(p.id);
        emitirSessao();
      });
      return;
    }
    if (s === "review" && sessao.view.premiere_plays === 0) {
      sessao.view.premiere_plays = 1; // estreia para todos (o núcleo real faz o mesmo)
      const simulados = sessao.view.participants.filter((p) => p.id.endsWith("-simulado"));
      if (simulados.length) {
        const id = sessao.view.session_id;
        depois(1500, () => {
          if (!sessao || sessao.view.session_id !== id || sessao.view.state !== "review") return;
          for (const p of simulados) if (!sessao.view.ready_for_results.includes(p.id)) sessao.view.ready_for_results.push(p.id);
          if (sessao.view.participants.every((p) => sessao!.view.ready_for_results.includes(p.id))) sessao.view.state = "results";
          emitirSessao();
        });
      }
    }
  };

  // ---- nível de entrada: ruído baixo; voz enquanto grava
  let gravacao: GravacaoAtiva | null = null;
  let nivelTimer: ReturnType<typeof setInterval> | null = null;
  const aleatorio = semente("nivel");
  const ligarNivel = () => {
    if (nivelTimer) return;
    nivelTimer = setInterval(() => {
      if (canal.nivel.tamanho === 0) {
        if (nivelTimer) clearInterval(nivelTimer);
        nivelTimer = null;
        return;
      }
      const ps = sessao?.view.participants.map((p) => p.id) ?? [perfilAtual.id];
      for (const p of ps) {
        const voz = gravacao?.gravando && gravacao.participante === p;
        const rms = voz ? -28 + aleatorio() * 22 : -62 + aleatorio() * 10;
        canal.nivel.emitir({ participante: p, rms_db: rms, pico_db: Math.min(0, rms + 6 + aleatorio() * 4) });
      }
    }, 50);
  };

  // ---- edição
  const camadaDe = (p: Projeto, id: string) => {
    const c = p.layers.find((l) => l.id === id);
    if (!c) throw `A camada «${id}» não existe.`;
    return c;
  };
  const clipeDe = (c: Camada, id: string) => {
    const k = c.clips.find((x) => x.id === id);
    if (!k) throw `O clipe «${id}» não existe na camada «${c.name}».`;
    return k;
  };
  const takeDe = (p: Projeto, id: string) => {
    const t = p.takes.find((x) => x.id === id);
    if (!t) throw `O take «${id}» não existe.`;
    return t;
  };
  const fonteDe = (p: Projeto, id: string): FonteDeMidia | undefined => p.sources.find((s) => s.id === id);
  const validarFala = (p: Projeto, inicio: number, fim: number) => {
    if (fim <= inicio) throw "A fala precisa terminar depois de começar.";
    if (inicio < 0) throw "A fala não pode começar antes de 00:00.";
    if (fim > p.duration_ms) {
      const s = Math.floor(p.duration_ms / 1000);
      throw `A fala termina depois do fim do vídeo (limite: ${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}).`;
    }
  };

  const sobrepoe = (c: Camada, k: Clipe) =>
    c.clips.some((o) => o.id !== k.id && k.start_ms < o.start_ms + o.duration_ms && o.start_ms < k.start_ms + k.duration_ms);

  /** Revisão simulada do conteúdo da cena (no Rust: FNV-1a do JSON do conteúdo). */
  const revisao = (p: Projeto) => {
    const texto = JSON.stringify([p.duration_ms, p.sources, p.layers, p.characters, p.lines]);
    let h = 2166136261;
    for (let i = 0; i < texto.length; i++) h = Math.imul(h ^ texto.charCodeAt(i), 16777619);
    return (h >>> 0).toString(16).padStart(8, "0");
  };
  const roteiroDe = (p: Projeto) => ({
    scene: p.id,
    version: revisao(p),
    name: p.name,
    duration_ms: p.duration_ms,
    characters: clonar(p.characters),
    lines: clonar(p.lines),
  });

  const aplicar = (p: Projeto, e: Edicao) => {
    switch (e.type) {
      case "split_clip": {
        const c = camadaDe(p, e.layer);
        const k = clipeDe(c, e.clip);
        if (e.at_ms <= k.start_ms || e.at_ms >= k.start_ms + k.duration_ms)
          throw "O ponto de divisão precisa estar dentro do clipe.";
        const esquerda = e.at_ms - k.start_ms;
        const novo: Clipe = {
          ...k,
          line: k.line ?? null,
          id: novoId("clipe"),
          source_in_ms: k.source_in_ms + esquerda,
          start_ms: e.at_ms,
          duration_ms: k.duration_ms - esquerda,
        };
        k.duration_ms = esquerda;
        c.clips.splice(c.clips.indexOf(k) + 1, 0, novo);
        return;
      }
      case "delete_clip": {
        const c = camadaDe(p, e.layer);
        clipeDe(c, e.clip);
        c.clips = c.clips.filter((k) => k.id !== e.clip);
        return;
      }
      case "move_clip": {
        const de = camadaDe(p, e.layer);
        const para = camadaDe(p, e.to_layer);
        const k = clipeDe(de, e.clip);
        de.clips = de.clips.filter((x) => x.id !== e.clip);
        k.start_ms = Math.max(0, Math.min(e.start_ms, p.duration_ms - k.duration_ms));
        if (sobrepoe(para, k)) throw `O clipe ficaria por cima de outro na camada «${para.name}». Escolha um espaço livre.`;
        para.clips.push(k);
        para.clips.sort((a, b) => a.start_ms - b.start_ms);
        return;
      }
      case "trim_clip": {
        const c = camadaDe(p, e.layer);
        const k = clipeDe(c, e.clip);
        const fonte = fonteDe(p, k.source);
        if (e.duration_ms <= 0) throw "O clipe precisa ter duração maior que zero.";
        if (e.source_in_ms < 0) throw "Não há áudio antes do início do arquivo.";
        if (fonte && e.source_in_ms + e.duration_ms > fonte.duration_ms) throw "Não há áudio depois do fim do arquivo.";
        if (e.start_ms < 0) throw "O clipe não pode começar antes de 00:00.";
        k.source_in_ms = e.source_in_ms;
        k.start_ms = e.start_ms;
        k.duration_ms = e.duration_ms;
        return;
      }
      case "set_clip_gain":
        clipeDe(camadaDe(p, e.layer), e.clip).gain_db = e.gain_db;
        return;
      case "add_layer":
        p.layers.push({
          id: novoId("camada"),
          name: e.name,
          kind: e.kind,
          volume_db: 0,
          muted: false,
          solo: false,
          effects: cadeiaVazia(),
          clips: [],
        });
        return;
      case "delete_layer":
        camadaDe(p, e.layer);
        p.layers = p.layers.filter((l) => l.id !== e.layer);
        return;
      case "rename_layer":
        camadaDe(p, e.layer).name = e.name;
        return;
      case "set_layer_kind":
        camadaDe(p, e.layer).kind = e.kind;
        return;
      case "set_layer_volume":
        camadaDe(p, e.layer).volume_db = e.volume_db;
        return;
      case "set_layer_mute":
        camadaDe(p, e.layer).muted = e.muted;
        return;
      case "set_layer_solo":
        camadaDe(p, e.layer).solo = e.solo;
        return;
      case "set_layer_effects":
        camadaDe(p, e.layer).effects = e.effects;
        return;
      case "add_character": {
        const nome = e.name.trim();
        if (!nome) throw "O personagem precisa de um nome.";
        if (p.characters.some((c) => c.name.toLowerCase() === nome.toLowerCase()))
          throw `Já existe um personagem chamado «${nome}».`;
        const base =
          nome
            .normalize("NFD")
            .replace(/[̀-ͯ]/g, "")
            .toLowerCase()
            .replace(/[^a-z0-9]+/g, "-")
            .replace(/^-|-$/g, "") || "personagem";
        let id = base;
        let n = 2;
        while (p.characters.some((c) => c.id === id)) id = `${base}-${n++}`;
        p.characters.push({ id, name: nome });
        return;
      }
      case "rename_character": {
        const c = p.characters.find((x) => x.id === e.character);
        if (!c) throw "Personagem não encontrado.";
        if (!e.name.trim()) throw "O nome não pode ficar vazio.";
        for (const l of p.layers)
          if (l.kind.type === "character" && l.kind.character === c.id && l.name === c.name) l.name = e.name.trim();
        c.name = e.name.trim();
        return;
      }
      case "delete_character": {
        const c = p.characters.find((x) => x.id === e.character);
        if (!c) throw "Personagem não encontrado.";
        const falas = new Set(p.lines.filter((l) => l.character === c.id).map((l) => l.id));
        p.lines = p.lines.filter((l) => !falas.has(l.id));
        p.takes = p.takes.filter((t) => !falas.has(t.line));
        for (const k of Object.keys(p.active_takes)) if (falas.has(k)) delete p.active_takes[k];
        for (const l of p.layers)
          if (l.kind.type === "character" && l.kind.character === c.id) {
            l.kind = { type: "original" };
            l.name = `Áudio · ${c.name}`;
            for (const k of l.clips) k.line = null;
          }
        p.layers = p.layers.filter((l) => !(l.name === `Áudio · ${c.name}` && l.clips.length === 0));
        p.characters = p.characters.filter((x) => x.id !== c.id);
        return;
      }
      case "rename_project":
        if (!e.name.trim()) throw "O nome não pode ficar vazio.";
        p.name = e.name.trim();
        return;
      case "split_line": {
        const l = p.lines.find((x) => x.id === e.line);
        if (!l) throw "Fala não encontrada.";
        if (e.at_ms <= l.start_ms || e.at_ms >= l.end_ms) throw "O ponto de divisão precisa estar dentro da fala.";
        p.takes = p.takes.filter((t) => t.line !== l.id);
        delete p.active_takes[l.id];
        p.lines.push({ id: novoId("fala"), character: l.character, start_ms: e.at_ms, end_ms: l.end_ms, text: "" });
        l.end_ms = e.at_ms;
        p.lines.sort((a, b) => a.start_ms - b.start_ms);
        return;
      }
      case "add_layer_from_source": {
        const f = p.sources.find((x) => x.id === e.source);
        if (!f) throw `O arquivo de áudio «${e.source}» não está no projeto.`;
        p.layers.push({
          id: novoId("camada"),
          name: e.name,
          kind: { type: "background" },
          volume_db: 0,
          muted: false,
          solo: false,
          effects: cadeiaVazia(),
          clips: [{ id: novoId("clipe"), source: f.id, source_in_ms: 0, start_ms: 0, duration_ms: Math.min(f.duration_ms, p.duration_ms), gain_db: 0, line: null }],
        });
        return;
      }
      case "delete_source": {
        if (!p.sources.some((x) => x.id === e.source)) throw `O arquivo de áudio «${e.source}» não está no projeto.`;
        if (p.takes.some((t) => t.source === e.source)) throw "Este arquivo é usado por takes gravados e não pode ser excluído.";
        p.layers = p.layers.filter((l) => {
          const tinha = l.clips.length > 0;
          l.clips = l.clips.filter((k) => k.source !== e.source);
          return !(tinha && l.clips.length === 0);
        });
        p.sources = p.sources.filter((x) => x.id !== e.source);
        return;
      }
      case "add_line":
        if (!p.characters.some((c) => c.id === e.character)) throw "Escolha um personagem para a fala.";
        validarFala(p, e.start_ms, e.end_ms);
        p.lines.push({ id: novoId("fala"), character: e.character, start_ms: e.start_ms, end_ms: e.end_ms, text: e.text });
        p.lines.sort((a, b) => a.start_ms - b.start_ms);
        return;
      case "update_line": {
        const l = p.lines.find((x) => x.id === e.line);
        if (!l) throw "Fala não encontrada.";
        validarFala(p, e.start_ms, e.end_ms);
        Object.assign(l, { character: e.character, start_ms: e.start_ms, end_ms: e.end_ms, text: e.text });
        p.lines.sort((a, b) => a.start_ms - b.start_ms);
        return;
      }
      case "delete_line":
        p.takes = p.takes.filter((t) => t.line !== e.line);
        delete p.active_takes[e.line];
        if (p.line_effects) delete p.line_effects[e.line];
        p.lines = p.lines.filter((l) => l.id !== e.line);
        for (const c of p.layers) for (const k of c.clips) if (k.line === e.line) k.line = null;
        return;
      case "move_take": {
        const t = takeDe(p, e.take);
        t.start_ms = Math.max(0, Math.min(e.start_ms, p.duration_ms - t.duration_ms));
        return;
      }
      case "trim_take": {
        const t = takeDe(p, e.take);
        if (e.duration_ms <= 0) throw "O take precisa ter duração maior que zero.";
        t.trim_in_ms = Math.max(0, e.trim_in_ms);
        t.duration_ms = e.duration_ms;
        return;
      }
      case "set_take_gain":
        takeDe(p, e.take).gain_db = e.gain_db;
        return;
      case "set_take_effects":
        takeDe(p, e.take).effects = e.effects;
        return;
      case "set_character_effects": {
        if (!p.characters.some((c) => c.id === e.character)) throw "Personagem não encontrado.";
        const m = { ...(p.character_effects ?? {}) };
        if (e.effects.efeitos.length > 0) m[e.character] = e.effects;
        else delete m[e.character];
        p.character_effects = m;
        return;
      }
      case "set_line_effects": {
        if (!p.lines.some((l) => l.id === e.line)) throw "Fala não encontrada.";
        const m = { ...(p.line_effects ?? {}) };
        if (e.effects.efeitos.length > 0) m[e.line] = e.effects;
        else delete m[e.line];
        p.line_effects = m;
        return;
      }
      case "set_active_take":
        takeDe(p, e.take);
        p.active_takes[e.line] = e.take;
        return;
    }
  };

  // ---- gravação e nota simulada
  const notaSimulada = (fala: Fala, tentativa: number): NotaTake => {
    const r = semente(`${fala.id}-${tentativa}`);
    const sync = Math.round(62 + r() * 37);
    const coverage = Math.round(70 + r() * 30);
    const technical = Math.round(65 + r() * 34);
    const total = Math.round(sync * 0.5 + coverage * 0.3 + technical * 0.2);
    const atraso = Math.round((r() - 0.5) * 800) / 1000; // -0,4 a +0,4 s
    const abs = Math.abs(atraso).toLocaleString("pt-BR", { maximumFractionDigits: 1 });
    const hint =
      Math.abs(atraso) < 0.1
        ? "Entrada no tempo. Mantenha esse ritmo."
        : atraso > 0
          ? `Entrada ${abs} s atrasada.`
          : `Entrada ${abs} s adiantada.`;
    return { total, rules_version: 1, components: { sync, coverage, technical }, hint };
  };
  const pendentes = new Map<string, TakeGravado>();
  const tentativas = new Map<string, number>();
  const concluirGravacao = (g: GravacaoAtiva) => {
    g.timers.forEach(clearTimeout);
    gravacao = null;
    pausar();
    const d = atual;
    if (!d) return null;
    const n = (tentativas.get(g.fala.id) ?? 0) + 1;
    tentativas.set(g.fala.id, n);
    if (n > 1 && sessao) sessao.regravacoes++;
    const fonteId = novoId("take-audio");
    // o microfone só grava a janela da fala (pré-roll e pós-roll tocam sem gravar)
    const duracao = g.fala.end_ms - g.fala.start_ms;
    const nota = notaSimulada(g.fala, n);
    const take: Take = {
      id: novoId("take"),
      line: g.fala.id,
      participant: g.participante,
      source: fonteId,
      start_ms: g.fala.start_ms,
      trim_in_ms: 0,
      duration_ms: duracao,
      gain_db: 0,
      effects: cadeiaVazia(),
      score: nota,
    };
    d.projeto.sources.push({ id: fonteId, file: `takes/${take.id}.wav`, duration_ms: duracao, sample_rate: 48_000, channels: 1 });
    d.projeto.takes.push(take);
    d.projeto.active_takes[g.fala.id] = take.id;
    d.alterado = true;
    const gravado: TakeGravado = { take: clonar(take), nota };
    pendentes.set(g.participante, gravado);
    canal.gravacao.emitir({ participante: g.participante, fala: g.fala.id, fase: "concluida", contagem: null, mensagem: null });
    canal.projeto.emitir(aberto(d));
    return gravado;
  };

  // ---- exportação
  let exportacao: { timer: ReturnType<typeof setTimeout> | null; cancelar: () => void } | null = null;

  // ---- resultado
  const calcularResultado = (s: Sessao, d: Documento): ResultadoCena => {
    const p = d.projeto;
    const falas: ResultadoFala[] = p.lines.map((l) => {
      const tid = p.active_takes[l.id] ?? null;
      const t = tid ? p.takes.find((x) => x.id === tid) : undefined;
      return {
        fala: l.id,
        personagem: l.character,
        participante: t?.participant ?? s.view.assignments[l.character] ?? null,
        take: tid,
        nota: t?.score ?? null,
      };
    });
    let soma = 0;
    let pesos = 0;
    const comp: Record<string, number[]> = { sync: [], coverage: [], technical: [] };
    p.lines.forEach((l, i) => {
      if (s.excluidos.has(l.character)) return;
      const peso = l.end_ms - l.start_ms;
      const nota = falas[i]?.nota;
      soma += (nota?.total ?? 0) * peso;
      pesos += peso;
      if (nota) for (const k of Object.keys(comp)) comp[k]!.push(nota.components[k] ?? 0);
    });
    const nota = pesos > 0 ? Math.round(soma / pesos) : 0;
    const classificacao = nota >= 90 ? "S" : nota >= 80 ? "A" : nota >= 70 ? "B" : nota >= 60 ? "C" : "D";
    const media = (v: number[]) => (v.length ? Math.round(v.reduce((a, b) => a + b, 0) / v.length) : 0);
    const componentes = Object.fromEntries(Object.entries(comp).map(([k, v]) => [k, media(v)]));
    const desafios: Desafio[] = [
      { id: "nota-80", nome: "Nota da cena 80 ou mais", concluido: nota >= 80 },
      { id: "sincronia-90", nome: "Sincronia média 90 ou mais", concluido: (componentes.sync ?? 0) >= 90 },
      { id: "sem-regravar", nome: "Nenhuma fala regravada", concluido: s.regravacoes === 0 },
    ];
    const xp = Math.round(nota * 1.5) + desafios.filter((x) => x.concluido).length * 40;
    perfilAtual.xp += xp;
    while (perfilAtual.xp >= perfilAtual.xp_proximo_nivel) {
      perfilAtual.nivel += 1;
      perfilAtual.xp_nivel_atual = perfilAtual.xp_proximo_nivel;
      perfilAtual.xp_proximo_nivel += 500 + perfilAtual.nivel * 100;
    }
    perfilAtual.historico.unshift({ projeto: p.name, nota, classificacao, em_ms: Date.now() });
    d.classificacao = classificacao;
    return { nota, classificacao, componentes, falas, xp_ganho: xp, desafios, regras_versao: 1 };
  };

  // ---- comandos de sessão (imitação simples do host de dubsim-session)
  const comandoSessao = (participante: string, c: ComandoSessao): SessionView => {
    const s = sessao;
    if (!s) throw "Nenhuma sessão em andamento.";
    const v = s.view;
    if (c.type === "join") {
      // jogador local a mais no mesmo PC (ou amigo pela rede) entra na sala
      if (["consolidation", "closed"].includes(v.state)) throw "A sala não aceita novos jogadores agora.";
      if (v.participants.some((p) => p.id === participante)) throw `«${participante}» já está na sala.`;
      v.participants.push({ id: participante, name: String(c.name ?? participante) });
      emitirSessao();
      return clonar(v);
    }
    const espectador = v.spectators.find((p) => p.id === participante);
    if (espectador) {
      // espectador: só volta a dublar (no lobby) ou sai
      if (c.type === "leave") v.spectators = v.spectators.filter((p) => p.id !== participante);
      else if (c.type === "set_role" && c.spectator === false) {
        if (!["lobby", "character_selection", "results"].includes(v.state)) throw "Só dá para trocar no lobby.";
        v.spectators = v.spectators.filter((p) => p.id !== participante);
        v.participants.push(espectador);
        v.scene_status[participante] = { ready: true, progress: 100 }; // a cena simulada já está aqui
      } else if (c.type !== "set_role") throw "Espectadores só assistem.";
      emitirSessao();
      return clonar(v);
    }
    if (!v.participants.some((p) => p.id === participante)) throw `«${participante}» não é participante desta sessão.`;
    const ehHost = participante === v.host;
    const so = (...estados: SessionState[]) => {
      if (!estados.includes(v.state)) throw `Não é possível fazer isso com a sessão no estado «${v.state}».`;
    };
    const exigirHost = () => {
      if (!ehHost) throw "Só o anfitrião pode fazer isso.";
    };
    const personagem = String(c.character ?? "");
    const nomeDe = (id: string) => atual?.projeto.characters.find((x) => x.id === id)?.name ?? id;
    const nomeParticipante = (id: string) => v.participants.find((p) => p.id === id)?.name ?? id;
    switch (c.type) {
      case "start_character_selection":
        exigirHost();
        so("lobby");
        mudarEstado("character_selection");
        break;
      case "claim_character":
      case "assign_character": {
        so("character_selection", "recording");
        const alvo = c.type === "assign_character" ? String(c.participant ?? "") : participante;
        if (c.type === "assign_character") exigirHost();
        if (s.excluidos.has(personagem)) throw `O personagem «${nomeDe(personagem)}» está fora da sessão.`;
        const dono = v.assignments[personagem];
        if (dono && dono !== alvo) throw `O personagem «${nomeDe(personagem)}» é de «${nomeParticipante(dono)}».`;
        v.assignments[personagem] = alvo;
        break;
      }
      case "release_character": {
        so("character_selection", "recording");
        const dono = v.assignments[personagem];
        if (!dono) throw `O personagem «${nomeDe(personagem)}» já está livre.`;
        if (dono !== participante && !ehHost) throw "Só o dono ou o anfitrião pode liberar este personagem.";
        delete v.assignments[personagem];
        break;
      }
      case "exclude_character":
        exigirHost();
        so("character_selection", "recording");
        if (v.assignments[personagem]) throw `O personagem «${nomeDe(personagem)}» tem dono; libere-o antes.`;
        s.excluidos.add(personagem);
        break;
      case "include_character":
        exigirHost();
        so("character_selection", "recording");
        if (!s.excluidos.has(personagem)) throw `O personagem «${nomeDe(personagem)}» não está fora da sessão.`;
        s.excluidos.delete(personagem);
        break;
      case "start_recording": {
        exigirHost();
        so("character_selection");
        const faltam = (atual?.projeto.characters ?? []).filter((x) => !v.assignments[x.id] && !s.excluidos.has(x.id));
        if (faltam.length)
          throw `A gravação não pode começar: falta atribuir ${faltam.map((x) => `«${x.name}»`).join(", ")} ou marcar como fora da sessão.`;
        if (Object.keys(v.assignments).length === 0) throw "A gravação não pode começar: nenhum personagem foi atribuído.";
        const dubla = (id: string) => Object.values(v.assignments).includes(id);
        const semCena = v.participants.filter((p) => dubla(p.id) && v.scene_status[p.id] && !v.scene_status[p.id]!.ready);
        if (semCena.length) throw `A gravação não pode começar: falta baixar a cena (${semCena.map((p) => p.name).join(", ")}).`;
        mudarEstado("recording");
        break;
      }
      case "finish_recording":
        so("recording");
        s.terminou.add(participante);
        // participantes simulados terminam junto
        for (const p of v.participants) if (p.id.endsWith("-simulado")) s.terminou.add(p.id);
        v.finished = [...s.terminou];
        // só quem dubla (tem personagem) precisa terminar
        if (v.participants.filter((p) => Object.values(v.assignments).includes(p.id)).every((p) => s.terminou.has(p.id)))
          mudarEstado("review");
        break;
      case "end_recording":
        exigirHost();
        so("recording");
        mudarEstado("review");
        break;
      case "conclude_review":
        exigirHost();
        so("review");
        mudarEstado("results");
        break;
      case "scene_status":
        v.scene_status[participante] = { ready: !!c.ready, progress: c.ready ? 100 : Math.min(99, Number(c.progress ?? 0)) };
        break;
      case "change_scene": {
        exigirHost();
        so("lobby", "character_selection", "results");
        const script = c.script as SessionView["script"];
        const prontos = (c.ready as string[] | undefined) ?? [];
        v.script = script;
        v.scene = script.scene;
        v.assignments = {};
        v.excluded = [];
        v.finished = [];
        v.takes = [];
        v.consolidation = null;
        v.premiere_plays = 0;
        v.ready_for_results = [];
        v.final_ready = [];
        v.final_progress = {};
        v.ready_to_watch = [];
        v.suggestions = v.suggestions.filter((x) => !(x.scene === script.scene && x.version === script.version));
        for (const p of v.participants) {
          const tem = p.id === v.host || prontos.includes(p.id) || p.id.endsWith("-simulado");
          v.scene_status[p.id] = { ready: tem, progress: tem ? 100 : 0 };
        }
        v.state = "character_selection";
        break;
      }
      case "set_role": {
        if (c.spectator !== true) break;
        so("lobby", "character_selection", "results");
        if (ehHost) throw "Quem hospeda a sala dubla; para só assistir, fique sem personagem.";
        const eu = v.participants.find((p) => p.id === participante)!;
        v.participants = v.participants.filter((p) => p.id !== participante);
        for (const [k, dono] of Object.entries(v.assignments)) if (dono === participante) delete v.assignments[k];
        delete v.scene_status[participante];
        v.spectators = [...v.spectators, eu];
        break;
      }
      case "new_round":
        exigirHost();
        so("results");
        v.assignments = {};
        v.excluded = [];
        v.finished = [];
        v.takes = [];
        v.consolidation = null;
        v.premiere_plays = 0;
        v.ready_for_results = [];
        v.final_ready = [];
        v.final_progress = {};
        v.ready_to_watch = [];
        s.terminou.clear();
        v.state = "character_selection";
        break;
      case "suggest_scene": {
        so("lobby", "character_selection", "results");
        const ind = {
          by: participante,
          scene: String(c.scene),
          version: String(c.version),
          name: String(c.name),
          duration_ms: Number(c.duration_ms),
          characters: Number(c.characters),
          lines: Number(c.lines),
        };
        v.suggestions = [...v.suggestions.filter((x) => !(x.scene === ind.scene && x.version === ind.version)), ind];
        break;
      }
      case "play_premiere": {
        so("review", "results");
        v.premiere_plays += 1;
        // sala na rede: os amigos simulados pedem a nota depois de assistir
        const simulados = v.participants.filter((p) => p.id.endsWith("-simulado"));
        if (s.modo === "lan_host" && v.state === "review" && simulados.length) {
          const id = v.session_id;
          depois(1500, () => {
            if (!sessao || sessao.view.session_id !== id || sessao.view.state !== "review") return;
            for (const p of simulados) if (!sessao.view.ready_for_results.includes(p.id)) sessao.view.ready_for_results.push(p.id);
            if (sessao.view.participants.every((p) => sessao!.view.ready_for_results.includes(p.id))) sessao.view.state = "results";
            emitirSessao();
          });
        }
        break;
      }
      case "ready_for_results":
        so("review");
        if (v.ready_for_results.includes(participante)) throw "Você já pediu para ver o resultado.";
        v.ready_for_results.push(participante);
        if (v.participants.filter((p) => !v.offline.includes(p.id)).every((p) => v.ready_for_results.includes(p.id)))
          mudarEstado("results");
        break;
      case "ready_to_watch":
        so("review");
        if (!v.ready_to_watch.includes(participante)) v.ready_to_watch.push(participante);
        // anfitrião simulado: começa a estreia quando todos estiverem prontos
        if (v.host.endsWith("-simulado") && v.participants.every((p) => v.ready_to_watch.includes(p.id)))
          depois(800, () => {
            if (!sessao || sessao.view.state !== "review") return;
            sessao.view.premiere_plays += 1;
            emitirSessao();
          });
        break;
      case "mark_final_ready":
        exigirHost();
        so("review");
        if (!v.final_ready.includes(String(c.participant))) v.final_ready.push(String(c.participant));
        break;
      case "set_presence": {
        exigirHost();
        const alvo = String(c.participant);
        v.offline = c.online ? v.offline.filter((x) => x !== alvo) : [...new Set([...v.offline, alvo])];
        break;
      }
      case "set_avatar": {
        const eu = v.participants.find((p) => p.id === participante);
        if (eu) eu.avatar = (c.avatar as string | null | undefined) ?? null;
        break;
      }
      case "close":
        exigirHost();
        mudarEstado("closed");
        break;
      case "leave":
        v.participants = v.participants.filter((p) => p.id !== participante);
        for (const [k, dono] of Object.entries(v.assignments)) if (dono === participante) delete v.assignments[k];
        break;
      case "kick": {
        exigirHost();
        const alvo = String(c.target ?? "");
        v.participants = v.participants.filter((p) => p.id !== alvo);
        for (const [k, dono] of Object.entries(v.assignments)) if (dono === alvo) delete v.assignments[k];
        break;
      }
      default:
        throw `Comando de sessão desconhecido: «${c.type}».`;
    }
    emitirSessao();
    // LAN simulada: o anfitrião fictício começa a gravação pouco depois de o convidado escolher.
    if (s.modo === "lan_host" && v.host === "anfitriao-simulado" && c.type === "claim_character") {
      depois(1500, () => {
        if (!sessao || sessao.view.state !== "character_selection") return;
        for (const ch of atual?.projeto.characters ?? []) if (!sessao.view.assignments[ch.id]) sessao.excluidos.add(ch.id);
        mudarEstado("recording");
        emitirSessao();
      });
    }
    return clonar(v);
  };

  /** Pacotes .dub "exportados" (só para conferência nos testes). */
  const pacotesExportados: { destino: string; incluirGravacoes: boolean }[] = [];
  (globalThis as { __pacotesSimulados?: typeof pacotesExportados }).__pacotesSimulados = pacotesExportados;

  /** Espectador simulado: a dublagem já está rolando; depois vêm a estreia e a nota. */
  function assistirSimulado(codigo: string, nome: string): SessionView {
    const pasta = `${PASTA_BASE}/demo-ponte`;
    if (!documentos.has(pasta)) registrar(demoPonte(), null, Date.now());
    atual = documentos.get(pasta)!;
    const [c1, c2] = atual.projeto.characters;
    const assignments: Record<string, string> = {};
    if (c1) assignments[c1.id] = "anfitriao-simulado";
    if (c2) assignments[c2.id] = "amigo-simulado";
    const id = novoId("sessao-simulada");
    sessao = {
      view: {
        session_id: id,
        protocol_version: 1,
        scene: atual.projeto.id,
        state: "recording",
        host: "anfitriao-simulado",
        participants: [
          { id: "anfitriao-simulado", name: "Anfitrião (simulado)" },
          { id: "amigo-simulado", name: "Amigo (simulado)" },
        ],
        spectators: [{ id: perfilAtual.id, name: nome }],
        assignments,
        max_participants: 4,
        excluded: [],
        finished: [],
        takes: [],
        consolidation: null,
        applied_events: 1,
        premiere_plays: 0,
        ready_for_results: [],
        script: roteiroDe(atual.projeto),
        scene_status: {},
        suggestions: [],
        offline: [],
        final_ready: [],
          final_progress: {},
        ready_to_watch: [],
      },
      modo: "lan_host",
      excluidos: new Set(),
      terminou: new Set(),
      regravacoes: 0,
      resultado: null,
    };
    lan = { codigo, endereco: "192.0.2.10", enderecos: ["192.0.2.10"], porta: 47_820, eu: perfilAtual.id };
    const vivo = () => sessao?.view.session_id === id;
    depois(1500, () => {
      if (!vivo()) return;
      sessao!.view.finished = ["amigo-simulado"];
      emitirSessao();
    });
    depois(3000, () => {
      if (!vivo()) return;
      sessao!.view.finished = ["anfitriao-simulado", "amigo-simulado"];
      mudarEstado("review");
      emitirSessao();
      canal.projeto.emitir(aberto(atual!));
    });
    return clonar(sessao.view);
  }

  const nucleo: Nucleo = {
    // ---- projeto e editor
    async importarMp4(caminho) {
      const nomeArquivo = caminho.split(/[\\/]/).pop() ?? "video.mp4";
      if (!/\.mp4$/i.test(nomeArquivo)) throw "O arquivo não pôde ser lido: escolha um vídeo MP4.";
      let nome = nomeArquivo.replace(/\.mp4$/i, "");
      let n = 2;
      while (documentos.has(`${PASTA_BASE}/${nome}`)) nome = `${nomeArquivo.replace(/\.mp4$/i, "")}-${n++}`;
      const pasta = registrar(projetoImportado(novoId("projeto"), nome, 42_000), null, Date.now());
      atual = documentos.get(pasta)!;
      atual.alterado = true;
      relogio.posicao = 0;
      return aberto(atual);
    },
    async abrirProjeto(pasta) {
      const d = documentos.get(pasta);
      if (!d) throw `Não foi possível abrir o projeto em «${pasta}».`;
      atual = d;
      relogio.posicao = 0;
      relogio.tocando = false;
      pararTique();
      return aberto(d);
    },
    async salvarProjeto() {
      const d = exigirAberto();
      d.alterado = false;
      d.atualizado = Date.now();
      return aberto(d);
    },
    async projetosRecentes() {
      return [...documentos.values()]
        .sort((a, b) => b.atualizado - a.atualizado)
        .map<ProjetoResumo>((d) => ({
          pasta: d.pasta,
          nome: d.projeto.name,
          duracao_ms: d.projeto.duration_ms,
          personagens: d.projeto.characters.length,
          falas: d.projeto.lines.length,
          classificacao: d.classificacao,
          atualizado_em_ms: d.atualizado,
          cena_id: d.projeto.id,
          versao: revisao(d.projeto),
          capa: d.capa ?? null,
        }));
    },
    async biblioteca() {
      return nucleo.projetosRecentes();
    },
    async importarPacote(caminhoDub) {
      const nomeArquivo = caminhoDub.split(/[\\/]/).pop() ?? "cena.dub";
      if (!/\.dub$/i.test(nomeArquivo)) throw `O arquivo «${nomeArquivo}» não é um pacote .dub válido.`;
      const base = nomeArquivo.replace(/\.dub$/i, "");
      let nome = base;
      let n = 2;
      while (documentos.has(`${PASTA_BASE}/${nome}`)) nome = `${base} (${n++})`;
      const modelo = documentos.get(`${PASTA_BASE}/demo-ponte`) ?? [...documentos.values()][0];
      const projeto = modelo ? clonar(modelo.projeto) : projetoImportado(novoId("projeto"), nome, 42_000);
      projeto.name = nome;
      projeto.id = novoId("cena"); // outra cena (código próprio), mesmo conteúdo de exemplo
      projeto.takes = [];
      projeto.active_takes = {};
      const pasta = registrar(projeto, null, Date.now());
      atual = documentos.get(pasta)!;
      relogio.posicao = 0;
      return aberto(atual);
    },
    async removerDaBiblioteca(pasta) {
      if (!documentos.has(pasta)) throw "Essa cena não existe mais.";
      documentos.delete(pasta);
      if (atual?.pasta === pasta) atual = null;
    },
    async definirCapa(pasta, imagem) {
      const d = documentos.get(pasta);
      if (!d) throw "Essa cena não existe mais.";
      d.capa = imagem;
    },
    async renomearCena(pasta, nome) {
      const d = documentos.get(pasta);
      if (!d) throw "Essa cena não existe mais.";
      if (!nome.trim()) throw "O nome não pode ficar vazio.";
      d.projeto.name = nome.trim();
      d.atualizado = Date.now();
    },
    async importarAudio(caminho) {
      const d = exigirAberto();
      const nome = (caminho.split(/[\\/]/).pop() ?? "audio").replace(/\.[^.]+$/, "");
      const antes = clonar(d.projeto);
      const id = novoId("audio");
      const dur = 150_000;
      d.projeto.sources.push({ id, file: `midia/${id}.wav`, duration_ms: dur, sample_rate: 48_000, channels: 2 });
      d.projeto.layers.push({
        id: novoId("camada"),
        name: nome,
        kind: { type: "background" },
        volume_db: 0,
        muted: false,
        solo: false,
        effects: cadeiaVazia(),
        clips: [{ id: novoId("clipe"), source: id, source_in_ms: 0, start_ms: 0, duration_ms: Math.min(dur, d.projeto.duration_ms), gain_db: 0, line: null }],
      });
      d.desfazer.push(antes);
      d.refazer = [];
      d.alterado = true;
      return aberto(d);
    },
    async exportarPacote(destino, incluirGravacoes) {
      exigirAberto();
      pacotesExportados.push({ destino, incluirGravacoes });
    },
    async aplicarEdicao(edicao) {
      const d = exigirAberto();
      const copia = clonar(d.projeto);
      aplicar(copia, clonar(edicao));
      d.desfazer.push(d.projeto);
      if (d.desfazer.length > 100) d.desfazer.shift();
      d.refazer = [];
      d.projeto = copia;
      d.alterado = true;
      return aberto(d);
    },
    async desfazer() {
      const d = exigirAberto();
      const anterior = d.desfazer.pop();
      if (anterior) {
        d.refazer.push(d.projeto);
        d.projeto = anterior;
        d.alterado = true;
      }
      return aberto(d);
    },
    async refazer() {
      const d = exigirAberto();
      const proximo = d.refazer.pop();
      if (proximo) {
        d.desfazer.push(d.projeto);
        d.projeto = proximo;
        d.alterado = true;
      }
      return aberto(d);
    },
    async formaDeOnda(fonte, pontos) {
      const r = semente(fonte);
      const fase = r() * 6;
      return Array.from({ length: Math.max(0, pontos) }, (_, i) => {
        const envelope = Math.abs(Math.sin(i * 0.045 + fase)) * 0.7 + 0.15;
        return Math.min(1, Math.max(0.04, envelope * (0.55 + r() * 0.45)));
      });
    },
    urlDeMidia() {
      return ""; // não há arquivo de vídeo no modo simulado: a interface mostra um quadro vazio
    },

    // ---- reprodução
    async tocar(deMs, ateMs = null) {
      tocar(deMs, ateMs ?? null);
    },
    async pausar() {
      pausar();
    },
    async posicionar(ms) {
      const tocando = relogio.tocando;
      relogio.base = Math.max(0, Math.min(ms, duracaoAtual()));
      relogio.posicao = relogio.base;
      relogio.inicioReal = performance.now();
      if (!tocando) emitirRelogio();
    },
    async ouvirOriginal(falaId) {
      const f = exigirAberto().projeto.lines.find((l) => l.id === falaId);
      if (!f) throw "Fala não encontrada.";
      tocar(f.start_ms, f.end_ms);
    },
    async ouvirInstrumental(falaId) {
      const f = exigirAberto().projeto.lines.find((l) => l.id === falaId);
      if (!f) throw "Fala não encontrada.";
      tocar(f.start_ms, f.end_ms);
    },
    async ouvirTake(takeId) {
      const t = exigirAberto().projeto.takes.find((x) => x.id === takeId);
      if (!t) throw "Take não encontrado.";
      // com o pré-roll da gravação antes da voz
      tocar(Math.max(0, t.start_ms - PRE_ROLL_MS), t.start_ms + t.duration_ms);
    },

    // ---- dispositivos
    async listarDispositivos() {
      return clonar(dispositivos);
    },
    async escolherEntrada(participante, entradaId) {
      if (!dispositivos.entradas.some((d) => d.id === entradaId)) throw "Microfone não encontrado.";
      entradaPorParticipante.set(participante, entradaId);
    },
    async abrirEntrada(participante) {
      const id = entradaPorParticipante.get(participante) ?? dispositivos.entradas.find((d) => d.padrao)?.id ?? dispositivos.entradas[0]?.id ?? null;
      if (id) entradaPorParticipante.set(participante, id);
      return id;
    },
    async escolherSaida(saidaId) {
      if (!dispositivos.saidas.some((d) => d.id === saidaId)) throw "Saída de áudio não encontrada.";
    },
    async volumeSaida(volume) {
      if (!Number.isFinite(volume)) throw "Volume inválido.";
    },

    // ---- sessão
    async iniciarSessao(modo, jogadores: JogadorLocal[]) {
      const d = exigirAberto();
      const comFala = d.projeto.characters.filter((c) => d.projeto.lines.some((l) => l.character === c.id));
      if (comFala.length === 0)
        throw "A cena ainda não pode ser gravada: marque ao menos uma fala de um personagem no editor.";
      if (jogadores.length === 0) throw "A sessão precisa de ao menos um jogador.";
      // RF-DUB-12: cada rodada começa do zero
      if (d.projeto.takes.length > 0) {
        d.projeto.takes = [];
        d.projeto.active_takes = {};
        canal.projeto.emitir(aberto(d));
      }
      sessao = {
        view: {
          session_id: novoId("sessao-simulada"),
          protocol_version: 1,
          scene: d.projeto.id,
          state: "lobby",
          host: jogadores[0]!.id,
          participants: jogadores.map((j) => ({ id: j.id, name: j.nome })),
          assignments: {},
          max_participants: 4,
          excluded: [],
          finished: [],
          takes: [],
          consolidation: null,
          applied_events: 1,
          premiere_plays: 0,
          ready_for_results: [],
          script: roteiroDe(d.projeto),
          scene_status: {},
          suggestions: [],
          spectators: [],
          offline: [],
          final_ready: [],
          final_progress: {},
          ready_to_watch: [],
        },
        modo,
        excluidos: new Set(),
        terminou: new Set(),
        regravacoes: 0,
        resultado: null,
      };
      tentativas.clear();
      lan = null;
      if (modo === "lan_host") {
        lan = { codigo: "SIMULA", endereco: "192.0.2.10", enderecos: ["192.0.2.10"], porta: 47_820, eu: jogadores[0]!.id };
        const id = sessao.view.session_id;
        depois(2000, () => {
          if (!sessao || sessao.view.session_id !== id || sessao.view.state === "closed") return;
          sessao.view.participants.push({ id: "amigo-simulado", name: "Amigo na rede (simulado)" });
          emitirSessao();
        });
      }
      return clonar(sessao.view);
    },
    async entrarSalaLan(codigo, nome, espectador = false) {
      const c = codigo.trim().toUpperCase();
      if (c.length < 4) throw "Digite o código da sala (6 letras) ou o endereço do anfitrião.";
      if (espectador) return assistirSimulado(c, nome);
      const pasta = `${PASTA_BASE}/demo-ponte`;
      if (!documentos.has(pasta)) registrar(demoPonte(), null, Date.now());
      atual = documentos.get(pasta)!;
      sessao = {
        view: {
          session_id: novoId("sessao-simulada"),
          protocol_version: 1,
          scene: atual.projeto.id,
          state: "character_selection",
          host: "anfitriao-simulado",
          participants: [
            { id: "anfitriao-simulado", name: "Anfitrião (simulado)" },
            { id: perfilAtual.id, name: nome },
          ],
          assignments: {},
          max_participants: 4,
          excluded: [],
          finished: [],
          takes: [],
          consolidation: null,
          applied_events: 1,
          premiere_plays: 0,
          ready_for_results: [],
          script: roteiroDe(atual.projeto),
          // simula quem ainda não tem a cena: precisa clicar em "Baixar a cena"
          scene_status: { [perfilAtual.id]: { ready: false, progress: 0 } },
          suggestions: [],
          spectators: [],
          offline: [],
          final_ready: [],
          final_progress: {},
          ready_to_watch: [],
        },
        modo: "lan_host",
        excluidos: new Set(),
        terminou: new Set(),
        regravacoes: 0,
        resultado: null,
      };
      lan = { codigo: c, endereco: "192.0.2.10", enderecos: ["192.0.2.10"], porta: 47_820, eu: perfilAtual.id };
      canal.projeto.emitir(aberto(atual));
      return clonar(sessao.view);
    },
    async infoSalaLan() {
      return lan ? { ...lan } : null;
    },
    async sairSala() {
      sessao = null;
      lan = null;
    },
    async baixarCena() {
      const ss = sessao;
      if (!ss) throw "Sem sala.";
      const eu = perfilAtual.id;
      // download simulado: 0 → 100% em alguns passos
      let pct = 0;
      const passo = () => {
        if (!sessao || sessao !== ss) return;
        pct = Math.min(100, pct + 25);
        ss.view.scene_status[eu] = { ready: pct >= 100, progress: pct };
        emitirSessao();
        if (pct < 100) depois(400, passo);
      };
      depois(200, passo);
    },
    async indicarCena(pasta) {
      const d = documentos.get(pasta);
      if (!d || !sessao) throw "Cena não encontrada.";
      return nucleo.comandoSessao(perfilAtual.id, {
        type: "suggest_scene",
        scene: d.projeto.id,
        version: revisao(d.projeto),
        name: d.projeto.name,
        duration_ms: d.projeto.duration_ms,
        characters: d.projeto.characters.length,
        lines: d.projeto.lines.length,
      });
    },
    async trocarCena(pasta) {
      const d = documentos.get(pasta);
      if (!d || !sessao) throw "Cena não encontrada.";
      atual = d;
      canal.projeto.emitir(aberto(d));
      const locaisNaSala = sessao.view.participants.filter((p) => !p.id.endsWith("-simulado")).map((p) => p.id);
      return nucleo.comandoSessao(sessao.view.host, { type: "change_scene", script: roteiroDe(d.projeto), ready: locaisNaSala });
    },
    async usarIndicada(cena, versao) {
      const d = [...documentos.values()].find((x) => x.projeto.id === cena && revisao(x.projeto) === versao);
      if (!d) throw "Essa cena não está na sua biblioteca (o simulador não baixa do amigo).";
      return nucleo.trocarCena(d.pasta);
    },
    async firewallLiberado() {
      return null;
    },
    async liberarFirewall() {
      throw "Só é preciso no Windows.";
    },

    async comandoSessao(participante, comando) {
      return comandoSessao(participante, comando);
    },

    // ---- gravação
    async iniciarGravacao(participante, falaId) {
      const d = exigirAberto();
      const s = sessao;
      if (!s || s.view.state !== "recording") throw "A gravação ainda não começou na sessão.";
      if (gravacao) throw "Já há uma gravação em andamento.";
      const fala = d.projeto.lines.find((l) => l.id === falaId);
      if (!fala) throw "Fala não encontrada.";
      const dono = s.view.assignments[fala.character];
      if (dono !== participante) {
        const nome = d.projeto.characters.find((c) => c.id === fala.character)?.name ?? fala.character;
        throw `A fala é de «${nome}», que não é deste jogador.`;
      }
      pendentes.delete(participante);
      const g: GravacaoAtiva = { participante, fala, inicio: performance.now(), timers: [], gravando: false };
      gravacao = g;
      tocar(Math.max(0, fala.start_ms - PRE_ROLL_MS), null);
      const estado = (fase: EstadoGravacao["fase"], contagem: number | null) =>
        canal.gravacao.emitir({ participante, fala: fala.id, fase, contagem, mensagem: null });
      estado("contagem", 3);
      g.timers.push(depois(1000, () => estado("contagem", 2)));
      g.timers.push(depois(2000, () => estado("contagem", 1)));
      g.timers.push(
        depois(PRE_ROLL_MS, () => {
          g.gravando = true;
          estado("gravando", null);
        }),
      );
      g.timers.push(
        depois(PRE_ROLL_MS + (fala.end_ms - fala.start_ms) + POS_ROLL_MS, () => {
          if (gravacao === g) concluirGravacao(g);
        }),
      );
      ligarNivel();
    },
    async pararGravacao(participante) {
      if (gravacao && gravacao.participante === participante) {
        const r = concluirGravacao(gravacao);
        if (!r) throw "Nenhum projeto aberto.";
        pendentes.delete(participante);
        return r;
      }
      const p = pendentes.get(participante);
      if (p) {
        pendentes.delete(participante);
        return p;
      }
      throw "Nenhuma gravação em andamento para este jogador.";
    },
    async resultadoCena() {
      const d = exigirAberto();
      const s = sessao;
      if (!s) throw "Nenhuma sessão concluída.";
      if (!s.resultado) s.resultado = calcularResultado(s, d);
      return clonar(s.resultado);
    },

    // ---- exportação
    async exportarMp4(destino) {
      exigirAberto();
      if (exportacao) throw "Já há uma exportação em andamento.";
      return new Promise<void>((resolve, reject) => {
        let fracao = 0;
        const passo = () => {
          fracao = Math.min(1, fracao + 0.04);
          const fase = fracao >= 1 ? "concluida" : fracao < 0.5 ? "mixando" : "codificando";
          canal.exportacao.emitir({ fase, fracao, destino, mensagem: null });
          if (fase === "concluida") {
            exportacao = null;
            resolve();
            return;
          }
          if (exportacao) exportacao.timer = depois(120, passo);
        };
        exportacao = {
          timer: null,
          cancelar: () => {
            if (exportacao?.timer) clearTimeout(exportacao.timer);
            exportacao = null;
            canal.exportacao.emitir({ fase: "cancelada", fracao, destino, mensagem: "Exportação cancelada." });
            reject("Exportação cancelada.");
          },
        };
        canal.exportacao.emitir({ fase: "mixando", fracao: 0, destino, mensagem: null });
        exportacao.timer = depois(120, passo);
      });
    },
    async exportarWav(destino) {
      return nucleo.exportarMp4(destino);
    },
    async cancelarExportacao() {
      exportacao?.cancelar();
    },

    // ---- perfis
    async perfilAtual() {
      return clonar(perfilAtual);
    },
    async listarPerfis() {
      return clonar(perfis);
    },
    async criarPerfil(nome) {
      const p: Perfil = {
        id: novoId("perfil"),
        nome,
        avatar: null,
        avatar_original: null,
        nivel: 1,
        xp: 0,
        xp_nivel_atual: 0,
        xp_proximo_nivel: 500,
        medalhas: [],
        historico: [],
      };
      perfis.push(p);
      return clonar(p);
    },
    async renomearPerfil(nome) {
      const n = nome.trim();
      if (!n || n.length > 40) throw "Escreva um nome de 1 a 40 letras.";
      perfilAtual.nome = n;
      return clonar(perfilAtual);
    },
    async prepararFoto(caminho) {
      return caminho;
    },
    async definirFotoPerfil(original, recorte, quartos) {
      perfilAtual.avatar = await recortarNoNavegador(original, recorte, quartos);
      perfilAtual.avatar_original = original;
      return clonar(perfilAtual);
    },
    async lerAparencia() {
      return aparencia;
    },
    async salvarAparencia(valor) {
      aparencia = clonar(valor);
    },
    async imagemDeFundo(caminho) {
      return caminho;
    },
    urlDeArquivo(caminho) {
      return caminho; // simulado: o caminho já é uma URL (data:/blob:)
    },
    async escolherPerfil(id) {
      const p = perfis.find((x) => x.id === id);
      if (!p) throw "Perfil não encontrado.";
      perfilAtual = p;
      return clonar(p);
    },

    // ---- diálogos simulados
    async escolherArquivoMp4() {
      return "/simulado/Vídeos/minha-cena.mp4";
    },
    async escolherArquivoDub() {
      return "/simulado/Downloads/cena-dos-amigos.dub";
    },
    async escolherArquivoAudio() {
      return "/simulado/Músicas/instrumental.mp3";
    },
    async escolherImagem() {
      return null; // o navegador não tem diálogo de arquivo aqui; a tela usa <input type=file>
    },
    async escolherPastaDasCenas() {
      return "D:/Dublagens";
    },
    async pastaDasCenas() {
      return { ...pastaCenas, anteriores: [...pastaCenas.anteriores] };
    },
    async definirPastaDasCenas(pasta) {
      const nova = pasta ?? PASTA_BASE;
      if (nova !== pastaCenas.atual && pastaCenas.atual !== PASTA_BASE && !pastaCenas.anteriores.includes(pastaCenas.atual)) {
        pastaCenas.anteriores.push(pastaCenas.atual);
      }
      pastaCenas.anteriores = pastaCenas.anteriores.filter((p) => p !== nova);
      pastaCenas.atual = nova;
      return { ...pastaCenas, anteriores: [...pastaCenas.anteriores] };
    },
    async escolherPastaProjeto() {
      return `${PASTA_BASE}/demo-ponte`;
    },
    async escolherDestino(nomeSugerido, extensao) {
      return `/simulado/Vídeos/${nomeSugerido}.${extensao}`;
    },

    // ---- eventos
    aoRelogio: (f) => canal.relogio.ouvir(f),
    aoNivelEntrada: (f) => {
      const r = canal.nivel.ouvir(f);
      ligarNivel();
      return r;
    },
    aoEstadoGravacao: (f) => canal.gravacao.ouvir(f),
    aoSessao: (f) => canal.sessao.ouvir(f),
    aoProjeto: (f) => canal.projeto.ouvir(f),
    aoExportacao: (f) => canal.exportacao.ouvir(f),
    aoDispositivos: (f) => canal.dispositivos.ouvir(f),
    aoAviso: async () => () => undefined,
    async salaRecente() {
      return null;
    },
    async esquecerSalaRecente() {},
    async sairDoApp() {
      window.close();
    },
    async minimizarJanela() {},
    async alternarMaximizarJanela() {},
    async janelaMaximizada() {
      return false;
    },
    aoRedimensionarJanela: async () => () => undefined,
  };
  return nucleo;
}

/** Recorte da foto no modo simulado (navegador): canvas → PNG. Sem canvas, devolve a original. */
async function recortarNoNavegador(
  original: string,
  recorte: { x: number; y: number; w: number; h: number } | null,
  quartos: number,
): Promise<string> {
  if (!recorte || typeof document === "undefined") return original;
  try {
    const img = new Image();
    img.src = original;
    await img.decode();
    const q = ((quartos % 4) + 4) % 4;
    const girada = document.createElement("canvas");
    const deitado = q % 2 === 1;
    girada.width = deitado ? img.naturalHeight : img.naturalWidth;
    girada.height = deitado ? img.naturalWidth : img.naturalHeight;
    const g = girada.getContext("2d");
    if (!g) return original;
    g.translate(girada.width / 2, girada.height / 2);
    g.rotate((q * Math.PI) / 2);
    g.drawImage(img, -img.naturalWidth / 2, -img.naturalHeight / 2);
    const saida = document.createElement("canvas");
    saida.width = 256;
    saida.height = 256;
    saida.getContext("2d")?.drawImage(girada, recorte.x, recorte.y, recorte.w, recorte.h, 0, 0, 256, 256);
    return saida.toDataURL("image/png");
  } catch {
    return original;
  }
}
