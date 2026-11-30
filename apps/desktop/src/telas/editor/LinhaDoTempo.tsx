// Linha do tempo do editor (design Editor.dc.html, RF-EDT-01, 04, 05, 06, 11, 12, 14).
// Mostra o projeto recebido do núcleo e traduz gestos em edições (`Edicao`): mover clipe
// (Draggable, inclusive entre camadas) → move_clip; bordas → trim_clip; clique com Cortar →
// split_clip; arrastar take → move_take. Quem valida e aplica é o núcleo.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type PointerEvent as PE } from "react";
import { Draggable, InertiaPlugin, gsap, movimentoReduzido } from "../../animacao/gsap";
import { useNucleo } from "../../estado/contexto";
import { useQuadroDoRelogio } from "../../estado/relogio";
import { FormaDeOnda } from "../../componentes/FormaDeOnda";
import type { Camada, Clipe, Edicao, Projeto, ProjetoAberto, Take } from "../../tipos/projeto";
import { COR, corDaCamada, corDoPersonagem } from "../../util/cores";
import { mmss, passoDaRegua } from "../../util/formato";
import type { Ferramenta, Intervalo, Selecao } from "./tipos";

// O InertiaPlugin precisa estar registrado para `inertia: true` (feito em animacao/gsap.ts).
void InertiaPlugin;

interface Props {
  aberto: ProjetoAberto;
  ferramenta: Ferramenta;
  selecao: Selecao;
  intervalo: Intervalo | null;
  zoom: number;
  aoSelecionar: (s: Selecao) => void;
  aoIntervalo: (i: Intervalo | null) => void;
  aoEditar: (e: Edicao) => Promise<boolean>;
  aoPosicionar: (ms: number) => void;
  aoAviso: (texto: string) => void;
}

const MIN_CLIPE_MS = 50;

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

export function idCurtoDaCamada(projeto: Projeto, camadaId: string): string {
  const i = projeto.layers.findIndex((l) => l.id === camadaId);
  return `A${i + 1}`;
}

export function LinhaDoTempo(props: Props) {
  const { aberto, selecao, intervalo, zoom, aoSelecionar } = props;
  const p = aberto.projeto;
  const dur = Math.max(1, p.duration_ms);
  const areaRef = useRef<HTMLDivElement | null>(null);
  const passo = passoDaRegua(dur, Math.round(7 * zoom));
  const marcas = useMemo(() => {
    const m: number[] = [];
    for (let t = 0; t <= dur + 1; t += passo) m.push(t);
    return m;
  }, [dur, passo]);
  const takesAtivos = useMemo(
    () =>
      Object.values(p.active_takes)
        .map((id) => p.takes.find((t) => t.id === id))
        .filter((t): t is Take => !!t),
    [p.active_takes, p.takes],
  );
  const falaSelecionada = selecao?.tipo === "fala" ? p.lines.find((l) => l.id === selecao.fala) : undefined;

  return (
    <section className="lt" aria-label="Linha do tempo">
      <div className="lt__cabecas">
        <div className="lt__cabeca lt__cabeca--regua" aria-hidden="true" />
        <div className="lt__cabeca">
          <span className="lt__id">V1</span>
          <span className="lt__nome">Vídeo principal</span>
        </div>
        <div className="lt__cabeca lt__cabeca--falas">
          <span className="lt__id">F</span>
          <span className="lt__nome">Falas</span>
        </div>
        {p.layers.map((c) => (
          <CabecaCamada key={c.id} projeto={p} camada={c} selecionada={selecao?.tipo === "camada" && selecao.camada === c.id} {...props} />
        ))}
        <div className="lt__cabeca">
          <span className="lt__id">T</span>
          <span className="lt__nome">Takes ativos</span>
        </div>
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
                props.ferramenta === "cortar"
                  ? props.aoAviso("O vídeo não é editável no MVP: corte só os clipes de áudio.")
                  : aoSelecionar(null)
              }
              aria-label={`Vídeo ${p.video?.file.split("/").pop() ?? "sem vídeo"} (não editável)`}
            >
              <span className="clipe__rotulo">{p.video?.file.split("/").pop() ?? "Sem vídeo"}</span>
            </button>
          </div>

          <div className="lt__trilha lt__trilha--falas">
            {p.lines.map((l, i) => {
              const nome = p.characters.find((c) => c.id === l.character)?.name ?? l.character;
              const cor = corDoPersonagem(p, l.character);
              const ativa = falaSelecionada?.id === l.id;
              return (
                <button
                  key={l.id}
                  type="button"
                  className={`marcador-fala${ativa ? " marcador-fala--ativa" : ""}`}
                  style={{ left: pct(l.start_ms, dur), width: pct(l.end_ms - l.start_ms, dur), color: cor, borderColor: cor }}
                  onClick={() => aoSelecionar({ tipo: "fala", fala: l.id })}
                  aria-label={`Fala ${i + 1}, ${nome}, de ${mmss(l.start_ms)} a ${mmss(l.end_ms)}: ${l.text}`}
                  aria-pressed={ativa}
                >
                  F{i + 1} · {nome}
                  {p.active_takes[l.id] && <span className="marcador-fala__ok" aria-hidden="true"> ●</span>}
                </button>
              );
            })}
          </div>

          {p.layers.map((c) => (
            <TrilhaCamada key={c.id} camada={c} area={areaRef} {...props} />
          ))}

          <div className="lt__trilha lt__trilha--takes">
            {takesAtivos.map((t) => (
              <TakeVisual key={t.id} take={t} area={areaRef} {...props} />
            ))}
          </div>

          {intervalo && (
            <div
              className="lt__intervalo"
              style={{ left: pct(intervalo.inicio, dur), width: pct(intervalo.fim - intervalo.inicio, dur) }}
              aria-hidden="true"
            />
          )}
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
  aoSelecionar,
}: Props & { projeto: Projeto; camada: Camada; selecionada: boolean }) {
  const id = idCurtoDaCamada(projeto, camada.id);
  return (
    <div className={`lt__cabeca${selecionada ? " lt__cabeca--selecionada" : ""}`}>
      <button
        type="button"
        className="lt__nome-botao"
        onClick={() => aoSelecionar({ tipo: "camada", camada: camada.id })}
        aria-label={`Selecionar camada ${id}, ${camada.name}`}
      >
        <span className="lt__id">{id}</span>
        <span className="lt__cor" style={{ background: corDaCamada(projeto, camada) }} aria-hidden="true" />
        <span className="lt__nome">{camada.name}</span>
      </button>
      <button
        type="button"
        className="ms"
        aria-label={`Mudo: ${camada.name}`}
        aria-pressed={camada.muted}
        onClick={() => void aoEditar({ type: "set_layer_mute", layer: camada.id, muted: !camada.muted })}
      >
        M
      </button>
      <button
        type="button"
        className="ms"
        aria-label={`Solo: ${camada.name}`}
        aria-pressed={camada.solo}
        onClick={() => void aoEditar({ type: "set_layer_solo", layer: camada.id, solo: !camada.solo })}
      >
        S
      </button>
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
      aria-label="Régua: clique para posicionar o cursor"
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
      <div ref={alca} className="cursor__alca" aria-hidden="true" title="Arraste para mover o cursor" />
    </div>
  );
}

function TrilhaCamada(props: Props & { camada: Camada; area: React.RefObject<HTMLDivElement | null> }) {
  const { camada, aberto, aoSelecionar, aoIntervalo, aoPosicionar, area } = props;
  const p = aberto.projeto;
  const dur = Math.max(1, p.duration_ms);
  const inicio = useRef<number | null>(null);

  function aoPressionar(e: PE<HTMLDivElement>) {
    if (e.target !== e.currentTarget) return; // só a área vazia da camada
    inicio.current = msDoPonto(area.current, e.clientX, dur);
    e.currentTarget.setPointerCapture?.(e.pointerId);
  }
  function aoMover(e: PE<HTMLDivElement>) {
    if (inicio.current === null) return;
    const agora = msDoPonto(area.current, e.clientX, dur);
    if (Math.abs(agora - inicio.current) > dur / 400) {
      aoIntervalo({ camada: camada.id, inicio: Math.min(inicio.current, agora), fim: Math.max(inicio.current, agora) });
    }
  }
  function aoSoltar(e: PE<HTMLDivElement>) {
    if (inicio.current === null) return;
    const agora = msDoPonto(area.current, e.clientX, dur);
    const de = inicio.current;
    inicio.current = null;
    if (Math.abs(agora - de) <= dur / 400) {
      aoIntervalo(null);
      aoSelecionar({ tipo: "camada", camada: camada.id });
      aoPosicionar(agora);
    } else {
      aoSelecionar({ tipo: "camada", camada: camada.id });
    }
  }

  return (
    <div
      className="lt__trilha"
      data-camada={camada.id}
      onPointerDown={aoPressionar}
      onPointerMove={aoMover}
      onPointerUp={aoSoltar}
    >
      {camada.clips.map((k) => (
        <ClipeVisual key={k.id} clipe={k} {...props} />
      ))}
    </div>
  );
}

function ClipeVisual(props: Props & { camada: Camada; clipe: Clipe; area: React.RefObject<HTMLDivElement | null> }) {
  const { camada, clipe, aberto, selecao, ferramenta, aoSelecionar, aoEditar, area } = props;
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
  const ehPersonagem = camada.kind.type === "character";
  const selecionado = selecao?.tipo === "clipe" && selecao.clipe === clipe.id;
  const id = idCurtoDaCamada(p, camada.id);
  const rotulo =
    camada.kind.type === "character"
      ? `${camada.name}`
      : camada.kind.type === "original"
        ? "original"
        : "música e efeitos";

  // estado mais recente para os callbacks do Draggable
  const duracaoFonte = fonte?.duration_ms ?? clipe.source_in_ms + clipe.duration_ms;
  const atual = useRef({ clipe, camada, aoEditar, dur, ferramenta, duracaoFonte });
  atual.current = { clipe, camada, aoEditar, dur, ferramenta, duracaoFonte };

  // depois que o núcleo devolve o projeto, a posição vem de left/width: zera o arraste
  useLayoutEffect(() => {
    if (ref.current) gsap.set(ref.current, { x: 0, y: 0 });
  }, [clipe.start_ms, clipe.duration_ms, clipe.source_in_ms]);

  // mover (também entre camadas)
  useEffect(() => {
    const el = ref.current;
    const areaEl = area.current;
    if (!el || !areaEl) return;
    let faixas: { id: string; dy: number }[] = [];
    const [d] = Draggable.create(el, {
      type: "x,y",
      minimumMovement: 4,
      zIndexBoost: true,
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

  // com a ferramenta Cortar, clicar divide em vez de arrastar
  useEffect(() => {
    if (ferramenta === "cortar") arrasto.current?.disable();
    else arrasto.current?.enable();
  }, [ferramenta]);

  // aparar pelas bordas (proxy: a borda não se move, o clipe muda de tamanho)
  useEffect(() => {
    const el = ref.current;
    const areaEl = area.current;
    if (!el || !areaEl || !esq.current || !dir.current) return;
    const criar = (alca: HTMLElement, lado: "esq" | "dir") => {
      const proxy = document.createElement("div");
      let largura = 1;
      const calcular = (x: number) => {
        const { clipe: k, camada: c, dur: duracao, duracaoFonte } = atual.current;
        const dms = (x / largura) * duracao;
        // vizinhos na mesma camada: a borda pode voltar até eles, nunca passar por cima
        const antes = c.clips.filter((o) => o.id !== k.id && o.start_ms + o.duration_ms <= k.start_ms);
        const depois = c.clips.filter((o) => o.id !== k.id && o.start_ms >= k.start_ms + k.duration_ms);
        const limiteEsq = antes.reduce((m, o) => Math.max(m, o.start_ms + o.duration_ms), 0);
        const limiteDir = depois.reduce((m, o) => Math.min(m, o.start_ms), duracao);
        if (lado === "dir") {
          // estende até o fim do arquivo de origem (restaura o que foi cortado), o vizinho ou o fim da cena
          const max = Math.min(duracaoFonte - k.source_in_ms, limiteDir - k.start_ms);
          const d = Math.round(k.duration_ms + dms);
          return { source_in_ms: k.source_in_ms, start_ms: k.start_ms, duration_ms: Math.max(MIN_CLIPE_MS, Math.min(max, d)) };
        }
        // para a esquerda, recupera áudio anterior do arquivo (desloc negativo), limitado ao começo
        // do arquivo, ao vizinho e ao zero da timeline
        const minDesloc = -Math.min(k.source_in_ms, k.start_ms - limiteEsq);
        const desloc = Math.max(minDesloc, Math.min(Math.round(dms), k.duration_ms - MIN_CLIPE_MS));
        return {
          source_in_ms: k.source_in_ms + desloc,
          start_ms: k.start_ms + desloc,
          duration_ms: k.duration_ms - desloc,
        };
      };
      // prévia durante o arraste: posição, largura e a onda do trecho recuperado
      const aplicarVisual = (v: { source_in_ms: number; start_ms: number; duration_ms: number } | null) => setPrevia(v);
      const [d] = Draggable.create(proxy, {
        trigger: alca,
        type: "x",
        onPress() {
          largura = areaEl.getBoundingClientRect().width || 1;
          gsap.set(proxy, { x: 0 });
          this.update();
        },
        onDrag() {
          aplicarVisual(calcular(this.x));
        },
        async onRelease() {
          const { clipe: k, camada: c } = atual.current;
          const v = calcular(this.x);
          if (Math.abs(this.x) < 1) {
            aplicarVisual(null);
            return;
          }
          await atual.current.aoEditar({ type: "trim_clip", layer: c.id, clip: k.id, ...v });
          aplicarVisual(null);
        },
      });
      return d;
    };
    const a = criar(esq.current, "esq");
    const b = criar(dir.current, "dir");
    return () => {
      a?.kill();
      b?.kill();
    };
  }, [area]);

  function aoClicar(e: React.MouseEvent<HTMLDivElement>) {
    if (ferramenta === "cortar") {
      const at = Math.round(msDoPonto(area.current, e.clientX, dur));
      void aoEditar({ type: "split_clip", layer: camada.id, clip: clipe.id, at_ms: at });
      return;
    }
    aoSelecionar({ tipo: "clipe", camada: camada.id, clipe: clipe.id });
  }

  function aoTecla(e: React.KeyboardEvent<HTMLDivElement>) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      aoSelecionar({ tipo: "clipe", camada: camada.id, clipe: clipe.id });
    }
  }

  return (
    <div
      ref={ref}
      role="button"
      tabIndex={0}
      className={`clipe${ehPersonagem ? " clipe--personagem" : ""}${selecionado ? " clipe--selecionado" : ""}${arrastando || previa ? " clipe--arrastando" : ""}${ferramenta === "cortar" ? " clipe--cortar" : ""}`}
      style={{
        left: pct(vis.start_ms, dur),
        width: pct(vis.duration_ms, dur),
        borderColor: selecionado ? COR.texto : cor,
        background: ehPersonagem ? cor : "#262A34",
        color: ehPersonagem ? COR.fundo : "#D6D8DE",
      }}
      aria-pressed={selecionado}
      aria-label={`Clipe ${id} ${rotulo}, de ${mmss(clipe.start_ms)} a ${mmss(clipe.start_ms + clipe.duration_ms)}`}
      data-clipe={clipe.id}
      onClick={aoClicar}
      onKeyDown={aoTecla}
    >
      {fonte && (
        <FormaDeOnda
          fonte={fonte.id}
          duracaoFonteMs={fonte.duration_ms}
          inicioMs={vis.source_in_ms}
          duracaoMs={vis.duration_ms}
          cor={ehPersonagem ? "rgba(11,12,16,0.35)" : "rgba(214,216,222,0.28)"}
          className="clipe__onda"
        />
      )}
      <span className="clipe__rotulo">{rotulo}</span>
      <span ref={esq} className="clipe__borda clipe__borda--esq" aria-hidden="true" title="Arraste para aparar ou recuperar o início" />
      <span ref={dir} className="clipe__borda clipe__borda--dir" aria-hidden="true" title="Arraste para aparar ou recuperar o fim" />
    </div>
  );
}

function TakeVisual(props: Props & { take: Take; area: React.RefObject<HTMLDivElement | null> }) {
  const { take, aberto, selecao, aoSelecionar, aoEditar, area } = props;
  const p = aberto.projeto;
  const dur = Math.max(1, p.duration_ms);
  const ref = useRef<HTMLDivElement | null>(null);
  const fala = p.lines.find((l) => l.id === take.line);
  const cor = fala ? corDoPersonagem(p, fala.character) : COR.secundario;
  const selecionado = selecao?.tipo === "take" && selecao.take === take.id;
  const numero = p.takes.filter((t) => t.line === take.line).findIndex((t) => t.id === take.id) + 1;
  const indiceFala = fala ? p.lines.indexOf(fala) + 1 : 0;
  const atual = useRef({ take, aoEditar, dur });
  atual.current = { take, aoEditar, dur };

  useLayoutEffect(() => {
    if (ref.current) gsap.set(ref.current, { x: 0 });
  }, [take.start_ms]);

  useEffect(() => {
    const el = ref.current;
    const areaEl = area.current;
    if (!el || !areaEl) return;
    const [d] = Draggable.create(el, {
      type: "x",
      minimumMovement: 4,
      async onRelease() {
        if (Math.abs(this.x) < 1) return;
        const largura = areaEl.getBoundingClientRect().width || 1;
        const { take: t, dur: duracao } = atual.current;
        const inicio = Math.max(0, Math.round(t.start_ms + (this.x / largura) * duracao));
        const ok = await atual.current.aoEditar({ type: "move_take", take: t.id, start_ms: inicio });
        if (!ok) gsap.to(el, { x: 0, duration: 0.3 });
      },
    });
    return () => {
      d?.kill();
    };
  }, [area]);

  return (
    <div
      ref={ref}
      role="button"
      tabIndex={0}
      className={`clipe clipe--take${selecionado ? " clipe--selecionado" : ""}`}
      style={{ left: pct(take.start_ms, dur), width: pct(take.duration_ms, dur), borderColor: selecionado ? COR.texto : cor }}
      aria-pressed={selecionado}
      aria-label={`Take ${numero} da fala ${indiceFala}, em ${mmss(take.start_ms)}`}
      onClick={() => aoSelecionar({ tipo: "take", take: take.id })}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          aoSelecionar({ tipo: "take", take: take.id });
        }
      }}
    >
      <span className="clipe__rotulo" style={{ color: cor }}>
        F{indiceFala} · take {numero}
      </span>
    </div>
  );
}
