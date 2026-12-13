// Tela 2 · Editor — revisão de 30/11/2026 (pedido do responsável do produto):
// - destaque para o vídeo e para as faixas; nada de painéis laterais;
// - mídia, personagens, propriedades da camada/clipe/fala e exportação abrem em popups;
// - ferramentas em ícones acima das faixas, com zoom, desfazer/refazer e, à direita,
//   play/pause, ±10 s e o tempo;
// - Alt+roda = zoom, Ctrl+roda = rolar para os lados, Shift+roda = rolar para cima e baixo;
//   a área das faixas pode ser aumentada ou diminuída arrastando a divisória;
// - o editor termina em "Salvar": gravar é outra tela (Estúdio).
// - cada personagem é uma camada F; marcar fala leva o trecho para ela (RF-EDT-18);
//   personagens se criam, renomeiam e excluem no popup "Personagens";
// - faixas de áudio extras (instrumental, música) entram por "Adicionar faixa de áudio";
// - sem takes: o editor toca a cena sem gravações.
// Núcleo: aplicarEdicao, desfazer, refazer, salvarProjeto, tocar, pausar, posicionar,
// importarAudio, importarMp4, escolherDestino, exportarPacote, exportarMp4, exportarWav.
import { useCallback, useEffect, useRef, useState, type KeyboardEvent as KE, type PointerEvent as PE } from "react";
import { useAcao, useApp } from "../estado/contexto";
import { relogioDe, useQuadroDoRelogio } from "../estado/relogio";
import { BotaoVoltar } from "../componentes/Basicos";
import { avisar, notificar } from "../util/notificar";
import { toast } from "sonner";
import { tr, trn } from "../i18n";
import { Icone, type NomeIcone } from "../componentes/Icone";
import { Modal } from "../componentes/Modal";
import { PreviaVideo } from "../componentes/PreviaVideo";
import type { Edicao } from "../tipos/projeto";
import { corDoPersonagem } from "../util/cores";
import { codigoDeTempo, fpsDe, mmss } from "../util/formato";
import { LinhaDoTempo } from "./editor/LinhaDoTempo";
import { PainelPropriedades } from "./editor/PainelPropriedades";
import type { Alvo, Ferramenta, Intervalo, Selecao } from "./editor/tipos";

type Acao = Ferramenta | "dividir";

// Revisão de 01/12/2026: cada ferramenta age no clique (nenhum popup abre sozinho).
const FERRAMENTAS: { id: Acao; nome: string; tecla: string; icone: NomeIcone; modo: boolean }[] = [
  { id: "selecionar", nome: "Selecionar e mover", tecla: "V", icone: "selecionar", modo: true },
  { id: "cortar", nome: "Cortar no clique (clipe ou fala)", tecla: "C", icone: "cortar", modo: true },
  { id: "fala", nome: "Marcar fala: clique no início e no fim, Enter confirma", tecla: "F", icone: "fala", modo: true },
  { id: "dividir", nome: "Dividir no cursor", tecla: "S", icone: "dividir", modo: false },
  { id: "excluir", nome: "Excluir o que clicar", tecla: "X", icone: "excluir", modo: true },
  { id: "volume", nome: "Volume do que clicar", tecla: "G", icone: "volume", modo: true },
  { id: "efeito", nome: "Efeitos do que clicar", tecla: "E", icone: "efeito", modo: true },
  { id: "editar", nome: "Editar o que clicar (fala, clipe, camada)", tecla: "P", icone: "ajustes", modo: true },
];

const ZOOM_MIN = 1;
const ZOOM_MAX = 40;
const FAIXAS_MIN = 160;
const FAIXAS_PADRAO = 300;

type Popup = null | "propriedades" | "nova-fala" | "midia" | "personagem" | "exportar";

function emCampoDeTexto(alvo: EventTarget | null): boolean {
  if (!(alvo instanceof HTMLElement)) return false;
  return alvo.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(alvo.tagName);
}

export function Editor() {
  const app = useApp();
  const { nucleo, navegar, definirProjeto } = app;
  const aberto = app.projeto;
  const { rodar } = useAcao();
  const [ferramenta, setFerramenta] = useState<Ferramenta>("selecionar");
  const [selecao, setSelecao] = useState<Selecao>(null);
  const [intervalo, setIntervalo] = useState<Intervalo | null>(null);
  const [zoom, setZoom] = useState(1);
  const [tocando, setTocando] = useState(false);
  // mensagens do editor viram toasts (canto superior direito)
  const setAviso = (texto: string | null) => {
    if (texto) avisar.aviso(texto);
  };
  const [popup, setPopup] = useState<Popup>(null);
  const [nomePersonagem, setNomePersonagem] = useState("");
  const [renomeando, setRenomeando] = useState<{ id: string; nome: string } | null>(null);
  const [excluindo, setExcluindo] = useState<string | null>(null);
  const [excluindoFonte, setExcluindoFonte] = useState<string | null>(null);
  const [titulo, setTitulo] = useState<string | null>(null);
  const [novaFala, setNovaFala] = useState({ personagem: "", nomeNovo: "", texto: "" });
  const [incluirGravacoes, setIncluirGravacoes] = useState(false);
  const [alturaFaixas, setAlturaFaixas] = useState(FAIXAS_PADRAO);
  const faixasRef = useRef<HTMLDivElement | null>(null);
  const tempoRef = useRef<HTMLSpanElement | null>(null);
  const posicao = useRef(0);
  const fps = fpsDe(aberto?.projeto.video);
  const relogio = relogioDe(nucleo);

  // tempo e estado de reprodução sem redesenhar a tela a cada quadro
  useQuadroDoRelogio(nucleo, (ms, t) => {
    posicao.current = ms;
    if (tempoRef.current) tempoRef.current.textContent = codigoDeTempo(ms, fps);
    setTocando((v) => (v === t ? v : t));
  });

  // seleção some se o item deixou de existir (desfazer, exclusão)
  useEffect(() => {
    if (!aberto || !selecao) return;
    const p = aberto.projeto;
    const existe =
      (selecao.tipo === "clipe" && p.layers.some((l) => l.id === selecao.camada && l.clips.some((k) => k.id === selecao.clipe))) ||
      (selecao.tipo === "camada" && p.layers.some((l) => l.id === selecao.camada)) ||
      (selecao.tipo === "fala" && p.lines.some((l) => l.id === selecao.fala)) ||
      (selecao.tipo === "personagem" && p.characters.some((c) => c.id === selecao.personagem));
    if (!existe) {
      setSelecao(null);
      if (popup === "propriedades" && !intervalo) setPopup(null);
    }
  }, [aberto, selecao, popup, intervalo]);

  const editar = useCallback(
    async (e: Edicao): Promise<boolean> => {
      const r = await rodar(() => nucleo.aplicarEdicao(e));
      if (r) definirProjeto(r);
      return !!r;
    },
    [nucleo, rodar, definirProjeto],
  );
  const editarProjeto = useCallback(
    async (e: Edicao) => {
      const r = await rodar(() => nucleo.aplicarEdicao(e));
      if (r) definirProjeto(r);
      return r ?? null;
    },
    [nucleo, rodar, definirProjeto],
  );

  const posicionar = useCallback(
    (ms: number) => {
      const alvo = Math.max(0, Math.min(aberto?.projeto.duration_ms ?? 0, Math.round(ms)));
      posicao.current = alvo;
      relogio.definir(alvo);
      void nucleo.posicionar(alvo).catch(() => undefined);
    },
    [nucleo, relogio, aberto?.projeto.duration_ms],
  );

  const tocarPausar = useCallback(() => {
    if (relogio.tocando()) void rodar(() => nucleo.pausar());
    else void rodar(() => nucleo.tocar(Math.round(posicao.current), null, false));
  }, [nucleo, rodar, relogio]);

  const pular = useCallback(
    (deltaMs: number) => {
      const alvo = Math.max(0, posicao.current + deltaMs);
      if (relogio.tocando()) void rodar(() => nucleo.tocar(Math.round(alvo), null, false));
      else posicionar(alvo);
    },
    [nucleo, rodar, relogio, posicionar],
  );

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
    if (r) {
      definirProjeto(r);
      avisar.sucesso(tr("Edição salva"), tr("O projeto foi gravado na pasta da cena."));
    }
  }, [nucleo, rodar, definirProjeto]);

  const dividirNoCursor = useCallback(() => {
    if (!aberto) return;
    const p = aberto.projeto;
    const at = Math.round(posicao.current);
    const dentro = (k: { start_ms: number; duration_ms: number }) => at > k.start_ms && at < k.start_ms + k.duration_ms;
    const camada =
      selecao?.tipo === "clipe" || selecao?.tipo === "camada" ? p.layers.find((l) => l.id === selecao.camada) : undefined;
    const k =
      selecao?.tipo === "clipe" ? camada?.clips.find((x) => x.id === selecao.clipe) : camada?.clips.find(dentro);
    if (!camada || !k) {
      avisar.aviso(tr("Nada selecionado"), tr("Selecione um clipe (ou uma camada) para dividir no cursor."));
      return;
    }
    if (!dentro(k)) {
      avisar.aviso(tr("Fora do clipe"), tr("O cursor ({tempo}) não está sobre o clipe selecionado.", { tempo: mmss(at) }));
      return;
    }
    void editar({ type: "split_clip", layer: camada.id, clip: k.id, at_ms: at });
  }, [aberto, selecao, editar]);

  const excluir = useCallback(async () => {
    if (!selecao) {
      avisar.aviso(tr("Nada selecionado"), tr("Selecione um clipe, uma camada ou uma fala para excluir."));
      return;
    }
    let ok = false;
    if (selecao.tipo === "clipe") ok = await editar({ type: "delete_clip", layer: selecao.camada, clip: selecao.clipe });
    else if (selecao.tipo === "camada") ok = await editar({ type: "delete_layer", layer: selecao.camada });
    else if (selecao.tipo === "fala") ok = await editar({ type: "delete_line", line: selecao.fala });
    else {
      // faixa F: excluir personagem fica no popup "Personagens" (confirma as falas)
      setPopup("personagem");
      return;
    }
    if (ok) {
      setSelecao(null);
      setPopup(null);
    }
  }, [selecao, editar]);

  const empurrar = useCallback(
    (passo: number) => {
      if (!aberto || !selecao) return false;
      const p = aberto.projeto;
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

  // Clique na linha do tempo: a ferramenta escolhida decide o que acontece.
  const aoAcao = useCallback(
    (alvo: Alvo, ms: number) => {
      if (!aberto) return;
      const p = aberto.projeto;
      if (alvo.tipo === "personagem") {
        // faixa F: efeitos de voz do personagem (valem para as gravações das falas dele)
        if (ferramenta === "efeito") {
          setSelecao({ tipo: "personagem", personagem: alvo.personagem });
          setPopup("propriedades");
        }
        // renomear e excluir ficam no popup "Personagens"
        else if (ferramenta === "editar" || ferramenta === "excluir") setPopup("personagem");
        return;
      }
      const sel: Selecao = alvo;
      switch (ferramenta) {
        case "selecionar":
          // clicar de novo numa fala já selecionada abre a edição (personagem e texto)
          if (alvo.tipo === "fala" && selecao?.tipo === "fala" && selecao.fala === alvo.fala) setPopup("propriedades");
          setSelecao(sel);
          return;
        case "cortar":
          if (alvo.tipo === "clipe") void editar({ type: "split_clip", layer: alvo.camada, clip: alvo.clipe, at_ms: ms });
          else if (alvo.tipo === "fala") void editar({ type: "split_line", line: alvo.fala, at_ms: ms });
          else avisar.aviso(tr("Clique num clipe"), tr("Com a tesoura, clique sobre um clipe ou uma fala para cortar ali."));
          return;
        case "excluir":
          if (alvo.tipo === "clipe") void editar({ type: "delete_clip", layer: alvo.camada, clip: alvo.clipe });
          else if (alvo.tipo === "fala") void editar({ type: "delete_line", line: alvo.fala });
          else void editar({ type: "delete_layer", layer: alvo.camada });
          setSelecao(null);
          return;
        case "volume":
        case "efeito":
        case "editar":
          if (alvo.tipo === "fala" && ferramenta === "volume") {
            avisar.aviso(tr("Só para áudio"), tr("O volume vale para clipes e camadas de áudio; na fala use Efeitos (E) ou Editar (P)."));
            return;
          }
          setSelecao(sel);
          setPopup("propriedades");
          return;
        case "fala":
          return;
      }
      void p;
    },
    [aberto, ferramenta, editar, selecao],
  );

  // Ferramenta Fala: 1º clique = início, 2º = fim; as alças ajustam; Enter confirma.
  const aoCliqueFala = useCallback(
    (faixa: { camada?: string; personagem?: string }, ms: number) => {
      const t = Math.round(ms);
      setIntervalo((i) => {
        if (i?.pendente) {
          const ini = Math.min(i.inicio, t);
          const fim = Math.max(i.inicio, t);
          if (fim - ini < 100) return i;
          return { ...i, personagem: i.personagem ?? faixa.personagem, inicio: ini, fim, pendente: false };
        }
        return { camada: faixa.camada, personagem: faixa.personagem, inicio: t, fim: t, pendente: true };
      });
      if (!faixa.camada && !faixa.personagem) avisar.aviso(tr("Faixa errada"), tr("Marque a fala sobre o A0 (áudio original) ou numa faixa F de personagem."));
    },
    [],
  );

  const abrirNovaFala = useCallback(() => {
    if (!aberto || !intervalo || intervalo.pendente) return;
    const chars = aberto.projeto.characters;
    setNovaFala({ personagem: intervalo.personagem ?? chars[0]?.id ?? "__novo__", nomeNovo: "", texto: "" });
    setPopup("nova-fala");
  }, [aberto, intervalo]);

  async function confirmarNovaFala() {
    if (!aberto || !intervalo || intervalo.pendente) return;
    let personagem = novaFala.personagem;
    if (personagem === "__novo__") {
      const nome = novaFala.nomeNovo.trim();
      if (!nome) return;
      const antes = new Set(aberto.projeto.characters.map((c) => c.id));
      const r = await editarProjeto({ type: "add_character", name: nome });
      const novo = r?.projeto.characters.find((c) => !antes.has(c.id));
      if (!novo) return;
      personagem = novo.id;
    }
    const ok = await editar({
      type: "add_line",
      character: personagem,
      start_ms: Math.round(intervalo.inicio),
      end_ms: Math.round(intervalo.fim),
      text: novaFala.texto.trim(),
    });
    if (ok) {
      setIntervalo(null);
      setPopup(null);
    }
  }

  const mudarZoom = useCallback((fator: number, ancoraX?: number) => {
    const area = faixasRef.current?.querySelector<HTMLElement>(".lt__rolagem");
    setZoom((z) => {
      const novo = Math.max(ZOOM_MIN, Math.min(ZOOM_MAX, z * fator));
      if (area && novo !== z) {
        // mantém parado o ponto sob o mouse (ou o centro)
        const r = area.getBoundingClientRect();
        const x = ancoraX !== undefined ? ancoraX - r.left : r.width / 2;
        const fracao = (area.scrollLeft + x) / Math.max(1, area.scrollWidth);
        requestAnimationFrame(() => {
          area.scrollLeft = fracao * area.scrollWidth - x;
        });
      }
      return novo;
    });
  }, []);

  // Alt+roda = zoom; Ctrl+roda = lados; Shift+roda = cima/baixo (listener não passivo para
  // impedir o zoom da página no Ctrl+roda).
  useEffect(() => {
    const el = faixasRef.current;
    if (!el) return;
    const aoRolar = (e: WheelEvent) => {
      const delta = Math.abs(e.deltaY) > Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
      if (e.altKey) {
        e.preventDefault();
        mudarZoom(delta < 0 ? 1.2 : 1 / 1.2, e.clientX);
      } else if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        const area = el.querySelector<HTMLElement>(".lt__rolagem");
        if (area) area.scrollLeft += delta;
      } else if (e.shiftKey) {
        e.preventDefault();
        el.scrollTop += delta;
      }
    };
    el.addEventListener("wheel", aoRolar, { passive: false });
    return () => el.removeEventListener("wheel", aoRolar);
  }, [mudarZoom, aberto !== null]);

  const escolherFerramenta = useCallback((f: Ferramenta) => setFerramenta(f), []);

  // atalhos de teclado (fora de popups e campos de texto)
  useEffect(() => {
    const aoTeclar = (e: KeyboardEvent) => {
      if (popup || emCampoDeTexto(e.target)) return;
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
      else if (k === "f") escolherFerramenta("fala");
      else if (k === "x") escolherFerramenta("excluir");
      else if (k === "p") escolherFerramenta("editar");
      else if (e.key === "Enter" && intervalo && !intervalo.pendente) {
        e.preventDefault();
        abrirNovaFala();
      }
      else if (k === "g") escolherFerramenta("volume");
      else if (k === "e") escolherFerramenta("efeito");
      else if (k === "s") dividirNoCursor();
      else if (k === "j") pular(-10_000);
      else if (k === "l") pular(10_000);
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
  }, [popup, desfazer, refazer, salvar, tocarPausar, escolherFerramenta, dividirNoCursor, excluir, empurrar, pular, intervalo, abrirNovaFala]);

  // divisória entre o vídeo e as faixas (arrastar ou setas)
  const arrastoDivisoria = useRef<{ y: number; h: number } | null>(null);
  const limitarAltura = (h: number) => Math.max(FAIXAS_MIN, Math.min(window.innerHeight - 260, h));
  function iniciarDivisoria(e: PE<HTMLDivElement>) {
    e.currentTarget.setPointerCapture(e.pointerId);
    arrastoDivisoria.current = { y: e.clientY, h: alturaFaixas };
  }
  function moverDivisoria(e: PE<HTMLDivElement>) {
    const a = arrastoDivisoria.current;
    if (a) setAlturaFaixas(limitarAltura(a.h + (a.y - e.clientY)));
  }
  function teclaDivisoria(e: KE<HTMLDivElement>) {
    if (e.key === "ArrowUp") setAlturaFaixas((h) => limitarAltura(h + 24));
    else if (e.key === "ArrowDown") setAlturaFaixas((h) => limitarAltura(h - 24));
  }

  async function salvarTitulo() {
    const nome = (titulo ?? "").trim();
    setTitulo(null);
    if (nome && aberto && nome !== aberto.projeto.name) await editar({ type: "rename_project", name: nome });
  }

  async function novaCamadaDaFonte(fonte: string, nome: string) {
    if (await editar({ type: "add_layer_from_source", source: fonte, name: nome })) avisar.sucesso(tr("Camada criada"), tr("Camada nova com «{nome}» embaixo das outras.", { nome }));
  }

  async function excluirFonte(fonte: string) {
    if (await editar({ type: "delete_source", source: fonte })) setExcluindoFonte(null);
  }

  async function criarPersonagem(nome: string) {
    if (await editar({ type: "add_character", name: nome })) setNomePersonagem("");
  }

  async function renomearPersonagem() {
    if (!renomeando) return;
    const nome = renomeando.nome.trim();
    const atual = aberto?.projeto.characters.find((c) => c.id === renomeando.id);
    if (nome && atual && nome !== atual.name) {
      if (!(await editar({ type: "rename_character", character: renomeando.id, name: nome }))) return;
    }
    setRenomeando(null);
  }

  async function excluirPersonagem(id: string) {
    if (await editar({ type: "delete_character", character: id })) setExcluindo(null);
  }

  // RF-EDT-19: faixa de áudio extra (instrumental, música, efeitos)
  async function adicionarFaixaDeAudio() {
    const caminho = await rodar(() => nucleo.escolherArquivoAudio());
    if (!caminho) return;
    notificar({ tom: "info", titulo: tr("Lendo o áudio…"), id: "importar-audio", duracao: 60_000 });
    const r = await rodar(() => nucleo.importarAudio(caminho));
    if (r) {
      definirProjeto(r);
      setPopup(null);
      notificar({
        tom: "sucesso",
        id: "importar-audio",
        titulo: tr("Faixa adicionada"),
        descricao: tr("«{nome}» entrou embaixo das outras camadas.", { nome: caminho.split(/[\\/]/).pop() ?? "" }),
      });
    } else toast.dismiss("importar-audio");
  }

  async function exportarPacote() {
    const destino = await rodar(() => nucleo.escolherDestino(aberto?.projeto.name ?? "cena", "dub"));
    if (!destino) return;
    const ok = await rodar(async () => {
      await nucleo.exportarPacote(destino, incluirGravacoes);
      return true;
    });
    if (ok) {
      setPopup(null);
      avisar.sucesso(tr("Pacote salvo"), destino);
    }
  }

  async function exportarMidia(extensao: "mp4" | "wav") {
    const destino = await rodar(() => nucleo.escolherDestino(aberto?.projeto.name ?? "dublagem", extensao));
    if (!destino) return;
    await rodar(() => (extensao === "mp4" ? nucleo.exportarMp4(destino) : nucleo.exportarWav(destino)));
    setPopup(null);
    avisar.info(tr("Exportando…"), destino);
  }

  if (!aberto) {
    return (
      <div className="tela tela--vazia">
        <header className="topo" data-tauri-drag-region>
          <BotaoVoltar rotulo={tr("Voltar ao início")} aoClicar={() => navegar({ nome: "inicio" })} />
          <span className="topo__titulo">{tr("Editor")}</span>
        </header>
        <main className="vazio">
          <h1 className="titulo-secao">{tr("Nenhum projeto aberto")}</h1>
          <p className="texto-suave">{tr("Escolha uma cena na biblioteca ou importe um vídeo MP4 na tela inicial.")}</p>
          <button type="button" className="botao botao--laranja" onClick={() => navegar({ nome: "inicio" })}>
            {tr("Ir para o início")}</button>
        </main>
      </div>
    );
  }

  const p = aberto.projeto;
  const tituloPopup =
    selecao?.tipo === "clipe"
        ? "Clipe"
        : selecao?.tipo === "camada"
          ? "Camada"
          : selecao?.tipo === "fala"
            ? ferramenta === "efeito"
              ? "Efeitos desta fala"
              : "Editar fala"
            : selecao?.tipo === "personagem"
              ? "Efeitos da faixa F"
              : "Propriedades";

  return (
    <div className="tela tela--editor" style={{ ["--altura-faixas" as string]: `${alturaFaixas}px` }}>
      <header className="topo topo--editor">
        <BotaoVoltar rotulo={tr("Voltar ao início")} aoClicar={() => navegar({ nome: "inicio" })} />
        {titulo === null ? (
          <button type="button" className="topo__titulo topo__titulo--editavel" aria-label={`Nome do projeto: ${p.name} (clique para mudar)`} title={tr("Clique para mudar o nome")} onClick={() => setTitulo(p.name)}>
            {p.name}
            {aberto.alterado && <span className="topo__nao-salvo"> {" "}{tr("· não salvo")}</span>}
          </button>
        ) : (
          <input
            className="entrada topo__titulo-entrada"
            aria-label={tr("Nome do projeto")}
            value={titulo}
            autoFocus
            onChange={(e) => setTitulo(e.target.value)}
            onBlur={() => void salvarTitulo()}
            onKeyDown={(e) => {
              if (e.key === "Enter") void salvarTitulo();
              if (e.key === "Escape") setTitulo(null);
            }}
          />
        )}
        <span className="topo__espaco" data-tauri-drag-region />
        <button type="button" className="icone-botao" aria-label={tr("Exportar")} title={tr("Exportar (.dub, MP4, WAV)")} onClick={() => setPopup("exportar")}>
          <Icone nome="baixar" tamanho={18} />
        </button>
        <button type="button" className="botao botao--laranja botao--pequeno" onClick={salvar} aria-keyshortcuts="Control+S">
          <Icone nome="salvar" tamanho={16} />
          {tr("Salvar edição")}</button>
      </header>

      <section className="editor__video" aria-label={tr("Vídeo")}>
        <PreviaVideo projeto={aberto} rotuloVazio={tr("VÍDEO PRINCIPAL")} className="video--editor" />
        <div className="editor__avisos">
        </div>
      </section>

      <div
        className="divisoria"
        role="separator"
        aria-orientation="horizontal"
        aria-label={tr("Altura das faixas (arraste ou use as setas)")}
        aria-valuenow={alturaFaixas}
        aria-valuemin={FAIXAS_MIN}
        tabIndex={0}
        onPointerDown={iniciarDivisoria}
        onPointerMove={moverDivisoria}
        onPointerUp={() => (arrastoDivisoria.current = null)}
        onKeyDown={teclaDivisoria}
      >
        <span className="divisoria__alca" aria-hidden="true" />
      </div>

      <div className="barra-faixas" role="toolbar" aria-label={tr("Ferramentas")}>
        <div className="barra-faixas__grupo">
          {FERRAMENTAS.map((t) => {
            const ativa = t.modo && ferramenta === t.id;
            return (
              <button
                key={t.id}
                type="button"
                className={`icone-botao${ativa ? " icone-botao--ativo" : ""}`}
                aria-pressed={t.modo ? ativa : undefined}
                aria-label={`${tr(t.nome)} (${t.tecla})`}
                title={`${tr(t.nome)} (${t.tecla})`}
                aria-keyshortcuts={t.tecla === "Del" ? "Delete" : t.tecla}
                onClick={() => {
                  if (t.id === "dividir") dividirNoCursor();
                  else if (t.id === "excluir") void excluir();
                  else escolherFerramenta(t.id);
                }}
              >
                <Icone nome={t.icone} tamanho={18} />
              </button>
            );
          })}
          <span className="barra-faixas__sep" aria-hidden="true" />
          <button type="button" className="icone-botao" aria-label={tr("Personagens")} title={tr("Personagens (criar, renomear, excluir)")} onClick={() => setPopup("personagem")}>
            <Icone nome="novo-personagem" tamanho={18} />
          </button>
          <button type="button" className="icone-botao" aria-label={tr("Adicionar faixa de áudio")} title={tr("Adicionar faixa de áudio (instrumental, música, efeito)")} onClick={() => void adicionarFaixaDeAudio()}>
            <Icone nome="musica" tamanho={18} />
          </button>
          <button type="button" className="icone-botao" aria-label={tr("Mídia do projeto")} title={tr("Mídia do projeto")} onClick={() => setPopup("midia")}>
            <Icone nome="midia" tamanho={18} />
          </button>
        </div>

        <div className="barra-faixas__grupo">
          <button type="button" className="icone-botao" aria-label={tr("Diminuir zoom")} title={tr("Diminuir zoom (Alt + roda)")} onClick={() => mudarZoom(1 / 1.5)}>
            <Icone nome="zoom-menos" tamanho={18} />
          </button>
          <span className="mono texto-pequeno barra-faixas__zoom" aria-live="polite">
            {Math.round(zoom * 100)}%
          </span>
          <button type="button" className="icone-botao" aria-label={tr("Aumentar zoom")} title={tr("Aumentar zoom (Alt + roda)")} onClick={() => mudarZoom(1.5)}>
            <Icone nome="zoom-mais" tamanho={18} />
          </button>
          <span className="barra-faixas__sep" aria-hidden="true" />
          <button type="button" className="icone-botao" aria-label={tr("Desfazer")} title={tr("Desfazer (Ctrl+Z)")} onClick={desfazer} disabled={!aberto.pode_desfazer}>
            <Icone nome="desfazer" tamanho={18} />
          </button>
          <button type="button" className="icone-botao" aria-label={tr("Refazer")} title={tr("Refazer (Ctrl+Y)")} onClick={refazer} disabled={!aberto.pode_refazer}>
            <Icone nome="refazer" tamanho={18} />
          </button>
        </div>

        <div className="barra-faixas__grupo barra-faixas__transporte">
          <button type="button" className="icone-botao" aria-label={tr("Voltar 10 segundos")} title={tr("Voltar 10 s (J)")} onClick={() => pular(-10_000)}>
            <Icone nome="voltar-10" tamanho={18} />
          </button>
          <button
            type="button"
            className="icone-botao icone-botao--play"
            aria-label={tocando ? tr("Pausar") : tr("Tocar")}
            title={tocando ? tr("Pausar (Espaço)") : tr("Tocar (Espaço)")}
            aria-keyshortcuts="Space"
            onClick={tocarPausar}
          >
            <Icone nome={tocando ? "pausar" : "tocar"} tamanho={18} />
          </button>
          <button type="button" className="icone-botao" aria-label={tr("Avançar 10 segundos")} title={tr("Avançar 10 s (L)")} onClick={() => pular(10_000)}>
            <Icone nome="avancar-10" tamanho={18} />
          </button>
          <span className="mono barra-faixas__tempo">
            <span ref={tempoRef} data-testid="tempo-editor">
              {codigoDeTempo(posicao.current, fps)}
            </span>
            <span className="texto-suave"> / {codigoDeTempo(p.duration_ms, fps)}</span>
          </span>
        </div>
      </div>

      <div className="editor__faixas" ref={faixasRef}>
        <LinhaDoTempo
          aberto={aberto}
          ferramenta={ferramenta}
          selecao={selecao}
          intervalo={intervalo}
          zoom={zoom}
          aoAcao={aoAcao}
          aoCliqueFala={aoCliqueFala}
          aoIntervalo={setIntervalo}
          aoEditar={editar}
          aoPosicionar={posicionar}
          aoAviso={setAviso}
        />
      </div>

      <Modal
        titulo={tr(tituloPopup)}
        aberto={popup === "propriedades" && selecao !== null}
        aoFechar={() => setPopup(null)}
      >
        <PainelPropriedades
          aberto={aberto}
          selecao={selecao}
          intervalo={intervalo}
          ferramenta={ferramenta}
          aoEditar={editar}
          aoEditarProjeto={editarProjeto}
          aoSelecionar={setSelecao}
          aoLimparIntervalo={() => setPopup(null)}
        />
      </Modal>

      <Modal titulo={tr("Nova fala")} aberto={popup === "nova-fala" && !!intervalo} aoFechar={() => setPopup(null)} largura="estreita">
        <form
          className="form-inline"
          onSubmit={(e) => {
            e.preventDefault();
            void confirmarNovaFala();
          }}
        >
          <span className="texto-pequeno mono">
            {intervalo ? `${codigoDeTempo(intervalo.inicio, fps)} – ${codigoDeTempo(intervalo.fim, fps)}` : ""}
          </span>
          <label className="campo">
            <span className="campo__rotulo">{tr("Personagem")}</span>
            <select className="selecao" value={novaFala.personagem} onChange={(e) => setNovaFala({ ...novaFala, personagem: e.target.value })}>
              {p.characters.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
              <option value="__novo__">{tr("+ Novo personagem…")}</option>
            </select>
          </label>
          {novaFala.personagem === "__novo__" && (
            <label className="campo">
              <span className="campo__rotulo">{tr("Nome do novo personagem")}</span>
              <input className="entrada" value={novaFala.nomeNovo} placeholder={tr("Ex.: Ogro")} onChange={(e) => setNovaFala({ ...novaFala, nomeNovo: e.target.value })} />
            </label>
          )}
          <label className="campo">
            <span className="campo__rotulo">{tr("Texto da fala (opcional)")}</span>
            <input className="entrada" value={novaFala.texto} autoFocus placeholder={tr("O que o personagem diz")} onChange={(e) => setNovaFala({ ...novaFala, texto: e.target.value })} />
          </label>
          <div className="linha-botoes">
            <button type="submit" className="botao botao--laranja botao--pequeno" disabled={novaFala.personagem === "__novo__" && !novaFala.nomeNovo.trim()}>
              {tr("Confirmar fala (Enter)")}</button>
            <button type="button" className="botao botao--fantasma botao--pequeno" onClick={() => setPopup(null)}>
              {tr("Ajustar o trecho")}</button>
          </div>
        </form>
      </Modal>

      <Modal
        titulo={tr("Personagens")}
        aberto={popup === "personagem"}
        aoFechar={() => {
          setPopup(null);
          setRenomeando(null);
          setExcluindo(null);
        }}
        largura="estreita"
      >
        {p.characters.length > 0 && (
          <ul className="personagens" aria-label={tr("Personagens da cena")}>
            {p.characters.map((c) => {
              const falas = p.lines.filter((l) => l.character === c.id).length;
              const cor = corDoPersonagem(p, c.id);
              const editando = renomeando?.id === c.id;
              return (
                <li key={c.id} className="personagens__item">
                  <span className="quadradinho" style={{ background: cor }} aria-hidden="true" />
                  {editando ? (
                    <form
                      className="personagens__form"
                      onSubmit={(e) => {
                        e.preventDefault();
                        void renomearPersonagem();
                      }}
                    >
                      <input
                        className="entrada"
                        aria-label={tr("Novo nome de {nome}", { nome: c.name })}
                        value={renomeando.nome}
                        onChange={(e) => setRenomeando({ id: c.id, nome: e.target.value })}
                        autoFocus
                      />
                      <button type="submit" className="icone-botao" aria-label={tr("Confirmar nome")} title={tr("Confirmar")}>
                        <Icone nome="feito" tamanho={16} />
                      </button>
                    </form>
                  ) : (
                    <span className="personagens__nome">
                      {c.name}
                      <span className="texto-suave texto-pequeno"> · {falas} {falas === 1 ? "fala" : "falas"}</span>
                    </span>
                  )}
                  {!editando && excluindo !== c.id && (
                    <>
                      <button type="button" className="icone-botao" aria-label={`Renomear ${c.name}`} title={tr("Renomear")} onClick={() => setRenomeando({ id: c.id, nome: c.name })}>
                        <Icone nome="editar" tamanho={16} />
                      </button>
                      <button type="button" className="icone-botao" aria-label={`Excluir ${c.name}`} title={tr("Excluir")} onClick={() => setExcluindo(c.id)}>
                        <Icone nome="excluir" tamanho={16} />
                      </button>
                    </>
                  )}
                  {excluindo === c.id && (
                    <span className="personagens__confirmar">
                      <span className="texto-pequeno">
                        {falas > 0 ? trn(falas, "Excluir com 1 fala?", "Excluir com {n} falas?") : tr("Excluir?")}
                      </span>
                      <button type="button" className="botao botao--perigo botao--pequeno" onClick={() => void excluirPersonagem(c.id)}>
                        {tr("Excluir")}</button>
                      <button type="button" className="botao botao--fantasma botao--pequeno" onClick={() => setExcluindo(null)}>
                        {tr("Cancelar")}</button>
                    </span>
                  )}
                </li>
              );
            })}
          </ul>
        )}
        <form
          className="form-inline"
          onSubmit={(e) => {
            e.preventDefault();
            if (nomePersonagem.trim()) void criarPersonagem(nomePersonagem.trim());
          }}
        >
          <label className="campo">
            <span className="campo__rotulo">{tr("Novo personagem")}</span>
            <input className="entrada" value={nomePersonagem} placeholder={tr("Ex.: Ogro")} onChange={(e) => setNomePersonagem(e.target.value)} />
          </label>
          <p className="texto-suave texto-pequeno">
            {tr("Cada personagem ganha uma camada F. Para marcar uma fala, use a ferramenta Marcar fala (F) e arraste sobre o áudio no trecho em que ele fala: o pedaço vai para a camada dele.")}</p>
          <div className="linha-botoes">
            <button type="submit" className="botao botao--laranja botao--pequeno" disabled={!nomePersonagem.trim()}>
              {tr("Criar personagem")}</button>
          </div>
        </form>
      </Modal>

      <Modal titulo={tr("Mídia do projeto")} aberto={popup === "midia"} aoFechar={() => setPopup(null)}>
        <div className="cartao-midia">
          <span className="cartao-midia__nome">{p.video?.file.split("/").pop() ?? tr("Sem vídeo")}</span>
          {p.video && (
            <span className="texto-suave texto-pequeno">
              {tr("Vídeo")}{" "}{p.video.width}×{p.video.height} · {mmss(p.video.duration_ms)}
            </span>
          )}
        </div>
        {p.sources.map((s) => {
          const nome = s.file.split("/").pop() ?? s.id;
          const usos = p.layers.reduce((n, l) => n + l.clips.filter((k) => k.source === s.id).length, 0);
          return (
            <div key={s.id} className="cartao-midia cartao-midia--linha">
              <span className="cartao-midia__nome">
                {nome}
                <span className="texto-suave texto-pequeno">
                  {" "}
                  · {mmss(s.duration_ms)} · {usos} {usos === 1 ? "clipe" : "clipes"}
                </span>
              </span>
              {excluindoFonte === s.id ? (
                <span className="linha-botoes">
                  <span className="texto-pequeno">{tr("Apagar esta mídia e os")}{" "}{usos} {" "}{tr("clipes dela?")}</span>
                  <button type="button" className="botao botao--perigo botao--pequeno" onClick={() => void excluirFonte(s.id)}>
                    {tr("Apagar")}</button>
                  <button type="button" className="botao botao--fantasma botao--pequeno" onClick={() => setExcluindoFonte(null)}>
                    {tr("Cancelar")}</button>
                </span>
              ) : (
                <span className="linha-botoes">
                  <button type="button" className="icone-botao" aria-label={`Nova camada com ${nome}`} title={tr("Nova camada com este áudio")} onClick={() => void novaCamadaDaFonte(s.id, nome.replace(/\.[^.]+$/, ""))}>
                    <Icone nome="camadas" tamanho={16} />
                  </button>
                  <button type="button" className="icone-botao" aria-label={`Excluir mídia ${nome}`} title={tr("Excluir esta mídia (tira todos os clipes dela do projeto)")} onClick={() => setExcluindoFonte(s.id)}>
                    <Icone nome="excluir" tamanho={16} />
                  </button>
                </span>
              )}
            </div>
          );
        })}
        <button type="button" className="botao botao--tracejado" onClick={() => void adicionarFaixaDeAudio()}>
          <Icone nome="musica" tamanho={16} /> {" "}{tr("Adicionar faixa de áudio (instrumental, música, efeito)")}</button>
      </Modal>

      <Modal titulo={tr("Exportar")} aberto={popup === "exportar"} aoFechar={() => setPopup(null)}>
        <div className="cartao-midia">
          <span className="cartao-midia__nome">{tr("Pacote .dub")}</span>
          <span className="texto-suave texto-pequeno">
            {tr("Um arquivo só com o vídeo, as camadas e as falas. É o que você manda para os amigos dublarem.")}</span>
          <label className="efeito__linha">
            <span className="texto-pequeno">{tr("Incluir minhas gravações")}</span>
            <input type="checkbox" className="interruptor" checked={incluirGravacoes} onChange={(e) => setIncluirGravacoes(e.target.checked)} />
          </label>
          <button type="button" className="botao botao--laranja botao--pequeno" onClick={exportarPacote}>
            <Icone nome="pacote" tamanho={16} /> {" "}{tr("Exportar pacote .dub")}</button>
        </div>
        <div className="linha-botoes">
          <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => void exportarMidia("mp4")} disabled={!p.video}>
            {tr("Vídeo MP4")}</button>
          <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => void exportarMidia("wav")}>
            {tr("Áudio WAV")}</button>
        </div>
      </Modal>
    </div>
  );
}
