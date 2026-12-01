// Tela 3 · Estúdio — revisão de 30/11/2026 (pedido do responsável do produto):
// - aqui só se dubla: nada de edição, efeitos ou faixas da cena;
// - vídeo em destaque, a fala embaixo, a barra de ações acima da faixa e, embaixo, só a
//   faixa da fala que vai ser gravada (voz original como guia, com cursor sincronizado);
// - a voz original toca por padrão durante o take; um botão liga e desliga o guia;
// - progresso em porcentagem; nenhuma nota ou recompensa por take, só no Resultado;
// - no multiplayer cada jogador dubla as falas dos seus personagens; no fim, os resultados
//   são juntados quando todos terminarem (o núcleo de sessão consolida).
// Núcleo: iniciarGravacao(participante, fala, ouvirOriginal), pararGravacao, ouvirOriginal,
// ouvirTake, tocar, pausar, posicionar, comandoSessao; eventos gravacao_estado,
// sessao_atualizada, relogio (via estado/relogio).
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useAcao, useApp, useEventoNucleo } from "../estado/contexto";
import { useQuadroDoRelogio } from "../estado/relogio";
import { cmd, comecarGravacao, excluidosDaSessao } from "../estado/sessao";
import { CURVA, comPreferencia, gsap, movimentoReduzido } from "../animacao/gsap";
import { BotaoVoltar } from "../componentes/Basicos";
import { avisar } from "../util/notificar";
import { tr } from "../i18n";
import { FormaDeOnda } from "../componentes/FormaDeOnda";
import { Icone } from "../componentes/Icone";
import { MedidorMic } from "../componentes/MedidorMic";
import { PreviaVideo } from "../componentes/PreviaVideo";
import type { EstadoGravacao } from "../tipos/estudio";
import type { Fala, Projeto } from "../tipos/projeto";
import { COR, corDoJogador, corDoPersonagem } from "../util/cores";

/** Iguais ao núcleo (src-tauri/src/app.rs: PRE_ROLL_MS e POS_ROLL_MS). */
const PRE_ROLL_MS = 3000;
const POS_ROLL_MS = 1000;

interface Trecho {
  chave: string;
  fonte: string;
  duracaoFonte: number;
  inicioMs: number;
  duracaoMs: number;
  esquerda: number;
  largura: number;
}

/** Pedaços de áudio que caem na janela [a, b] (para desenhar a onda só da fala). */
function trechosNaJanela(
  p: Projeto,
  itens: { chave: string; fonte: string; inicio: number; inicioNaFonte: number; duracao: number }[],
  a: number,
  b: number,
): Trecho[] {
  const total = Math.max(1, b - a);
  const r: Trecho[] = [];
  for (const it of itens) {
    const ini = Math.max(a, it.inicio);
    const fim = Math.min(b, it.inicio + it.duracao);
    if (fim <= ini) continue;
    const fonte = p.sources.find((s) => s.id === it.fonte);
    if (!fonte) continue;
    r.push({
      chave: it.chave,
      fonte: it.fonte,
      duracaoFonte: fonte.duration_ms,
      inicioMs: it.inicioNaFonte + (ini - it.inicio),
      duracaoMs: fim - ini,
      esquerda: ((ini - a) / total) * 100,
      largura: ((fim - ini) / total) * 100,
    });
  }
  return r;
}

/** Voz original da fala: a camada do personagem, senão o "Áudio original". */
/** Onda mostrada na faixa da fala: só o A0 (áudio original), desde 01/12/2026. */
function guiaDaFala(p: Projeto, f: Fala, a: number, b: number): Trecho[] {
  void f;
  const a0 = p.layers.filter((l) => l.kind.type === "original");
  const camadas = a0.length > 0 ? a0 : p.layers;
  const itens = camadas.flatMap((l) =>
    l.clips.map((k) => ({ chave: k.id, fonte: k.source, inicio: k.start_ms, inicioNaFonte: k.source_in_ms, duracao: k.duration_ms })),
  );
  return trechosNaJanela(p, itens, a, b);
}

function emCampo(alvo: EventTarget | null) {
  return alvo instanceof HTMLElement && (alvo.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(alvo.tagName));
}

export function Estudio({ falaInicial }: { falaInicial?: string }) {
  const app = useApp();
  const { nucleo, navegar, sessao, modo, locais, definirSessao, pausarEventos } = app;
  const aberto = app.projeto;
  const p = aberto?.projeto;
  const { rodar } = useAcao();
  const idsLocais = useMemo(() => new Set(locais.map((j) => j.id)), [locais]);

  // Falas deste computador: todas no single player; as dos personagens dos jogadores locais
  // no multiplayer (cada um dubla a sua parte).
  const minhas = useMemo(() => {
    if (!p) return [];
    const todas = [...p.lines].sort((a, b) => a.start_ms - b.start_ms);
    if (!sessao || modo === "sozinho") return todas;
    return todas.filter((f) => idsLocais.has(sessao.assignments[f.character] ?? ""));
  }, [p, sessao, modo, idsLocais]);

  const [falaId, setFalaId] = useState<string | null>(() => {
    if (falaInicial && minhas.some((f) => f.id === falaInicial)) return falaInicial;
    return (minhas.find((f) => !p?.active_takes[f.id]) ?? minhas[0])?.id ?? null;
  });
  const [estado, setEstado] = useState<EstadoGravacao | null>(null);
  const [guia, setGuia] = useState(true);
  const [tocando, setTocando] = useState(false);
  const [aguardando, setAguardando] = useState(false);
  const tentativa = useRef<{ participante: string; resolvido: boolean; parando: boolean } | null>(null);
  const cursorRef = useRef<HTMLDivElement | null>(null);
  const contagemRef = useRef<HTMLDivElement | null>(null);
  const botaoRecRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (!falaId && minhas[0]) setFalaId(minhas[0].id);
  }, [falaId, minhas]);

  const indice = minhas.findIndex((f) => f.id === falaId);
  const fala = indice >= 0 ? minhas[indice] : undefined;
  const dono = fala && sessao ? sessao.assignments[fala.character] : undefined;
  const donoLocal = locais.find((j) => j.id === dono) ?? (modo === "sozinho" ? locais[0] : undefined);
  const fase = estado?.fase ?? null;
  const ocupado = fase === "contagem" || fase === "gravando";
  const feitas = minhas.filter((f) => p?.active_takes[f.id]).length;
  const porcentagem = minhas.length > 0 ? Math.round((feitas / minhas.length) * 100) : 0;
  const takeAtivoId = fala ? p?.active_takes[fala.id] : undefined;
  const takeAtivo = takeAtivoId ? p?.takes.find((t) => t.id === takeAtivoId) : undefined;
  const nomePersonagem = (id: string) => p?.characters.find((c) => c.id === id)?.name ?? id;
  const cor = p && fala ? corDoPersonagem(p, fala.character) : COR.laranja;

  // janela mostrada na faixa: pré-roll + fala + pós-roll, igual à gravação
  const janelaA = fala ? Math.max(0, fala.start_ms - PRE_ROLL_MS) : 0;
  const janelaB = fala ? fala.end_ms + POS_ROLL_MS : 1;
  const total = Math.max(1, janelaB - janelaA);
  const ondasGuia = useMemo(() => (p && fala ? guiaDaFala(p, fala, janelaA, janelaB) : []), [p, fala, janelaA, janelaB]);
  const ondaTake = useMemo(() => {
    if (!p || !takeAtivo) return [];
    return trechosNaJanela(
      p,
      [{ chave: takeAtivo.id, fonte: takeAtivo.source, inicio: takeAtivo.start_ms + takeAtivo.trim_in_ms, inicioNaFonte: takeAtivo.trim_in_ms, duracao: takeAtivo.duration_ms }],
      janelaA,
      janelaB,
    );
  }, [p, takeAtivo, janelaA, janelaB]);

  useEffect(() => {
    pausarEventos(ocupado);
  }, [ocupado, pausarEventos]);
  useEffect(() => () => pausarEventos(false), [pausarEventos]);

  // Estreia quando todos concluírem (ou o anfitrião encerrar): a cena toca para todos.
  useEffect(() => {
    if (sessao?.state === "review" || sessao?.state === "results") navegar({ nome: "resultado" });
  }, [sessao?.state, navegar]);

  // cursor da faixa: posição estimada a cada quadro de tela (sincronia, sem re-render)
  useQuadroDoRelogio(nucleo, (ms, t) => {
    setTocando((v) => (v === t ? v : t));
    const el = cursorRef.current;
    if (!el) return;
    const f = (ms - janelaA) / total;
    el.style.left = `${Math.max(0, Math.min(1, f)) * 100}%`;
    el.style.opacity = f < 0 || f > 1 ? "0" : "1";
  });

  useEventoNucleo<EstadoGravacao>(
    (n, f) => n.aoEstadoGravacao(f),
    (e) => {
      if (!idsLocais.has(e.participante)) return;
      setEstado(e);
      if (e.fase === "erro" && e.mensagem) avisar.falha(e.mensagem, tr("A gravação falhou"));
      const t = tentativa.current;
      // fim automático no pós-roll: busca o take (sem mostrar nota, RF-EXP-05 revisto)
      if (e.fase === "concluida" && t && !t.resolvido && !t.parando) {
        t.resolvido = true;
        nucleo.pararGravacao(e.participante).catch(() => undefined);
      }
    },
  );

  // contagem 3-2-1 (antes da fala)
  useEffect(() => {
    const el = contagemRef.current;
    if (!el || fase !== "contagem") return;
    const mm = comPreferencia(
      () => {
        gsap.fromTo(el, { scale: 1.6, opacity: 0 }, { scale: 1, opacity: 1, duration: 0.4, ease: CURVA.salto });
      },
      () => {
        gsap.fromTo(el, { opacity: 0 }, { opacity: 1, duration: 0.12 });
      },
    );
    return () => mm.revert();
  }, [fase, estado?.contagem]);

  // pulso discreto do botão de gravar enquanto grava
  useEffect(() => {
    const el = botaoRecRef.current;
    if (!el || !ocupado || movimentoReduzido()) return;
    const tl = gsap.to(el, {
      boxShadow: "0 0 0 12px rgba(255,106,43,0)",
      duration: 0.9,
      ease: CURVA.pulso,
      repeat: -1,
      startAt: { boxShadow: "0 0 0 0 rgba(255,106,43,0.5)" },
    });
    return () => {
      tl.kill();
      gsap.set(el, { clearProps: "boxShadow" });
    };
  }, [ocupado]);

  // Ao chegar numa fala (ao entrar ou trocar), o trecho original toca sozinho para o
  // jogador ouvir antes de dublar.
  const falaOuvida = useRef<string | null>(null);
  useEffect(() => {
    if (!fala || ocupado || falaOuvida.current === fala.id) return;
    const id = fala.id;
    const t = setTimeout(() => {
      falaOuvida.current = id;
      void nucleo.ouvirOriginal(id).catch(() => undefined);
    }, 350);
    return () => clearTimeout(t);
  }, [fala, ocupado, nucleo]);

  const irPara = useCallback(
    (novo: number) => {
      const f = minhas[novo];
      if (!f || ocupado) return;
      setFalaId(f.id);
      void nucleo.posicionar(Math.max(0, f.start_ms - PRE_ROLL_MS)).catch(() => undefined);
    },
    [minhas, ocupado, nucleo],
  );

  const parar = useCallback(async () => {
    const t = tentativa.current;
    if (!t) return;
    t.parando = true;
    t.resolvido = true;
    await rodar(() => nucleo.pararGravacao(t.participante));
  }, [nucleo, rodar]);

  const gravar = useCallback(async () => {
    if (!fala || !sessao || !p) return;
    if (ocupado) {
      await parar();
      return;
    }
    if (!donoLocal) {
      avisar.aviso(tr("Fala de outro jogador"), tr("Escolha uma fala dos seus personagens."));
      return;
    }
    if (tocando) await nucleo.pausar().catch(() => undefined);
    let s = sessao;
    if (s.state === "character_selection" || s.state === "lobby") {
      const nova = await rodar(() => comecarGravacao(nucleo, s, p, excluidosDaSessao(s.session_id)));
      if (!nova) return;
      definirSessao(nova);
      s = nova;
    }
    tentativa.current = { participante: donoLocal.id, resolvido: false, parando: false };
    const ok = await rodar(() => nucleo.iniciarGravacao(donoLocal.id, fala.id, guia));
    if (ok === undefined) tentativa.current = null;
  }, [fala, sessao, p, ocupado, donoLocal, tocando, nucleo, rodar, definirSessao, guia, parar]);

  function ouvirTrecho() {
    if (!fala) return;
    if (tocando) void rodar(() => nucleo.pausar());
    else void rodar(() => nucleo.ouvirOriginal(fala.id));
  }

  function ouvirMinha() {
    if (!takeAtivo) return;
    if (tocando) void rodar(() => nucleo.pausar());
    else void rodar(() => nucleo.ouvirTake(takeAtivo.id));
  }

  function assistir() {
    if (tocando) void rodar(() => nucleo.pausar());
    else void rodar(() => nucleo.tocar(0, null));
  }

  async function concluir() {
    if (!sessao) return;
    if (ocupado) await parar();
    let s = sessao;
    // cada jogador deste PC avisa que terminou; o núcleo junta tudo quando todos estiverem prontos
    for (const j of locais) {
      if (s.state === "recording" && !s.finished.includes(j.id) && s.participants.some((x) => x.id === j.id)) {
        const nova = await rodar(() => nucleo.comandoSessao(j.id, cmd.terminei()));
        if (!nova) return;
        s = nova;
      }
    }
    definirSessao(s);
    if (s.state === "review" || s.state === "results") navegar({ nome: "resultado" });
    else setAguardando(true);
  }

  async function encerrarSemEsperar() {
    if (!sessao) return;
    const s = await rodar(() => nucleo.comandoSessao(sessao.host, cmd.encerrarGravacao()));
    if (s) {
      definirSessao(s);
      if (s.state === "review" || s.state === "results") navegar({ nome: "resultado" });
    }
  }

  // atalhos: Espaço grava/para, R regrava, O ouve o trecho, ← → mudam de fala
  useEffect(() => {
    const aoTeclar = (e: KeyboardEvent) => {
      if (emCampo(e.target) || e.ctrlKey || e.metaKey || e.altKey || aguardando) return;
      const alvo = e.target as HTMLElement | null;
      const emOutroBotao = alvo instanceof HTMLElement && !!alvo.closest("button") && alvo !== botaoRecRef.current;
      const k = e.key.toLowerCase();
      if (e.key === " " && !emOutroBotao) {
        e.preventDefault();
        void gravar();
      } else if (k === "r" && !ocupado) void gravar();
      else if (k === "o" && !ocupado) ouvirTrecho();
      else if (e.key === "ArrowRight" && !emOutroBotao) irPara(indice + 1);
      else if (e.key === "ArrowLeft" && !emOutroBotao) irPara(indice - 1);
    };
    window.addEventListener("keydown", aoTeclar);
    return () => window.removeEventListener("keydown", aoTeclar);
  });

  if (!aberto || !p || !sessao || !modo) {
    return (
      <div className="tela tela--vazia">
        <header className="topo">
          <BotaoVoltar rotulo={tr("Voltar ao início")} aoClicar={() => navegar({ nome: "inicio" })} />
          <span className="topo__titulo">{tr("Estúdio")}</span>
        </header>
        <main className="vazio">
          <h1 className="titulo-secao">{tr("Nenhuma cena em gravação")}</h1>
          <p className="texto-suave">{tr("Escolha uma cena da biblioteca na tela inicial.")}</p>
          <button type="button" className="botao botao--laranja" onClick={() => navegar({ nome: "inicio" })}>
            {tr("Ir para o início")}</button>
        </main>
      </div>
    );
  }

  const indiceDono = donoLocal ? locais.findIndex((j) => j.id === donoLocal.id) : -1;
  const prontos = sessao.finished.length;
  const participantes = sessao.participants.length;

  return (
    <div className="tela tela--estudio">
      <header className="topo topo--estudio">
        <BotaoVoltar rotulo={tr("Voltar ao início")} aoClicar={() => navegar({ nome: "inicio" })} />
        <span className="topo__titulo">{p.name}</span>
        <span className="topo__espaco" />
        <div className="caixa-mic" aria-label={tr("Microfone")}>
          <Icone nome="microfone" tamanho={16} />
          <MedidorMic participante={donoLocal?.id ?? locais[0]?.id ?? null} compacto />
        </div>
      </header>

      <main className="estudio">
        <section className="estudio__palco" aria-label={tr("Vídeo")}>
          <PreviaVideo projeto={aberto} rotuloVazio={tr("QUADRO DO VÍDEO")} className="video--estudio">
            {fase === "gravando" && (
              <span className="selo-gravando" role="status">
                {tr("● GRAVANDO")}</span>
            )}
            {fase === "contagem" && estado?.contagem && (
              <div className="contagem" aria-live="assertive">
                <span className="contagem__numero" ref={contagemRef}>
                  {estado.contagem}
                </span>
              </div>
            )}
          </PreviaVideo>
        </section>

        {fala ? (
          <div className="estudio__fala">
            <span className="estudio__quem" style={{ color: cor }}>
              {nomePersonagem(fala.character).toUpperCase()}
              {modo !== "sozinho" && donoLocal && (
                <span className="estudio__vez" style={{ color: corDoJogador(Math.max(0, indiceDono)) }}>
                  {" · "}{tr("vez de")}{" "}{donoLocal.nome}
                </span>
              )}
            </span>
            <p className="estudio__texto">“{fala.text}”</p>
          </div>
        ) : (
          <p className="texto-suave estudio__fala">{tr("Nenhuma fala para você dublar nesta cena.")}</p>
        )}

        <div className="estudio__barra" role="toolbar" aria-label={tr("Ações da gravação")}>
          <div className="estudio__progresso">
            <span className="estudio__contador">
              {tr("Fala")}{" "}{indice + 1} {" "}{tr("de")}{" "}{minhas.length}
            </span>
            <div className="barra barra--fina" aria-hidden="true">
              <div className="barra__preenchida" style={{ width: `${porcentagem}%` }} />
            </div>
            <span className="texto-suave texto-pequeno" aria-live="polite">
              {porcentagem}{tr("% concluído")}</span>
          </div>

          <div className="estudio__acoes">
            <button type="button" className="icone-botao" aria-label={tr("Fala anterior")} title={tr("Fala anterior (←)")} onClick={() => irPara(indice - 1)} disabled={indice <= 0 || ocupado}>
              <Icone nome="anterior" />
            </button>
            <button type="button" className="botao botao--contorno botao--acao" onClick={ouvirTrecho} disabled={!fala || ocupado} title={tr("Ouvir o trecho original (O)")}>
              <Icone nome="ouvir" tamanho={16} /> {" "}{tr("Ouvir trecho")}</button>
            <button
              type="button"
              ref={botaoRecRef}
              className={`botao-gravar${ocupado ? " botao-gravar--parar" : ""}`}
              onClick={() => void gravar()}
              disabled={!fala || aguardando}
              aria-keyshortcuts="Space"
            >
              <Icone nome={ocupado ? "parar" : "gravar"} tamanho={18} fill="currentColor" />
              {ocupado ? tr("Parar") : takeAtivo ? tr("Regravar") : tr("Gravar")}
            </button>
            <button type="button" className="botao botao--contorno botao--acao" onClick={ouvirMinha} disabled={!takeAtivo || ocupado}>
              <Icone nome="tocar" tamanho={16} /> {" "}{tr("Ouvir minha voz")}</button>
            <button type="button" className="icone-botao" aria-label={tr("Próxima fala")} title={tr("Próxima fala (→)")} onClick={() => irPara(indice + 1)} disabled={indice >= minhas.length - 1 || ocupado}>
              <Icone nome="proxima" />
            </button>
          </div>

          <div className="estudio__acoes estudio__acoes--fim">
            <button
              type="button"
              className={`icone-botao${guia ? " icone-botao--ativo" : ""}`}
              aria-pressed={guia}
              aria-label={guia ? tr("Voz original durante a gravação: ligada") : tr("Voz original durante a gravação: desligada")}
              title={guia ? tr("Voz original ligada (use fones de ouvido)") : tr("Voz original desligada")}
              onClick={() => setGuia((g) => !g)}
              disabled={ocupado}
            >
              <Icone nome={guia ? "fones" : "sem-volume"} />
            </button>
            <button type="button" className="botao botao--contorno botao--acao" onClick={assistir} disabled={ocupado}>
              <Icone nome={tocando ? "pausar" : "tocar"} tamanho={16} /> {tocando ? tr("Pausar") : tr("Assistir")}
            </button>
            <button type="button" className="botao botao--claro botao--acao" onClick={concluir} disabled={ocupado || aguardando}>
              <Icone nome="feito" tamanho={16} /> {" "}{tr("Concluir")}</button>
          </div>
        </div>

        <section className="faixa-fala" aria-label={tr("Faixa da fala")}>
          <div className="faixa-fala__janela" style={{ left: `${((fala?.start_ms ?? 0) - janelaA) / total * 100}%`, width: `${(((fala?.end_ms ?? 0) - (fala?.start_ms ?? 0)) / total) * 100}%`, borderColor: cor }} aria-hidden="true" />
          <div className="faixa-fala__guia" style={{ color: cor }}>
            {ondasGuia.map((t) => (
              <div key={t.chave} className="faixa-fala__peca" style={{ left: `${t.esquerda}%`, width: `${t.largura}%` }}>
                <FormaDeOnda fonte={t.fonte} duracaoFonteMs={t.duracaoFonte} inicioMs={t.inicioMs} duracaoMs={t.duracaoMs} cor="currentColor" className="onda" />
              </div>
            ))}
          </div>
          {ondaTake.length > 0 && (
            <div className="faixa-fala__take">
              {ondaTake.map((t) => (
                <div key={t.chave} className="faixa-fala__peca" style={{ left: `${t.esquerda}%`, width: `${t.largura}%` }}>
                  <FormaDeOnda fonte={t.fonte} duracaoFonteMs={t.duracaoFonte} inicioMs={t.inicioMs} duracaoMs={t.duracaoMs} cor={COR.ciano} className="onda" />
                </div>
              ))}
            </div>
          )}
          <div className="faixa-fala__cursor" ref={cursorRef} aria-hidden="true" />
          <span className="faixa-fala__legenda texto-mini">
            {guia ? tr("Voz original") : tr("Voz original (muda na gravação)")}
            {takeAtivo ? tr(" · sua gravação em azul") : ""}
          </span>
        </section>

        <div className="estudio__avisos">
        </div>
      </main>

      {aguardando && sessao.state !== "results" && (
        <div className="modal" role="status">
          <div className="modal__caixa modal__caixa--estreita">
            <h2 className="modal__titulo">{tr("Aguardando os outros jogadores")}</h2>
            <p className="texto-suave">
              {prontos} {" "}{tr("de")}{" "}{participantes} {" "}{tr("prontos. A cena estreia para todos quando todos terminarem.")}</p>
            <div className="linha-botoes">
              <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => setAguardando(false)}>
                {tr("Voltar a gravar")}</button>
              {locais.some((j) => j.id === sessao.host) && (
                <button type="button" className="botao botao--laranja botao--pequeno" onClick={() => void encerrarSemEsperar()}>
                  {tr("Encerrar sem esperar")}</button>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
