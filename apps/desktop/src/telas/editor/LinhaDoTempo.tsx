// Linha do tempo do editor — revisão de 01/12/2026 (pedido do responsável do produto):
// - ordem: V1 vídeo → A0 áudio original → F1, F2… (uma por personagem, só marcações das
//   falas, com a onda do A0 dentro) → A1, A2… (instrumental, playback, pedaços do original);
// - clicar não abre popup: cada clique vira uma ação da ferramenta escolhida
//   (`aoAcao`: o Editor decide — selecionar, cortar, excluir, volume, efeito, editar);
// - ferramenta Fala: um clique no início, outro no fim (A0 ou F), alças para ajustar e
//   Enter para confirmar (o Editor abre "Nova fala");
// - com Selecionar, clipes e falas se movem arrastando e aparam pelas bordas;
// - cada faixa (A0, F1, F2…, A1…) pode ficar mais alta ou mais baixa arrastando a borda de
//   baixo do seu nome (13/12/2026); duplo clique volta ao padrão.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type PointerEvent as PE } from "react";
import { Draggable, InertiaPlugin, gsap, movimentoReduzido } from "../../animacao/gsap";
import { useNucleo } from "../../estado/contexto";
import { useQuadroDoRelogio } from "../../estado/relogio";
import { FormaDeOnda } from "../../componentes/FormaDeOnda";
import type { CadeiaEfeitos, Camada, Clipe, Edicao, Fala, Personagem, Projeto, ProjetoAberto } from "../../tipos/projeto";
import { COR, corDaCamada, corDoPersonagem } from "../../util/cores";
import { mmss, passoDaRegua } from "../../util/formato";
import type { Alvo, Ferramenta, Intervalo, Selecao } from "./tipos";
import { tr, trn } from "../../i18n";

// O InertiaPlugin precisa estar registrado para `inertia: true` (feito em animacao/gsap.ts).
void InertiaPlugin;

interface Props {
  aberto: ProjetoAberto;
  ferramenta: Ferramenta;
  selecao: Selecao;
  intervalo: Intervalo | null;
  zoom: number;
  /** clique num clipe, fala ou camada: o Editor aplica a ferramenta escolhida */
  aoAcao: (alvo: Alvo, ms: number) => void;
  /** clique numa faixa com a ferramenta Fala (A0 ou F) */
  aoCliqueFala: (faixa: { camada?: string; personagem?: string }, ms: number) => void;
  aoIntervalo: (i: Intervalo | null) => void;
  aoEditar: (e: Edicao) => Promise<boolean>;
  aoPosicionar: (ms: number) => void;
  aoAviso: (texto: string) => void;
}

const MIN_CLIPE_MS = 50;
/** alturas de faixa, em px (padrão é o --lt-linha do CSS, 44 px) */
const ALTURA_MIN = 32;
const ALTURA_MAX = 240;
const CHAVE_ALTURAS = "dubsim.editor.alturas-faixas";

type Alturas = Record<string, number>;

function lerAlturas(): Alturas {
  try {
    const v = JSON.parse(localStorage.getItem(CHAVE_ALTURAS) ?? "{}");
    return v && typeof v === "object" ? (v as Alturas) : {};
  } catch {
    return {};
  }
}

/** Estilo que troca a altura de uma faixa (cabeça e trilha usam --lt-linha). */
function estiloAltura(alturas: Alturas, chave: string): React.CSSProperties | undefined {
  const h = alturas[chave];
  return h ? ({ ["--lt-linha" as string]: `${h}px` } as React.CSSProperties) : undefined;
}

/** Alça na borda de baixo da cabeça da faixa: arrastar muda a altura; setas também. */
function AlcaAltura({
  chave,
  nome,
  alturas,
  aoMudar,
}: {
  chave: string;
  nome: string;
  alturas: Alturas;
  aoMudar: (chave: string, h: number | null) => void;
}) {
  const inicio = useRef<{ y: number; h: number } | null>(null);
  const limitar = (h: number) => Math.round(Math.max(ALTURA_MIN, Math.min(ALTURA_MAX, h)));
  const atual = (el: HTMLElement) => alturas[chave] ?? el.parentElement?.getBoundingClientRect().height ?? 44;
  return (
    <div
      className="lt__alca-altura"
      role="separator"
      aria-orientation="horizontal"
      aria-label={tr("Altura da faixa {nome} (arraste ou use as setas)", { nome })}
      title={tr("Arraste para aumentar ou diminuir a faixa (duplo clique volta ao padrão)")}
      tabIndex={0}
      onPointerDown={(e) => {
        e.stopPropagation();
        e.currentTarget.setPointerCapture(e.pointerId);
        inicio.current = { y: e.clientY, h: atual(e.currentTarget) };
      }}
      onPointerMove={(e) => {
        const a = inicio.current;
        if (a) aoMudar(chave, limitar(a.h + (e.clientY - a.y)));
      }}
      onPointerUp={() => (inicio.current = null)}
      onPointerCancel={() => (inicio.current = null)}
      onDoubleClick={() => aoMudar(chave, null)}
      onKeyDown={(e) => {
        if (e.key === "ArrowDown") aoMudar(chave, limitar(atual(e.currentTarget) + 8));
        else if (e.key === "ArrowUp") aoMudar(chave, limitar(atual(e.currentTarget) - 8));
        else return;
        e.preventDefault();
      }}
    />
  );
}
const MIN_FALA_MS = 100;

/** Ms a partir de uma posição X da tela, dentro da área das trilhas. */
function msDoPonto(area: HTMLElement | null, clientX: number, duracao: number): number {
  if (!area) return 0;
  const r = area.getBoundingClientRect();
  if (r.width <= 0) return 0;
  return Math.max(0, Math.min(duracao, ((clientX - r.left) / r.width) * duracao));
}

function pct(ms: number, duracao: number): string {
  return `${duracao > 0 ? (ms / duracao) * 100 : 0}%`;
}

const ehA0 = (l: Camada) => l.kind.type === "original";

/** A0 para o áudio original; A1, A2… para as demais camadas de áudio. */
export function idCurtoDaCamada(projeto: Projeto, camadaId: string): string {
  const camada = projeto.layers.find((l) => l.id === camadaId);
  if (!camada) return "A?";
  if (ehA0(camada)) {
    const originais = projeto.layers.filter(ehA0);
    const i = originais.findIndex((l) => l.id === camadaId);
    return i === 0 ? "A0" : `A0·${i + 1}`;
  }
  const outras = projeto.layers.filter((l) => !ehA0(l));
  return `A${outras.findIndex((l) => l.id === camadaId) + 1}`;
}

/** F1, F2… na ordem dos personagens. */
/** Há algum efeito ligado na cadeia? */
function temEfeitos(c: CadeiaEfeitos | undefined): boolean {
  return !!c && c.efeitos.some((e) => !e.bypass);
}

export function idDoPersonagem(projeto: Projeto, personagemId: string): string {
  return `F${projeto.characters.findIndex((c) => c.id === personagemId) + 1}`;
}

/** Número da fala (1, 2…) na ordem da cena. */
export function numeroDaFala(projeto: Projeto, falaId: string): number {
  return projeto.lines.findIndex((l) => l.id === falaId) + 1;
}

/** Trecho do A0 que cobre `ms` (para desenhar a onda dentro da fala). */
function trechoDoA0(p: Projeto, inicio: number, fim: number) {
  for (const l of p.layers.filter(ehA0)) {
    const k = l.clips.find((c) => c.start_ms <= inicio && c.start_ms + c.duration_ms >= Math.min(fim, inicio + 1));
    if (k) {
      const fonte = p.sources.find((s) => s.id === k.source);
      if (fonte) return { fonte, inicioNaFonte: k.source_in_ms + (inicio - k.start_ms) };
    }
  }
  return null;
}

export function LinhaDoTempo(props: Props) {
  const { aberto, selecao, intervalo, zoom } = props;
  const p = aberto.projeto;
  const dur = Math.max(1, p.duration_ms);
  const areaRef = useRef<HTMLDivElement | null>(null);
  const passo = passoDaRegua(dur, Math.round(7 * zoom));
  const marcas = useMemo(() => {
    const m: number[] = [];
    for (let t = 0; t <= dur + 1; t += passo) m.push(t);
    return m;
  }, [dur, passo]);
  const a0 = p.layers.filter(ehA0);
  const outras = p.layers.filter((l) => !ehA0(l));
  const falaSelecionada = selecao?.tipo === "fala" ? p.lines.find((l) => l.id === selecao.fala) : undefined;
  const [alturas, setAlturas] = useState<Alturas>(lerAlturas);
  const mudarAltura = (chave: string, h: number | null) =>
    setAlturas((v) => {
      const n = { ...v };
      if (h === null) delete n[chave];
      else n[chave] = h;
      try {
        localStorage.setItem(CHAVE_ALTURAS, JSON.stringify(n));
      } catch {
        // sem armazenamento: a altura vale só nesta sessão
      }
      return n;
    });
  const alt = { alturas, aoMudarAltura: mudarAltura };

  return (
    <section className={`lt lt--${props.ferramenta}`} aria-label={tr("Linha do tempo")}>
      <div className="lt__cabecas">
        <div className="lt__cabeca lt__cabeca--regua" aria-hidden="true" />
        <div className="lt__cabeca">
          <span className="lt__id">{tr("V1")}</span>
          <span className="lt__nome">{tr("Vídeo principal")}</span>
        </div>
        {a0.map((c) => (
          <CabecaCamada key={c.id} projeto={p} camada={c} selecionada={selecao?.tipo === "camada" && selecao.camada === c.id} {...props} {...alt} />
        ))}
        {p.characters.map((c) => (
          <CabecaPersonagem key={c.id} projeto={p} personagem={c} {...props} {...alt} />
        ))}
        {outras.map((c) => (
          <CabecaCamada key={c.id} projeto={p} camada={c} selecionada={selecao?.tipo === "camada" && selecao.camada === c.id} {...props} {...alt} />
        ))}
      </div>

      <div className="lt__rolagem">
        <div className="lt__conteudo" ref={areaRef} style={{ width: `${zoom * 100}%` }}>
          <Regua marcas={marcas} dur={dur} area={areaRef} aoPosicionar={props.aoPosicionar} />

          <div className="lt__trilha lt__trilha--video">
            <button
              type="button"
              className="clipe clipe--video"
              style={{ left: 0, width: "100%" }}
              onClick={() =>
                props.ferramenta === "cortar" || props.ferramenta === "excluir"
                  ? props.aoAviso("O vídeo não é editável no MVP: edite só o áudio.")
                  : undefined
              }
              aria-label={tr("Vídeo {nome} (não editável)", { nome: p.video?.file.split("/").pop() ?? tr("sem vídeo") })}
            >
              <span className="clipe__rotulo">{p.video?.file.split("/").pop() ?? tr("Sem vídeo")}</span>
            </button>
          </div>

          {a0.map((c) => (
            <TrilhaCamada key={c.id} camada={c} area={areaRef} {...props} alturas={alturas} />
          ))}
          {p.characters.map((c) => (
            <TrilhaPersonagem key={c.id} personagem={c} area={areaRef} {...props} alturas={alturas} />
          ))}
          {outras.map((c) => (
            <TrilhaCamada key={c.id} camada={c} area={areaRef} {...props} alturas={alturas} />
          ))}

          {intervalo && <Intervalo intervalo={intervalo} dur={dur} area={areaRef} aoIntervalo={props.aoIntervalo} />}
          {falaSelecionada && (
            <div
              className="lt__janela-fala"
              style={{ left: pct(falaSelecionada.start_ms, dur), width: pct(falaSelecionada.end_ms - falaSelecionada.start_ms, dur) }}
              aria-hidden="true"
            />
          )}
          <Cursor projeto={p} area={areaRef} aoPosicionar={props.aoPosicionar} />
        </div>
      </div>
    </section>
  );
}

function CabecaCamada({
  projeto,
  camada,
  selecionada,
  aoEditar,
  aoAcao,
  alturas,
  aoMudarAltura,
}: Props & AltProps & { projeto: Projeto; camada: Camada; selecionada: boolean }) {
  const id = idCurtoDaCamada(projeto, camada.id);
  return (
    <div className={`lt__cabeca${selecionada ? " lt__cabeca--selecionada" : ""}`} style={estiloAltura(alturas, `camada:${camada.id}`)}>
      <button
        type="button"
        className="lt__nome-botao"
        onClick={() => aoAcao({ tipo: "camada", camada: camada.id }, 0)}
        aria-label={tr("Camada {id}, {nome}", { id, nome: camada.name })}
        title={ehA0(camada) ? tr("A0: áudio original (guia de quem dubla; não vai para o vídeo final)") : camada.name}
      >
        <span className="lt__id">{id}</span>
        <span className="lt__cor" style={{ background: corDaCamada(projeto, camada) }} aria-hidden="true" />
        <span className="lt__nome">{camada.name}</span>
      </button>
      <button
        type="button"
        className="ms"
        aria-label={tr("Mudo: {nome}", { nome: camada.name })}
        aria-pressed={camada.muted}
        onClick={() => void aoEditar({ type: "set_layer_mute", layer: camada.id, muted: !camada.muted })}
      >
        {tr("M")}</button>
      <button
        type="button"
        className="ms"
        aria-label={tr("Solo: {nome}", { nome: camada.name })}
        aria-pressed={camada.solo}
        onClick={() => void aoEditar({ type: "set_layer_solo", layer: camada.id, solo: !camada.solo })}
      >
        {tr("S")}</button>
      <AlcaAltura chave={`camada:${camada.id}`} nome={id} alturas={alturas} aoMudar={aoMudarAltura} />
    </div>
  );
}

interface AltProps {
  alturas: Alturas;
  aoMudarAltura: (chave: string, h: number | null) => void;
}

function CabecaPersonagem({ projeto, personagem, aoAcao, alturas, aoMudarAltura }: Props & AltProps & { projeto: Projeto; personagem: Personagem }) {
  const id = idDoPersonagem(projeto, personagem.id);
  const falas = projeto.lines.filter((l) => l.character === personagem.id).length;
  const fx = temEfeitos(projeto.character_effects?.[personagem.id]);
  return (
    <div className="lt__cabeca lt__cabeca--fala" style={estiloAltura(alturas, `fala:${personagem.id}`)}>
      <button
        type="button"
        className="lt__nome-botao"
        onClick={() => aoAcao({ tipo: "personagem", personagem: personagem.id }, 0)}
        aria-label={tr("Falas {id}, {nome}", { id, nome: personagem.name })}
        title={`${personagem.name}: ${trn(falas, "1 fala", "{n} falas")}${fx ? ` · ${tr("com efeitos")}` : ""}`}
      >
        <span className="lt__id">{id}</span>
        <span className="lt__cor" style={{ background: corDoPersonagem(projeto, personagem.id) }} aria-hidden="true" />
        <span className="lt__nome">{personagem.name}</span>
        {fx && <span className="lt__fx" aria-label={tr("com efeitos")}>FX</span>}
      </button>
      <AlcaAltura chave={`fala:${personagem.id}`} nome={id} alturas={alturas} aoMudar={aoMudarAltura} />
    </div>
  );
}

function Regua({
  marcas,
  dur,
  area,
  aoPosicionar,
}: {
  marcas: number[];
  dur: number;
  area: React.RefObject<HTMLDivElement | null>;
  aoPosicionar: (ms: number) => void;
}) {
  return (
    <div
      className="regua"
      role="slider"
      tabIndex={0}
      aria-label={tr("Régua: clique para posicionar o cursor")}
      aria-valuemin={0}
      aria-valuemax={Math.round(dur / 1000)}
      aria-valuenow={0}
      onPointerDown={(e) => aoPosicionar(msDoPonto(area.current, e.clientX, dur))}
      onKeyDown={(e) => {
        if (e.key === "Home") aoPosicionar(0);
        if (e.key === "End") aoPosicionar(dur);
      }}
    >
      {marcas.map((t) => (
        <span key={t} className="regua__marca" style={{ left: pct(t, dur) }}>
          {mmss(t)}
        </span>
      ))}
    </div>
  );
}

/** Cursor de reprodução: segue o relógio do núcleo; arrastável com inércia e encaixe nas falas. */
function Cursor({
  projeto,
  area,
  aoPosicionar,
}: {
  projeto: Projeto;
  area: React.RefObject<HTMLDivElement | null>;
  aoPosicionar: (ms: number) => void;
}) {
  const ref = useRef<HTMLDivElement | null>(null);
  const alca = useRef<HTMLDivElement | null>(null);
  const arrastando = useRef(false);
  const dur = Math.max(1, projeto.duration_ms);
  const bordas = useMemo(() => projeto.lines.flatMap((l) => [l.start_ms, l.end_ms]), [projeto.lines]);
  const aoPos = useRef(aoPosicionar);
  aoPos.current = aoPosicionar;

  // cursor a cada quadro de tela, sem re-render do React (RNF-EXP-08)
  useQuadroDoRelogio(useNucleo(), (posicaoMs) => {
    if (arrastando.current || !ref.current) return;
    ref.current.style.left = pct(posicaoMs, dur);
    ref.current.dataset.posicao = String(Math.round(posicaoMs));
  });

  useEffect(() => {
    const el = alca.current;
    const areaEl = area.current;
    if (!el || !areaEl) return;
    const proxy = document.createElement("div");
    let inicioPx = 0;
    let largura = 1;
    let ultimoEnvio = 0;
    const msDe = (x: number) => Math.max(0, Math.min(dur, ((inicioPx + x) / largura) * dur));
    const mostrar = (ms: number) => {
      if (ref.current) ref.current.style.left = pct(ms, dur);
    };
    const [d] = Draggable.create(proxy, {
      trigger: el,
      type: "x",
      inertia: !movimentoReduzido(),
      onPress() {
        const r = areaEl.getBoundingClientRect();
        largura = Math.max(1, r.width);
        inicioPx = (Number(ref.current?.dataset.posicao ?? 0) / dur) * largura;
        gsap.set(proxy, { x: 0 });
        this.update();
        this.applyBounds({ minX: -inicioPx, maxX: largura - inicioPx });
        arrastando.current = true;
      },
      snap: {
        x: (valor: number) => {
          // encaixa no início/fim de uma fala quando passa a menos de 8 px
          for (const b of bordas) {
            const px = (b / dur) * largura - inicioPx;
            if (Math.abs(px - valor) < 8) return px;
          }
          return valor;
        },
      },
      onDrag() {
        const ms = msDe(this.x);
        mostrar(ms);
        const agora = performance.now();
        if (agora - ultimoEnvio > 80) {
          ultimoEnvio = agora;
          aoPos.current(ms);
        }
      },
      onThrowUpdate() {
        mostrar(msDe(this.x));
      },
      onRelease() {
        if (!this.isThrowing) {
          arrastando.current = false;
          aoPos.current(msDe(this.x));
        }
      },
      onThrowComplete() {
        arrastando.current = false;
        aoPos.current(msDe(this.x));
      },
    });
    return () => {
      d?.kill();
    };
  }, [area, dur, bordas]);

  return (
    <div ref={ref} className="cursor" style={{ left: 0 }} data-posicao="0">
      <div ref={alca} className="cursor__alca" aria-hidden="true" title={tr("Arraste para mover o cursor")} />
    </div>
  );
}

/** Clique sem arrastar numa área vazia da faixa (posiciona o cursor ou, com Fala, marca). */
function useCliqueNaFaixa(props: Props, area: React.RefObject<HTMLDivElement | null>, faixa: { camada?: string; personagem?: string }) {
  const dur = Math.max(1, props.aberto.projeto.duration_ms);
  const inicio = useRef<number | null>(null);
  return {
    onPointerDown(e: PE<HTMLDivElement>) {
      if (e.target !== e.currentTarget) return; // só a área vazia
      inicio.current = e.clientX;
    },
    onPointerUp(e: PE<HTMLDivElement>) {
      if (inicio.current === null) return;
      const moveu = Math.abs(e.clientX - inicio.current) > 4;
      inicio.current = null;
      if (moveu) return;
      const ms = msDoPonto(area.current, e.clientX, dur);
      if (props.ferramenta === "fala") props.aoCliqueFala(faixa, ms);
      else props.aoPosicionar(ms);
    },
  };
}

function TrilhaCamada(props: Props & { camada: Camada; area: React.RefObject<HTMLDivElement | null>; alturas: Alturas }) {
  const { camada, area, alturas } = props;
  // a ferramenta Fala só marca sobre o A0 (onde está a voz original) e nas faixas F
  const clique = useCliqueNaFaixa(props, area, ehA0(camada) ? { camada: camada.id } : {});
  return (
    <div className={`lt__trilha${ehA0(camada) ? " lt__trilha--a0" : ""}`} data-camada={camada.id} style={estiloAltura(alturas, `camada:${camada.id}`)} {...clique}>
      {camada.clips.map((k) => (
        <ClipeVisual key={k.id} clipe={k} {...props} />
      ))}
    </div>
  );
}

function TrilhaPersonagem(props: Props & { personagem: Personagem; area: React.RefObject<HTMLDivElement | null>; alturas: Alturas }) {
  const { personagem, area, aberto, alturas } = props;
  const clique = useCliqueNaFaixa(props, area, { personagem: personagem.id });
  const falas = aberto.projeto.lines.filter((l) => l.character === personagem.id);
  return (
    <div className="lt__trilha lt__trilha--fala" data-personagem={personagem.id} style={estiloAltura(alturas, `fala:${personagem.id}`)} {...clique}>
      {falas.map((f) => (
        <MarcadorFala key={f.id} fala={f} {...props} />
      ))}
    </div>
  );
}

/** Trecho da ferramenta Fala: alças arrastáveis nas duas pontas. */
function Intervalo({
  intervalo,
  dur,
  area,
  aoIntervalo,
}: {
  intervalo: Intervalo;
  dur: number;
  area: React.RefObject<HTMLDivElement | null>;
  aoIntervalo: (i: Intervalo | null) => void;
}) {
  const arrasto = useRef<"inicio" | "fim" | null>(null);
  const atual = useRef(intervalo);
  atual.current = intervalo;
  const mover = (e: PE<HTMLSpanElement>) => {
    const ponta = arrasto.current;
    if (!ponta) return;
    const ms = Math.round(msDoPonto(area.current, e.clientX, dur));
    const i = atual.current;
    let inicio = ponta === "inicio" ? ms : i.inicio;
    let fim = ponta === "fim" ? ms : i.fim;
    if (inicio > fim) {
      [inicio, fim] = [fim, inicio];
      arrasto.current = ponta === "inicio" ? "fim" : "inicio";
    }
    aoIntervalo({ ...i, inicio, fim });
  };
  const alca = (ponta: "inicio" | "fim") => (
    <span
      className={`lt__alca lt__alca--${ponta}`}
      role="slider"
      tabIndex={0}
      aria-label={ponta === "inicio" ? tr("Início da fala (setas ajustam 10 ms)") : tr("Fim da fala (setas ajustam 10 ms)")}
      aria-valuenow={Math.round(ponta === "inicio" ? intervalo.inicio : intervalo.fim)}
      aria-valuemin={0}
      aria-valuemax={dur}
      onPointerDown={(e) => {
        e.stopPropagation();
        e.currentTarget.setPointerCapture?.(e.pointerId);
        arrasto.current = ponta;
      }}
      onPointerMove={mover}
      onPointerUp={() => (arrasto.current = null)}
      onKeyDown={(e) => {
        if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
        e.preventDefault();
        e.stopPropagation();
        const d = (e.shiftKey ? 100 : 10) * (e.key === "ArrowLeft" ? -1 : 1);
        const i = atual.current;
        const v = Math.max(0, Math.min(dur, (ponta === "inicio" ? i.inicio : i.fim) + d));
        aoIntervalo(ponta === "inicio" ? { ...i, inicio: Math.min(v, i.fim) } : { ...i, fim: Math.max(v, i.inicio) });
      }}
    />
  );
  return (
    <div
      className={`lt__intervalo${intervalo.pendente ? " lt__intervalo--pendente" : ""}`}
      style={{ left: pct(intervalo.inicio, dur), width: pct(Math.max(0, intervalo.fim - intervalo.inicio), dur) }}
    >
      {alca("inicio")}
      {!intervalo.pendente && alca("fim")}
      <span className="lt__intervalo-tempo mono" aria-live="polite">
        {intervalo.pendente
          ? tr("início {t} · clique no fim", { t: mmss(intervalo.inicio) })
          : tr("{de}–{ate} · Enter confirma", { de: mmss(intervalo.inicio), ate: mmss(intervalo.fim) })}
      </span>
    </div>
  );
}

/**
 * Arraste das bordas (aparar/esticar): o deslocamento é o do ponteiro, medido em
 * clientX, a mesma régua de `getBoundingClientRect` usada para converter em ms. Com o
 * proxy do Draggable a prévia andava mais que o mouse e só acertava ao soltar (bug de
 * 02/12/2026); com eventos de ponteiro a borda acompanha o mouse durante o arraste.
 */
function bordaArrastavel(
  alca: HTMLElement,
  areaEl: HTMLElement,
  aoMover: (dx: number, largura: number) => void,
  aoSoltar: (dx: number, largura: number) => void,
) {
  let inicioX: number | null = null;
  let ponteiro = -1;
  let largura = 1;
  let quadro = 0;
  let ultimoDx = 0;
  let arrastou = false;
  const press = (e: PointerEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    inicioX = e.clientX;
    ponteiro = e.pointerId;
    ultimoDx = 0;
    arrastou = false;
    largura = areaEl.getBoundingClientRect().width || 1;
    alca.setPointerCapture?.(e.pointerId);
  };
  const mover = (e: PointerEvent) => {
    if (inicioX === null || e.pointerId !== ponteiro) return;
    ultimoDx = e.clientX - inicioX;
    if (Math.abs(ultimoDx) >= 1) arrastou = true;
    // um desenho por quadro de tela, sempre com a posição mais recente do mouse
    if (!quadro) {
      quadro = requestAnimationFrame(() => {
        quadro = 0;
        if (inicioX !== null) aoMover(ultimoDx, largura);
      });
    }
  };
  const soltar = (e: PointerEvent) => {
    if (inicioX === null || e.pointerId !== ponteiro) return;
    const dx = e.type === "pointercancel" ? 0 : e.clientX - inicioX;
    inicioX = null;
    if (quadro) cancelAnimationFrame(quadro);
    quadro = 0;
    alca.releasePointerCapture?.(e.pointerId);
    aoSoltar(dx, largura);
  };
  // o clique que fecha um arraste não vira ação da ferramenta no clipe
  const clique = (e: MouseEvent) => {
    if (arrastou) e.stopPropagation();
    arrastou = false;
  };
  alca.addEventListener("pointerdown", press);
  alca.addEventListener("pointermove", mover);
  alca.addEventListener("pointerup", soltar);
  alca.addEventListener("pointercancel", soltar);
  alca.addEventListener("click", clique);
  return {
    kill() {
      if (quadro) cancelAnimationFrame(quadro);
      alca.removeEventListener("pointerdown", press);
      alca.removeEventListener("pointermove", mover);
      alca.removeEventListener("pointerup", soltar);
      alca.removeEventListener("pointercancel", soltar);
      alca.removeEventListener("click", clique);
    },
  };
}

function MarcadorFala(props: Props & { fala: Fala; area: React.RefObject<HTMLDivElement | null> }) {
  const { fala, aberto, selecao, ferramenta, aoAcao, aoEditar, area } = props;
  const p = aberto.projeto;
  const dur = Math.max(1, p.duration_ms);
  const ref = useRef<HTMLDivElement | null>(null);
  const esq = useRef<HTMLSpanElement | null>(null);
  const dir = useRef<HTMLSpanElement | null>(null);
  const [previa, setPrevia] = useState<{ start_ms: number; end_ms: number } | null>(null);
  const arrasto = useRef<Draggable | null>(null);
  const vis = previa ?? fala;
  const cor = corDoPersonagem(p, fala.character);
  const selecionada = selecao?.tipo === "fala" && selecao.fala === fala.id;
  const n = numeroDaFala(p, fala.id);
  const onda = trechoDoA0(p, vis.start_ms, vis.end_ms);
  const atual = useRef({ fala, aoEditar, dur });
  atual.current = { fala, aoEditar, dur };

  const salvar = (start_ms: number, end_ms: number) => {
    const f = atual.current.fala;
    return atual.current.aoEditar({ type: "update_line", line: f.id, character: f.character, start_ms, end_ms, text: f.text });
  };

  useLayoutEffect(() => {
    if (ref.current) gsap.set(ref.current, { x: 0 });
  }, [fala.start_ms, fala.end_ms]);

  // mover para a esquerda e a direita (acertar o tempo)
  useEffect(() => {
    const el = ref.current;
    const areaEl = area.current;
    if (!el || !areaEl) return;
    const [d] = Draggable.create(el, {
      type: "x",
      minimumMovement: 4,
      zIndexBoost: false,
      clickableTest: (alvo: HTMLElement | SVGElement) => alvo instanceof HTMLElement && alvo.classList.contains("clipe__borda"),
      async onRelease() {
        if (!this.isDragging && Math.abs(this.x) < 1) return;
        const largura = areaEl.getBoundingClientRect().width || 1;
        const { fala: f, dur: duracao } = atual.current;
        const tam = f.end_ms - f.start_ms;
        const inicio = Math.max(0, Math.min(duracao - tam, Math.round(f.start_ms + (this.x / largura) * duracao)));
        if (Math.abs(inicio - f.start_ms) < 1) {
          gsap.to(el, { x: 0, duration: 0.2 });
          return;
        }
        if (!(await salvar(inicio, inicio + tam))) gsap.to(el, { x: 0, duration: 0.3 });
      },
    });
    arrasto.current = d ?? null;
    return () => {
      d?.kill();
      arrasto.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [area]);

  useEffect(() => {
    if (ferramenta === "selecionar") arrasto.current?.enable();
    else arrasto.current?.disable();
  }, [ferramenta]);

  // aparar o início e o fim da fala
  useEffect(() => {
    const areaEl = area.current;
    if (!areaEl || !esq.current || !dir.current) return;
    const calc = (lado: "esq" | "dir", dx: number, largura: number) => {
      const { fala: f, dur: duracao } = atual.current;
      const dms = Math.round((dx / largura) * duracao);
      if (lado === "esq") return { start_ms: Math.max(0, Math.min(f.end_ms - MIN_FALA_MS, f.start_ms + dms)), end_ms: f.end_ms };
      return { start_ms: f.start_ms, end_ms: Math.min(duracao, Math.max(f.start_ms + MIN_FALA_MS, f.end_ms + dms)) };
    };
    const criar = (alca: HTMLElement, lado: "esq" | "dir") =>
      bordaArrastavel(
        alca,
        areaEl,
        (dx, l) => {
          // a borda estica o item; ele mesmo não anda junto com o mouse
          if (ref.current) gsap.set(ref.current, { x: 0 });
          setPrevia(calc(lado, dx, l));
        },
        async (dx, l) => {
          if (Math.abs(dx) >= 1) {
            const v = calc(lado, dx, l);
            await salvar(v.start_ms, v.end_ms);
          }
          setPrevia(null);
        },
      );
    const a = criar(esq.current, "esq");
    const b = criar(dir.current, "dir");
    return () => {
      a?.kill();
      b?.kill();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [area]);

  const acao = (clientX: number) => aoAcao({ tipo: "fala", fala: fala.id }, Math.round(msDoPonto(area.current, clientX, dur)));

  return (
    <div
      ref={ref}
      role="button"
      tabIndex={0}
      className={`clipe clipe--fala${selecionada ? " clipe--selecionado" : ""}${previa ? " clipe--arrastando" : ""}`}
      style={{
        left: pct(vis.start_ms, dur),
        width: pct(vis.end_ms - vis.start_ms, dur),
        borderColor: selecionada ? COR.texto : cor,
        background: cor,
        color: COR.fundo,
      }}
      aria-pressed={selecionada}
      aria-label={`${tr("Fala {n}, {nome}, de {de} a {ate}", { n, nome: p.characters.find((c) => c.id === fala.character)?.name ?? "", de: mmss(fala.start_ms), ate: mmss(fala.end_ms) })}${fala.text ? `: ${fala.text}` : ""}`}
      data-fala={fala.id}
      onClick={(e) => acao(e.clientX)}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          const r = e.currentTarget.getBoundingClientRect();
          acao(r.left + r.width / 2);
        }
      }}
    >
      {onda && (
        <FormaDeOnda
          fonte={onda.fonte.id}
          duracaoFonteMs={onda.fonte.duration_ms}
          inicioMs={onda.inicioNaFonte}
          duracaoMs={vis.end_ms - vis.start_ms}
          cor="rgba(11,12,16,0.35)"
          className="clipe__onda"
        />
      )}
      <span className="clipe__rotulo">
        {temEfeitos(p.line_effects?.[fala.id]) && <span className="lt__fx lt__fx--fala" aria-label={tr("com efeitos")}>FX</span>}
        {tr("Fala")}{" "}{n}
        {fala.text ? ` · ${fala.text}` : ""}
      </span>
      <span ref={esq} className="clipe__borda clipe__borda--esq" aria-hidden="true" title={tr("Arraste para ajustar o início")} />
      <span ref={dir} className="clipe__borda clipe__borda--dir" aria-hidden="true" title={tr("Arraste para ajustar o fim")} />
    </div>
  );
}

function ClipeVisual(props: Props & { camada: Camada; clipe: Clipe; area: React.RefObject<HTMLDivElement | null> }) {
  const { camada, clipe, aberto, selecao, ferramenta, aoAcao, aoEditar, area } = props;
  const p = aberto.projeto;
  const dur = Math.max(1, p.duration_ms);
  const ref = useRef<HTMLDivElement | null>(null);
  const esq = useRef<HTMLSpanElement | null>(null);
  const dir = useRef<HTMLSpanElement | null>(null);
  const [arrastando, setArrastando] = useState(false);
  const [previa, setPrevia] = useState<{ source_in_ms: number; start_ms: number; duration_ms: number } | null>(null);
  const arrasto = useRef<Draggable | null>(null);
  const fonte = p.sources.find((s) => s.id === clipe.source);
  const vis = previa ?? clipe;
  const cor = corDaCamada(p, camada);
  const selecionado = selecao?.tipo === "clipe" && selecao.clipe === clipe.id;
  const id = idCurtoDaCamada(p, camada.id);
  const rotulo = ehA0(camada) ? "original" : camada.name;

  // estado mais recente para os callbacks do Draggable
  const duracaoFonte = fonte?.duration_ms ?? clipe.source_in_ms + clipe.duration_ms;
  const atual = useRef({ clipe, camada, aoEditar, dur, duracaoFonte });
  atual.current = { clipe, camada, aoEditar, dur, duracaoFonte };

  // depois que o núcleo devolve o projeto, a posição vem de left/width: zera o arraste
  useLayoutEffect(() => {
    if (ref.current) gsap.set(ref.current, { x: 0, y: 0 });
  }, [clipe.start_ms, clipe.duration_ms, clipe.source_in_ms]);

  // mover (também entre camadas de áudio); zIndexBoost desligado: o clipe arrastado
  // ficava por cima dos popups (bug de 01/12/2026)
  useEffect(() => {
    const el = ref.current;
    const areaEl = area.current;
    if (!el || !areaEl) return;
    let faixas: { id: string; dy: number }[] = [];
    const [d] = Draggable.create(el, {
      type: "x,y",
      minimumMovement: 4,
      zIndexBoost: false,
      clickableTest: (alvo: HTMLElement | SVGElement) => alvo instanceof HTMLElement && alvo.classList.contains("clipe__borda"),
      onPress() {
        const minha = el.parentElement!.getBoundingClientRect();
        faixas = Array.from(areaEl.querySelectorAll<HTMLElement>(".lt__trilha[data-camada]")).map((t) => ({
          id: t.dataset.camada!,
          dy: t.getBoundingClientRect().top - minha.top,
        }));
        this.vars.liveSnap = { y: faixas.map((f) => f.dy) };
      },
      onDragStart() {
        setArrastando(true);
      },
      async onRelease() {
        setArrastando(false);
        if (!this.isDragging && Math.abs(this.x) < 1 && Math.abs(this.y) < 1) return;
        const { clipe: k, camada: c, dur: duracao } = atual.current;
        const largura = areaEl.getBoundingClientRect().width || 1;
        const dms = (this.x / largura) * duracao;
        const destino = faixas.reduce((m, f) => (Math.abs(f.dy - this.y) < Math.abs(m.dy - this.y) ? f : m), faixas[0] ?? { id: c.id, dy: 0 });
        const inicio = Math.max(0, Math.round(k.start_ms + dms));
        if (destino.id === c.id && Math.abs(inicio - k.start_ms) < 1) {
          gsap.to(el, { x: 0, y: 0, duration: 0.2 });
          return;
        }
        const ok = await atual.current.aoEditar({ type: "move_clip", layer: c.id, clip: k.id, to_layer: destino.id, start_ms: inicio });
        if (!ok) gsap.to(el, { x: 0, y: 0, duration: 0.3, ease: "back.out(2)" });
      },
    });
    arrasto.current = d ?? null;
    return () => {
      d?.kill();
      arrasto.current = null;
    };
  }, [area]);

  // só a ferramenta Selecionar arrasta; as outras agem no clique
  useEffect(() => {
    if (ferramenta === "selecionar") arrasto.current?.enable();
    else arrasto.current?.disable();
  }, [ferramenta]);

  // aparar pelas bordas, recuperando o áudio cortado (RF-EDT-17)
  useEffect(() => {
    const areaEl = area.current;
    if (!areaEl || !esq.current || !dir.current) return;
    const calcular = (lado: "esq" | "dir", x: number, largura: number) => {
      const { clipe: k, camada: c, dur: duracao, duracaoFonte: df } = atual.current;
      const dms = (x / largura) * duracao;
      const antes = c.clips.filter((o) => o.id !== k.id && o.start_ms + o.duration_ms <= k.start_ms);
      const depois = c.clips.filter((o) => o.id !== k.id && o.start_ms >= k.start_ms + k.duration_ms);
      const limiteEsq = antes.reduce((m, o) => Math.max(m, o.start_ms + o.duration_ms), 0);
      const limiteDir = depois.reduce((m, o) => Math.min(m, o.start_ms), duracao);
      if (lado === "dir") {
        const max = Math.min(df - k.source_in_ms, limiteDir - k.start_ms);
        const d = Math.round(k.duration_ms + dms);
        return { source_in_ms: k.source_in_ms, start_ms: k.start_ms, duration_ms: Math.max(MIN_CLIPE_MS, Math.min(max, d)) };
      }
      const minDesloc = -Math.min(k.source_in_ms, k.start_ms - limiteEsq);
      const desloc = Math.max(minDesloc, Math.min(Math.round(dms), k.duration_ms - MIN_CLIPE_MS));
      return { source_in_ms: k.source_in_ms + desloc, start_ms: k.start_ms + desloc, duration_ms: k.duration_ms - desloc };
    };
    const criar = (alca: HTMLElement, lado: "esq" | "dir") =>
      bordaArrastavel(
        alca,
        areaEl,
        (dx, l) => {
          // a borda estica o clipe; ele mesmo não anda junto com o mouse
          if (ref.current) gsap.set(ref.current, { x: 0, y: 0 });
          setPrevia(calcular(lado, dx, l));
        },
        async (dx, l) => {
          if (Math.abs(dx) >= 1) {
            const { clipe: k, camada: c } = atual.current;
            await atual.current.aoEditar({ type: "trim_clip", layer: c.id, clip: k.id, ...calcular(lado, dx, l) });
          }
          setPrevia(null);
        },
      );
    const a = criar(esq.current, "esq");
    const b = criar(dir.current, "dir");
    return () => {
      a?.kill();
      b?.kill();
    };
  }, [area]);

  const acao = (clientX: number) =>
    aoAcao({ tipo: "clipe", camada: camada.id, clipe: clipe.id }, Math.round(msDoPonto(area.current, clientX, dur)));

  return (
    <div
      ref={ref}
      role="button"
      tabIndex={0}
      className={`clipe${selecionado ? " clipe--selecionado" : ""}${arrastando || previa ? " clipe--arrastando" : ""}${ferramenta === "cortar" ? " clipe--cortar" : ""}`}
      style={{
        left: pct(vis.start_ms, dur),
        width: pct(vis.duration_ms, dur),
        borderColor: selecionado ? COR.texto : cor,
        background: "#262A34",
        color: "#D6D8DE",
      }}
      aria-pressed={selecionado}
      aria-label={tr("Clipe {id} {rotulo}, de {de} a {ate}", { id, rotulo, de: mmss(clipe.start_ms), ate: mmss(clipe.start_ms + clipe.duration_ms) })}
      data-clipe={clipe.id}
      onClick={(e) => acao(e.clientX)}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          const r = e.currentTarget.getBoundingClientRect();
          acao(r.left + r.width / 2);
        }
      }}
    >
      {fonte && (
        <FormaDeOnda
          fonte={fonte.id}
          duracaoFonteMs={fonte.duration_ms}
          inicioMs={vis.source_in_ms}
          duracaoMs={vis.duration_ms}
          cor="rgba(214,216,222,0.28)"
          className="clipe__onda"
        />
      )}
      <span className="clipe__rotulo">{rotulo}</span>
      <span ref={esq} className="clipe__borda clipe__borda--esq" aria-hidden="true" title={tr("Arraste para aparar ou recuperar o início")} />
      <span ref={dir} className="clipe__borda clipe__borda--dir" aria-hidden="true" title={tr("Arraste para aparar ou recuperar o fim")} />
    </div>
  );
}
