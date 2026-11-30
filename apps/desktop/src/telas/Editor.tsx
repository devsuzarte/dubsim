// Tela 2 · Editor (design Editor.dc.html).
// Núcleo: aplicarEdicao (split_clip, delete_clip, move_clip, trim_clip, set_clip_gain, add_layer,
// delete_layer, rename_layer, set_layer_kind, set_layer_volume, set_layer_mute, set_layer_solo,
// set_layer_effects, add_character, add_line, update_line, delete_line, move_take,
// set_take_gain, set_take_effects, set_active_take), desfazer, refazer, salvarProjeto,
// tocar, pausar, posicionar, ouvirTake, formaDeOnda, urlDeMidia, importarMp4,
// iniciarSessao("sozinho"); evento relogio.
import { useCallback, useEffect, useRef, useState } from "react";
import { useAcao, useApp, useEventoNucleo } from "../estado/contexto";
import { abrirSelecao, jogadoresDoModo } from "../estado/sessao";
import { useIndicadorFlip } from "../animacao/ganchos";
import { Aviso, BotaoVoltar, Rotulo } from "../componentes/Basicos";
import { Icone } from "../componentes/Icone";
import { PreviaVideo } from "../componentes/PreviaVideo";
import type { Edicao, Projeto } from "../tipos/projeto";
import type { Relogio } from "../tipos/estudio";
import { codigoDeTempo, fpsDe, mmss } from "../util/formato";
import { LinhaDoTempo } from "./editor/LinhaDoTempo";
import { PainelPropriedades } from "./editor/PainelPropriedades";
import type { Ferramenta, Intervalo, Selecao } from "./editor/tipos";

const FERRAMENTAS: { id: Ferramenta | "dividir" | "excluir"; nome: string; tecla: string; modo: boolean }[] = [
  { id: "selecionar", nome: "Selecionar", tecla: "V", modo: true },
  { id: "cortar", nome: "Cortar", tecla: "C", modo: true },
  { id: "dividir", nome: "Dividir no cursor", tecla: "S", modo: false },
  { id: "excluir", nome: "Excluir", tecla: "Del", modo: false },
  { id: "volume", nome: "Volume", tecla: "G", modo: true },
  { id: "efeito", nome: "Efeito", tecla: "E", modo: true },
];

/** Em qual etapa do guia o projeto está (só orienta o usuário; não bloqueia nada). */
function etapaAtual(p: Projeto): number {
  const temCamadaDePersonagem = p.layers.some((l) => l.kind.type === "character" && l.clips.length > 0);
  if (p.characters.length === 0 || !temCamadaDePersonagem) return 2;
  if (p.lines.length === 0) return 3;
  return 4;
}

function emCampoDeTexto(alvo: EventTarget | null): boolean {
  if (!(alvo instanceof HTMLElement)) return false;
  return alvo.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(alvo.tagName);
}

export function Editor() {
  const app = useApp();
  const { nucleo, navegar, definirProjeto } = app;
  const aberto = app.projeto;
  const { rodar, erro, setErro } = useAcao();
  const [ferramenta, setFerramenta] = useState<Ferramenta>("selecionar");
  const [selecao, setSelecao] = useState<Selecao>(null);
  const [intervalo, setIntervalo] = useState<Intervalo | null>(null);
  const [zoom, setZoom] = useState(1);
  const [tocando, setTocando] = useState(false);
  const [aviso, setAviso] = useState<string | null>(null);
  const [novoPersonagem, setNovoPersonagem] = useState<string | null>(null);
  const [incluirGravacoes, setIncluirGravacoes] = useState(false);
  const posicao = useRef(0);
  const tempoRef = useRef<HTMLSpanElement | null>(null);
  const barraRef = useRef<HTMLDivElement | null>(null);
  const capturarIndicador = useIndicadorFlip(barraRef, ferramenta);
  const fps = fpsDe(aberto?.projeto.video);

  useEventoNucleo<Relogio>(
    (n, f) => n.aoRelogio(f),
    (r) => {
      posicao.current = r.posicao_ms;
      if (tempoRef.current) tempoRef.current.textContent = codigoDeTempo(r.posicao_ms, fps);
      setTocando((t) => (t === r.tocando ? t : r.tocando));
    },
  );

  // seleção some se o item deixou de existir (desfazer, exclusão)
  useEffect(() => {
    if (!aberto || !selecao) return;
    const p = aberto.projeto;
    const existe =
      (selecao.tipo === "clipe" && p.layers.some((l) => l.id === selecao.camada && l.clips.some((k) => k.id === selecao.clipe))) ||
      (selecao.tipo === "camada" && p.layers.some((l) => l.id === selecao.camada)) ||
      (selecao.tipo === "fala" && p.lines.some((l) => l.id === selecao.fala)) ||
      (selecao.tipo === "take" && p.takes.some((t) => t.id === selecao.take));
    if (!existe) setSelecao(null);
  }, [aberto, selecao]);

  const editar = useCallback(
    async (e: Edicao): Promise<boolean> => {
      setAviso(null);
      const r = await rodar(() => nucleo.aplicarEdicao(e));
      if (r) definirProjeto(r);
      return !!r;
    },
    [nucleo, rodar, definirProjeto],
  );

  const posicionar = useCallback(
    (ms: number) => {
      posicao.current = ms;
      if (tempoRef.current) tempoRef.current.textContent = codigoDeTempo(ms, fps);
      void nucleo.posicionar(Math.round(ms)).catch(() => undefined);
    },
    [nucleo, fps],
  );

  const tocarPausar = useCallback(() => {
    if (tocando) void rodar(() => nucleo.pausar());
    else void rodar(() => nucleo.tocar(Math.round(posicao.current), null));
  }, [tocando, nucleo, rodar]);

  const desfazer = useCallback(async () => {
    const r = await rodar(() => nucleo.desfazer());
    if (r) definirProjeto(r);
  }, [nucleo, rodar, definirProjeto]);
  const refazer = useCallback(async () => {
    const r = await rodar(() => nucleo.refazer());
    if (r) definirProjeto(r);
  }, [nucleo, rodar, definirProjeto]);
  const salvar = useCallback(async () => {
    const r = await rodar(() => nucleo.salvarProjeto());
    if (r) definirProjeto(r);
  }, [nucleo, rodar, definirProjeto]);

  const dividirNoCursor = useCallback(() => {
    if (!aberto) return;
    const p = aberto.projeto;
    const at = Math.round(posicao.current);
    const dentro = (k: { start_ms: number; duration_ms: number }) => at > k.start_ms && at < k.start_ms + k.duration_ms;
    if (selecao?.tipo === "clipe") {
      const k = p.layers.find((l) => l.id === selecao.camada)?.clips.find((x) => x.id === selecao.clipe);
      if (!k || !dentro(k)) {
        setAviso(`O cursor (${mmss(at)}) não está sobre o clipe selecionado.`);
        return;
      }
      void editar({ type: "split_clip", layer: selecao.camada, clip: k.id, at_ms: at });
      return;
    }
    if (selecao?.tipo === "camada") {
      const k = p.layers.find((l) => l.id === selecao.camada)?.clips.find(dentro);
      if (!k) {
        setAviso(`Não há clipe nesta camada em ${mmss(at)}.`);
        return;
      }
      void editar({ type: "split_clip", layer: selecao.camada, clip: k.id, at_ms: at });
      return;
    }
    setAviso("Selecione um clipe ou uma camada para dividir no cursor.");
  }, [aberto, selecao, editar]);

  const excluir = useCallback(async () => {
    if (!selecao) {
      setAviso("Selecione um clipe, uma camada ou uma fala para excluir.");
      return;
    }
    let ok = false;
    if (selecao.tipo === "clipe") ok = await editar({ type: "delete_clip", layer: selecao.camada, clip: selecao.clipe });
    else if (selecao.tipo === "camada") ok = await editar({ type: "delete_layer", layer: selecao.camada });
    else if (selecao.tipo === "fala") ok = await editar({ type: "delete_line", line: selecao.fala });
    else {
      setAviso("Takes não são excluídos: escolha outro take como ativo na lista ao lado.");
      return;
    }
    if (ok) setSelecao(null);
  }, [selecao, editar]);

  const empurrar = useCallback(
    (passo: number) => {
      if (!aberto || !selecao) return false;
      const p = aberto.projeto;
      if (selecao.tipo === "take") {
        const t = p.takes.find((x) => x.id === selecao.take);
        if (t) void editar({ type: "move_take", take: t.id, start_ms: Math.max(0, t.start_ms + passo) });
        return true;
      }
      if (selecao.tipo === "clipe") {
        const k = p.layers.find((l) => l.id === selecao.camada)?.clips.find((x) => x.id === selecao.clipe);
        if (k)
          void editar({ type: "move_clip", layer: selecao.camada, clip: k.id, to_layer: selecao.camada, start_ms: Math.max(0, k.start_ms + passo) });
        return true;
      }
      return false;
    },
    [aberto, selecao, editar],
  );

  const escolherFerramenta = useCallback(
    (f: Ferramenta) => {
      capturarIndicador();
      setFerramenta(f);
    },
    [capturarIndicador],
  );

  // atalhos de teclado (RF-EDT-02, 04, 07; ferramentas do design)
  useEffect(() => {
    const aoTeclar = (e: KeyboardEvent) => {
      if (emCampoDeTexto(e.target)) return;
      const ctrl = e.ctrlKey || e.metaKey;
      const k = e.key.toLowerCase();
      if (ctrl && k === "z" && !e.shiftKey) {
        e.preventDefault();
        void desfazer();
      } else if (ctrl && (k === "y" || (k === "z" && e.shiftKey))) {
        e.preventDefault();
        void refazer();
      } else if (ctrl && k === "s") {
        e.preventDefault();
        void salvar();
      } else if (ctrl || e.altKey) {
        return;
      } else if (e.key === " ") {
        e.preventDefault();
        tocarPausar();
      } else if (k === "v") escolherFerramenta("selecionar");
      else if (k === "c") escolherFerramenta("cortar");
      else if (k === "g") escolherFerramenta("volume");
      else if (k === "e") escolherFerramenta("efeito");
      else if (k === "s") dividirNoCursor();
      else if (e.key === "Delete" || e.key === "Backspace") {
        e.preventDefault();
        void excluir();
      } else if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
        const passo = (e.shiftKey ? 100 : 10) * (e.key === "ArrowLeft" ? -1 : 1);
        if (empurrar(passo)) e.preventDefault();
      } else if (e.key === "Escape") {
        setSelecao(null);
        setIntervalo(null);
      }
    };
    window.addEventListener("keydown", aoTeclar);
    return () => window.removeEventListener("keydown", aoTeclar);
  }, [desfazer, refazer, salvar, tocarPausar, escolherFerramenta, dividirNoCursor, excluir, empurrar]);

  async function criarPersonagem(nome: string) {
    if (!aberto) return;
    const antes = new Set(aberto.projeto.characters.map((c) => c.id));
    const r = await rodar(() => nucleo.aplicarEdicao({ type: "add_character", name: nome }));
    if (!r) return;
    definirProjeto(r);
    const novo = r.projeto.characters.find((c) => !antes.has(c.id));
    if (!novo) return;
    const r2 = await rodar(() => nucleo.aplicarEdicao({ type: "add_layer", name: novo.name, kind: { type: "character", character: novo.id } }));
    if (r2) definirProjeto(r2);
    setNovoPersonagem(null);
  }

  async function exportarPacote() {
    const destino = await rodar(() => nucleo.escolherDestino(aberto?.projeto.name ?? "cena", "dub"));
    if (!destino) return;
    const ok = await rodar(async () => {
      await nucleo.exportarPacote(destino, incluirGravacoes);
      return true;
    });
    if (ok) setAviso(`Pacote salvo em ${destino}. Mande para os amigos dublarem.`);
  }

  async function importarOutro() {
    const caminho = await rodar(() => nucleo.escolherArquivoMp4());
    if (!caminho) return;
    const r = await rodar(() => nucleo.importarMp4(caminho));
    if (r) {
      definirProjeto(r);
      setSelecao(null);
      setIntervalo(null);
    }
  }

  async function irParaEstudio(fala?: string) {
    const s = app.sessao;
    if (s && app.modo && s.scene === aberto?.projeto.id && (s.state === "character_selection" || s.state === "recording")) {
      navegar({ nome: "estudio", fala });
      return;
    }
    const jogadores = jogadoresDoModo("sozinho", app.perfil);
    const nova = await rodar(async () => abrirSelecao(nucleo, await nucleo.iniciarSessao("sozinho", jogadores)));
    if (!nova) return;
    app.definirSessao(nova);
    app.definirModo("sozinho", jogadores);
    navegar({ nome: "estudio", fala });
  }

  if (!aberto) {
    return (
      <div className="tela tela--vazia">
        <header className="topo">
          <BotaoVoltar rotulo="Voltar ao início" aoClicar={() => navegar({ nome: "inicio" })} />
          <span className="topo__titulo">Editor</span>
        </header>
        <main className="vazio">
          <h1 className="titulo-secao">Nenhum projeto aberto</h1>
          <p className="texto-suave">Importe um vídeo MP4 na tela inicial para começar.</p>
          <button type="button" className="botao botao--laranja" onClick={() => navegar({ nome: "inicio" })}>
            Ir para o início
          </button>
        </main>
      </div>
    );
  }

  const p = aberto.projeto;
  const etapa = etapaAtual(p);
  const etapas = ["Importar", "Separar camadas", "Marcar falas", "Jogar"];

  return (
    <div className="tela tela--editor">
      <header className="topo">
        <BotaoVoltar rotulo="Voltar ao início" aoClicar={() => navegar({ nome: "inicio" })} />
        <span className="topo__titulo">
          {p.name}
          {aberto.alterado && <span className="topo__nao-salvo"> · não salvo</span>}
        </span>
        <ol aria-label="Etapas" className="etapas">
          {etapas.map((nome, i) => {
            const n = i + 1;
            const feita = n < etapa;
            const atual = n === etapa;
            return (
              <li key={nome} className={`etapa${atual ? " etapa--atual" : ""}`} aria-current={atual ? "step" : undefined}>
                {n} {nome}
                {feita ? " ✓" : ""}
              </li>
            );
          })}
        </ol>
        <button type="button" className="botao botao--contorno botao--pequeno" onClick={salvar}>
          Salvar
        </button>
        <button type="button" className="botao botao--claro" onClick={() => irParaEstudio()}>
          Ir para o estúdio →
        </button>
      </header>

      <div role="toolbar" aria-label="Ferramentas" className="ferramentas" ref={barraRef}>
        {FERRAMENTAS.map((t) => {
          const ativa = t.modo && ferramenta === t.id;
          return (
            <button
              key={t.id}
              type="button"
              className={`ferramenta${ativa ? " ferramenta--ativa" : ""}`}
              aria-pressed={t.modo ? ativa : undefined}
              aria-keyshortcuts={t.tecla === "Del" ? "Delete" : t.tecla}
              onClick={() => {
                if (t.id === "dividir") dividirNoCursor();
                else if (t.id === "excluir") void excluir();
                else escolherFerramenta(t.id);
              }}
            >
              {ativa && <span className="ferramenta__fundo" data-flip-id="ferramenta-ativa" aria-hidden="true" />}
              <span className="ferramenta__tecla">{t.tecla}</span>
              <span className="ferramenta__nome">{t.nome}</span>
            </button>
          );
        })}
        <span className="ferramentas__espaco" />
        <div className="zoom" role="group" aria-label="Zoom da linha do tempo">
          <button type="button" className="botao-icone botao-icone--pequeno" aria-label="Diminuir zoom" onClick={() => setZoom((z) => Math.max(1, z / 1.5))}>
            −
          </button>
          <span className="mono texto-pequeno">{Math.round(zoom * 100)}%</span>
          <button type="button" className="botao-icone botao-icone--pequeno" aria-label="Aumentar zoom" onClick={() => setZoom((z) => Math.min(12, z * 1.5))}>
            +
          </button>
        </div>
        <button type="button" className="botao botao--contorno botao--pequeno" onClick={desfazer} disabled={!aberto.pode_desfazer} aria-keyshortcuts="Control+Z">
          Desfazer
        </button>
        <button type="button" className="botao botao--contorno botao--pequeno" onClick={refazer} disabled={!aberto.pode_refazer} aria-keyshortcuts="Control+Y">
          Refazer
        </button>
      </div>

      <div className="editor__meio">
        <aside className="editor__midia" aria-label="Mídia">
          <Rotulo>MÍDIA</Rotulo>
          <div className="cartao-midia">
            <div className="cartao-midia__miniatura" aria-hidden="true" />
            <span className="cartao-midia__nome">{p.video?.file.split("/").pop() ?? "Sem vídeo"}</span>
            {p.video && (
              <span className="texto-suave texto-pequeno">
                {p.video.height}p · {mmss(p.video.duration_ms)}
              </span>
            )}
          </div>
          <div className="cartao-midia">
            <span className="cartao-midia__nome">Pacote .dub</span>
            <span className="texto-suave texto-pequeno">
              Um arquivo só com o vídeo, as camadas e as falas. É o que você manda para os amigos dublarem.
            </span>
            <label className="efeito__linha">
              <span className="texto-pequeno">Incluir minhas gravações</span>
              <input
                type="checkbox"
                className="interruptor"
                checked={incluirGravacoes}
                onChange={(e) => setIncluirGravacoes(e.target.checked)}
              />
            </label>
            <button type="button" className="botao botao--contorno botao--pequeno" onClick={exportarPacote}>
              Exportar pacote .dub
            </button>
          </div>
          <button type="button" className="botao botao--tracejado" onClick={importarOutro}>
            + Importar outro MP4
          </button>
          <div className="cartao-midia">
            <span className="cartao-midia__nome">Separar o áudio original</span>
            <span className="texto-suave texto-pequeno">
              Corte o áudio nas falas e arraste cada pedaço para a camada do personagem. O que sobra vira o fundo.
            </span>
            {novoPersonagem === null ? (
              <button type="button" className="botao botao--ciano botao--pequeno" onClick={() => setNovoPersonagem("")}>
                Nova camada de personagem
              </button>
            ) : (
              <form
                className="form-inline"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (novoPersonagem.trim()) void criarPersonagem(novoPersonagem.trim());
                }}
              >
                <label className="campo">
                  <span className="campo__rotulo">Nome do personagem</span>
                  <input className="entrada" autoFocus value={novoPersonagem} onChange={(e) => setNovoPersonagem(e.target.value)} />
                </label>
                <div className="linha-botoes">
                  <button type="submit" className="botao botao--ciano botao--pequeno">
                    Criar personagem
                  </button>
                  <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => setNovoPersonagem(null)}>
                    Cancelar
                  </button>
                </div>
              </form>
            )}
          </div>
        </aside>

        <section className="editor__previa" aria-label="Pré-visualização">
          <PreviaVideo projeto={aberto} rotuloVazio="V1 · VÍDEO PRINCIPAL" className="video--editor" />
          <div className="transporte">
            <button
              type="button"
              className="botao-redondo botao-redondo--ciano"
              aria-label={tocando ? "Pausar" : "Tocar"}
              aria-keyshortcuts="Space"
              onClick={tocarPausar}
            >
              <Icone nome={tocando ? "pausar" : "tocar"} tamanho={16} />
            </button>
            <span className="mono transporte__tempo">
              <span ref={tempoRef} data-testid="tempo-editor">
                {codigoDeTempo(posicao.current, fps)}
              </span>{" "}
              <span className="texto-suave">/ {codigoDeTempo(p.duration_ms, fps)}</span>
            </span>
          </div>
          <Aviso texto={erro ?? aviso} aoFechar={() => (erro ? setErro(null) : setAviso(null))} />
        </section>

        <PainelPropriedades
          aberto={aberto}
          selecao={selecao}
          intervalo={intervalo}
          ferramenta={ferramenta}
          aoEditar={editar}
          aoSelecionar={setSelecao}
          aoLimparIntervalo={() => setIntervalo(null)}
          aoOuvirTake={(t) => void rodar(() => nucleo.ouvirTake(t))}
          aoRegravar={(f) => void irParaEstudio(f)}
        />
      </div>

      <LinhaDoTempo
        aberto={aberto}
        ferramenta={ferramenta}
        selecao={selecao}
        intervalo={intervalo}
        zoom={zoom}
        aoSelecionar={setSelecao}
        aoIntervalo={setIntervalo}
        aoEditar={editar}
        aoPosicionar={posicionar}
        aoAviso={setAviso}
      />
    </div>
  );
}
