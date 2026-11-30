// Tela 3 · Estúdio de gravação (design Estudio.dc.html).
// Núcleo: comandoSessao (claim_character, release_character, exclude/include_character,
// start_recording, end_recording, conclude_review, finish_recording), iniciarGravacao,
// pararGravacao, ouvirOriginal, ouvirTake, tocar, pausar, posicionar, aplicarEdicao
// (set_layer_mute, set_layer_effects), formaDeOnda, urlDeMidia;
// eventos relogio, nivel_entrada, gravacao_estado, sessao_atualizada, projeto_atualizado.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useAcao, useApp, useEventoNucleo } from "../estado/contexto";
import { comecarGravacao, concluirCena, excluidosDaSessao, pegarPersonagem, cmd } from "../estado/sessao";
import { CURVA, comPreferencia, gsap, movimentoReduzido } from "../animacao/gsap";
import { animarNumero, destacar, sacudir, useEntradaEscalonada } from "../animacao/ganchos";
import { Aviso, BotaoVoltar, Rotulo } from "../componentes/Basicos";
import { FormaDeOnda } from "../componentes/FormaDeOnda";
import { Icone } from "../componentes/Icone";
import { MedidorMic } from "../componentes/MedidorMic";
import { PreviaVideo } from "../componentes/PreviaVideo";
import type { EstadoGravacao, NivelEntrada, Relogio, TakeGravado } from "../tipos/estudio";
import type { Edicao, NotaTake } from "../tipos/projeto";
import { COR, corDaCamada, corDoJogador, corDoPersonagem } from "../util/cores";
import { NOME_EFEITO, ORDEM_EFEITOS, alternarEfeito, efeitoLigado } from "../util/efeitos";
import { fpsDe, relogioCurto } from "../util/formato";

const ROTULO_MODO = { sozinho: "Sozinho", mesmo_pc: "Mesmo PC", lan_host: "Na rede" } as const;

/**
 * Lê "adiantado / no tempo / atrasado" da dica que o núcleo escreveu para o take.
 * [Pendência de contrato] o ideal é um campo estruturado na NotaTake.
 */
function tempoDaEntrada(nota: NotaTake): "adiantado" | "no tempo" | "atrasado" | null {
  const h = nota.hint.toLowerCase();
  if (h.includes("adiantad")) return "adiantado";
  if (h.includes("atrasad")) return "atrasado";
  if (h.includes("no tempo")) return "no tempo";
  return null;
}

interface Retorno {
  nota: NotaTake;
  numero: number;
  falaIndice: number;
  chave: number;
}

function emCampo(alvo: EventTarget | null) {
  return alvo instanceof HTMLElement && (alvo.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(alvo.tagName));
}

export function Estudio({ falaInicial }: { falaInicial?: string }) {
  const app = useApp();
  const { nucleo, navegar, sessao, modo, locais, definirSessao, definirProjeto, anunciar, pausarEventos } = app;
  const aberto = app.projeto;
  const p = aberto?.projeto;
  const { rodar, erro, setErro } = useAcao();
  const falas = useMemo(() => (p ? [...p.lines].sort((a, b) => a.start_ms - b.start_ms) : []), [p]);
  const idsLocais = useMemo(() => new Set(locais.map((j) => j.id)), [locais]);

  const escolherInicial = () => {
    if (falaInicial && falas.some((f) => f.id === falaInicial)) return falaInicial;
    const minhas = falas.filter((f) => sessao && idsLocais.has(sessao.assignments[f.character] ?? ""));
    return (minhas.find((f) => !p?.active_takes[f.id]) ?? minhas[0] ?? falas[0])?.id ?? null;
  };
  const [falaId, setFalaId] = useState<string | null>(escolherInicial);
  const [estado, setEstado] = useState<EstadoGravacao | null>(null);
  const [retorno, setRetorno] = useState<Retorno | null>(null);
  const [ultimo, setUltimo] = useState<Retorno | null>(null);
  const [tocando, setTocando] = useState(false);
  const [aviso, setAviso] = useState<string | null>(null);
  const [aguardandoHost, setAguardandoHost] = useState(false);

  const tentativa = useRef<{ participante: string; fala: string; resolvido: boolean; parando: boolean } | null>(null);
  const relogioRef = useRef<HTMLSpanElement | null>(null);
  const progressoRef = useRef<HTMLDivElement | null>(null);
  const cursorRef = useRef<HTMLDivElement | null>(null);
  const vivoRef = useRef<HTMLDivElement | null>(null);
  const contagemRef = useRef<HTMLDivElement | null>(null);
  const botaoRecRef = useRef<HTMLButtonElement | null>(null);
  const seloVezRef = useRef<HTMLSpanElement | null>(null);
  const seloRetornoRef = useRef<HTMLDivElement | null>(null);
  const notaRef = useRef<HTMLSpanElement | null>(null);
  const raiz = useRef<HTMLDivElement | null>(null);
  const posicao = useRef(0);
  const contadorRetorno = useRef(0);
  const estadoRef = useRef<EstadoGravacao | null>(null);
  estadoRef.current = estado;
  const projetoRef = useRef(aberto);
  projetoRef.current = aberto;

  useEntradaEscalonada(raiz, ".js-entrada", []);

  const indice = falas.findIndex((f) => f.id === falaId);
  const fala = indice >= 0 ? falas[indice] : undefined;
  const proxima = indice >= 0 ? falas[indice + 1] : undefined;
  const dono = fala && sessao ? sessao.assignments[fala.character] : undefined;
  const donoLocal = dono && idsLocais.has(dono) ? locais.find((j) => j.id === dono) : undefined;
  const indiceDono = donoLocal ? locais.indexOf(donoLocal) : -1;
  const nomePersonagem = (id: string) => p?.characters.find((c) => c.id === id)?.name ?? id;
  const fase = estado?.fase ?? null;
  const ocupado = fase === "contagem" || fase === "gravando";
  const participanteMedidor = donoLocal?.id ?? locais[0]?.id ?? null;
  const fps = fpsDe(p?.video);
  const duracao = Math.max(1, p?.duration_ms ?? 1);
  const excluidos = sessao ? excluidosDaSessao(sessao.session_id) : new Set<string>();

  // eventos de jogo ficam na fila durante a contagem e a fala (RF-EXP-06)
  useEffect(() => {
    pausarEventos(ocupado);
  }, [ocupado, pausarEventos]);
  useEffect(() => () => pausarEventos(false), [pausarEventos]);

  // a sessão foi para resultados (host concluiu, inclusive na LAN): mostra o resultado
  useEffect(() => {
    if (sessao?.state === "results") navegar({ nome: "resultado" });
  }, [sessao?.state, navegar]);

  // vez do jogador no mesmo PC (RF-LOC-04)
  const vezAnterior = useRef<string | undefined>(undefined);
  useEffect(() => {
    if (modo !== "mesmo_pc" || !donoLocal) return;
    if (vezAnterior.current && vezAnterior.current !== donoLocal.id) {
      anunciar({ titulo: `Vez de ${donoLocal.nome}`, detalhe: `${nomePersonagem(fala!.character)} · fala ${indice + 1}`, tom: indiceDono === 0 ? "laranja" : "ciano" });
    }
    vezAnterior.current = donoLocal.id;
    destacar(seloVezRef.current);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [donoLocal?.id, modo]);

  useEventoNucleo<Relogio>(
    (n, f) => n.aoRelogio(f),
    (r) => {
      posicao.current = r.posicao_ms;
      if (relogioRef.current) relogioRef.current.textContent = relogioCurto(r.posicao_ms, fps);
      if (cursorRef.current) cursorRef.current.style.left = `${(r.posicao_ms / duracao) * 100}%`;
      if (progressoRef.current && fala) {
        const f = (r.posicao_ms - fala.start_ms) / Math.max(1, fala.end_ms - fala.start_ms);
        progressoRef.current.style.width = `${Math.max(0, Math.min(1, f)) * 100}%`;
      }
      setTocando((t) => (t === r.tocando ? t : r.tocando));
    },
  );

  // onda viva da sua gravação, desenhada a partir do nível do microfone
  useEventoNucleo<NivelEntrada>(
    (n, f) => n.aoNivelEntrada(f),
    (nv) => {
      const t = tentativa.current;
      const el = vivoRef.current;
      if (!el || !t || t.resolvido || nv.participante !== t.participante) return;
      if (estadoRef.current?.fase !== "gravando") return;
      const barra = document.createElement("div");
      barra.className = "onda-viva__barra";
      const h = Math.max(0.06, Math.min(1, (nv.rms_db + 60) / 60));
      barra.style.left = `${(posicao.current / duracao) * 100}%`;
      barra.style.height = `${h * 100}%`;
      el.appendChild(barra);
    },
  );

  const mostrarRetorno = useCallback(
    (r: TakeGravado) => {
      const t = tentativa.current;
      if (t) t.resolvido = true;
      const takes = projetoRef.current?.projeto.takes.filter((x) => x.line === r.take.line) ?? [];
      const numero = takes.some((x) => x.id === r.take.id) ? takes.findIndex((x) => x.id === r.take.id) + 1 : takes.length + 1;
      const falaIndice = falas.findIndex((f) => f.id === r.take.line) + 1;
      const novo = { nota: r.nota, numero, falaIndice, chave: ++contadorRetorno.current };
      setRetorno(novo);
      setUltimo(novo);
      if (r.nota.total >= 90) anunciar({ titulo: "Take excelente!", detalhe: `Fala ${falaIndice} · ${r.nota.total} pontos`, tom: "ciano" });
    },
    [falas, anunciar],
  );

  useEventoNucleo<EstadoGravacao>(
    (n, f) => n.aoEstadoGravacao(f),
    (e) => {
      if (!idsLocais.has(e.participante)) return;
      setEstado(e);
      if (e.fase === "erro" && e.mensagem) setAviso(e.mensagem);
      const t = tentativa.current;
      // parada automática no fim do pós-roll: busca o take gravado
      if (e.fase === "concluida" && t && !t.resolvido && !t.parando) {
        nucleo
          .pararGravacao(e.participante)
          .then(mostrarRetorno)
          .catch(() => undefined);
      }
    },
  );

  // retorno do take: aparece em até 1 s e some sozinho; não bloqueia nada (RF-EXP-05)
  useEffect(() => {
    if (!retorno) return;
    const el = seloRetornoRef.current;
    destacar(el);
    if (notaRef.current) animarNumero(notaRef.current, 0, retorno.nota.total, (v) => String(Math.round(v)), 0.5);
    const t = setTimeout(() => setRetorno((r) => (r?.chave === retorno.chave ? null : r)), 2600);
    return () => clearTimeout(t);
  }, [retorno]);

  // contagem 3-2-1 animada (antes da fala; nada é animado sobre o vídeo durante a fala)
  useEffect(() => {
    const el = contagemRef.current;
    if (!el || fase !== "contagem") return;
    const mm = comPreferencia(
      () => {
        gsap.fromTo(el, { scale: 1.8, opacity: 0 }, { scale: 1, opacity: 1, duration: 0.45, ease: CURVA.salto });
      },
      () => {
        gsap.fromTo(el, { opacity: 0 }, { opacity: 1, duration: 0.15 });
      },
    );
    return () => mm.revert();
  }, [fase, estado?.contagem]);

  // pulso do botão de gravar (fora do vídeo)
  useEffect(() => {
    const el = botaoRecRef.current;
    if (!el || !ocupado || movimentoReduzido()) return;
    const tl = gsap.to(el, { boxShadow: "0 0 0 14px rgba(255,106,43,0)", duration: 0.9, ease: CURVA.pulso, repeat: -1, startAt: { boxShadow: "0 0 0 0 rgba(255,106,43,0.55)" } });
    return () => {
      tl.kill();
      gsap.set(el, { clearProps: "boxShadow" });
    };
  }, [ocupado]);

  const irPara = useCallback(
    (novo: number) => {
      const f = falas[novo];
      if (!f || ocupado) return;
      setFalaId(f.id);
      setRetorno(null);
      void nucleo.posicionar(Math.max(0, f.start_ms - 2000)).catch(() => undefined);
    },
    [falas, ocupado, nucleo],
  );

  async function gravar(quem?: string) {
    if (!fala || !sessao || !p) return;
    if (ocupado) {
      await parar();
      return;
    }
    if (!dono) {
      setAviso(`Ninguém está dublando ${nomePersonagem(fala.character)}. Escolha "Gravar este" na faixa do personagem.`);
      return;
    }
    if (!donoLocal) {
      setAviso(`Esta fala é de outro jogador na rede.`);
      return;
    }
    if (quem && quem !== donoLocal.id) {
      // comando fora da vez (RF-LOC-05): nada é gravado
      sacudir(seloVezRef.current);
      setAviso(`É a vez de ${donoLocal.nome}.`);
      return;
    }
    setAviso(null);
    setRetorno(null);
    if (vivoRef.current) vivoRef.current.replaceChildren();
    let s = sessao;
    if (s.state === "character_selection" || s.state === "lobby") {
      const nova = await rodar(() => comecarGravacao(nucleo, s, p, excluidos));
      if (!nova) return;
      definirSessao(nova);
      s = nova;
    }
    tentativa.current = { participante: donoLocal.id, fala: fala.id, resolvido: false, parando: false };
    const ok = await rodar(() => nucleo.iniciarGravacao(donoLocal.id, fala.id));
    if (ok === undefined) tentativa.current = null;
  }

  async function parar() {
    const t = tentativa.current;
    if (!t) return;
    t.parando = true;
    const r = await rodar(() => nucleo.pararGravacao(t.participante));
    if (r) mostrarRetorno(r);
  }

  async function alternarPersonagem(personagem: string) {
    if (!sessao || !locais[0]) return;
    const eu = locais[0].id;
    const dono = sessao.assignments[personagem];
    const nova = await rodar(() =>
      dono === eu ? nucleo.comandoSessao(eu, cmd.liberar(personagem)) : pegarPersonagem(nucleo, sessao, eu, personagem, excluidos),
    );
    if (nova) definirSessao(nova);
  }

  async function editar(edicao: Edicao) {
    const r = await rodar(() => nucleo.aplicarEdicao(edicao));
    if (r) definirProjeto(r);
  }

  async function concluir() {
    if (!sessao) return;
    if (ocupado) await parar();
    const s = await rodar(() => concluirCena(nucleo, sessao, locais));
    if (!s) return;
    definirSessao(s);
    if (s.state === "results") navegar({ nome: "resultado" });
    else setAguardandoHost(true);
  }

  function tocarCena() {
    if (tocando) void rodar(() => nucleo.pausar());
    else if (fala) void rodar(() => nucleo.tocar(Math.max(0, fala.start_ms - 2000), fala.end_ms + 1000));
  }

  // atalhos: Espaço (J1) e Enter (J2) gravam; R / Backspace refazem; ← → mudam de fala
  useEffect(() => {
    const aoTeclar = (e: KeyboardEvent) => {
      if (emCampo(e.target) || e.ctrlKey || e.metaKey || e.altKey) return;
      const alvo = e.target as HTMLElement | null;
      const emOutroBotao = alvo instanceof HTMLElement && alvo.closest("button, [role=button], [role=tab]") && alvo !== botaoRecRef.current;
      const j1 = locais[0]?.id;
      const j2 = locais[1]?.id;
      if (e.key === " " && !emOutroBotao) {
        e.preventDefault();
        void gravar(modo === "mesmo_pc" ? j1 : undefined);
      } else if (e.key === "Enter" && modo === "mesmo_pc" && !emOutroBotao) {
        e.preventDefault();
        void gravar(j2);
      } else if (e.key.toLowerCase() === "r" && !ocupado) {
        void gravar(modo === "mesmo_pc" ? j1 : undefined);
      } else if (e.key === "Backspace" && modo === "mesmo_pc" && !ocupado) {
        e.preventDefault();
        void gravar(j2);
      } else if (e.key === "ArrowRight" && !emOutroBotao) irPara(indice + 1);
      else if (e.key === "ArrowLeft" && !emOutroBotao) irPara(indice - 1);
    };
    const aoSoltar = (e: KeyboardEvent) => {
      // evita que o Espaço "clique" no botão de gravar focado depois de já ter sido tratado
      if (e.key === " " && e.target === botaoRecRef.current) e.preventDefault();
    };
    window.addEventListener("keydown", aoTeclar);
    window.addEventListener("keyup", aoSoltar);
    return () => {
      window.removeEventListener("keydown", aoTeclar);
      window.removeEventListener("keyup", aoSoltar);
    };
  });

  if (!aberto || !p || !sessao || !modo) {
    return (
      <div className="tela tela--vazia">
        <header className="topo">
          <BotaoVoltar rotulo="Voltar ao início" aoClicar={() => navegar({ nome: "inicio" })} />
          <span className="topo__titulo">Estúdio</span>
        </header>
        <main className="vazio">
          <h1 className="titulo-secao">Nenhuma cena em gravação</h1>
          <p className="texto-suave">Escolha um modo de jogo na tela inicial.</p>
          <button type="button" className="botao botao--laranja" onClick={() => navegar({ nome: "inicio" })}>
            Ir para o início
          </button>
        </main>
      </div>
    );
  }

  const takeAtivo = fala ? p.active_takes[fala.id] : undefined;
  const minhas = falas.filter((f) => idsLocais.has(sessao.assignments[f.character] ?? ""));
  const todasGravadas = minhas.length > 0 && minhas.every((f) => p.active_takes[f.id]);
  const camadaDaFala = fala ? p.layers.find((l) => l.kind.type === "character" && l.kind.character === fala.character) : undefined;
  const corFala = fala ? corDoPersonagem(p, fala.character) : COR.laranja;
  const guia = p.layers.find((l) => l.kind.type === "original")?.clips[0];
  const fonteGuia = guia ? p.sources.find((s) => s.id === guia.source) : undefined;
  const takesAtivos = Object.values(p.active_takes)
    .map((id) => p.takes.find((t) => t.id === id))
    .filter((t): t is NonNullable<typeof t> => !!t);
  const tempoUltimo = ultimo ? tempoDaEntrada(ultimo.nota) : null;

  return (
    <div className="tela tela--estudio" ref={raiz}>
      <header className="topo">
        <BotaoVoltar rotulo="Voltar ao início" aoClicar={() => navegar({ nome: "inicio" })} />
        <div className="topo__bloco">
          <span className="topo__titulo">{p.name}</span>
          <span className="texto-suave texto-pequeno">Estúdio · {ROTULO_MODO[modo]}</span>
        </div>
        <span className="relogio mono" ref={relogioRef} aria-label="Tempo da cena">
          {relogioCurto(0, fps)}
        </span>
        <div className="caixa-mic">
          <Icone nome="microfone" tamanho={16} className="texto-suave" />
          <MedidorMic participante={participanteMedidor} />
          <span className="texto-suave texto-pequeno">{donoLocal ? donoLocal.nome : "Microfone"}</span>
        </div>
        {modo === "mesmo_pc" && donoLocal && (
          <span ref={seloVezRef} className="selo-vez" style={{ background: corDoJogador(indiceDono) }} aria-live="polite">
            Vez de: {donoLocal.nome} · {indiceDono === 0 ? "Espaço" : "Enter"}
          </span>
        )}
        <span className="topo__espaco" />
      </header>

      <div className="estudio__meio">
        <aside className="estudio__faixas" aria-label="Faixas da cena">
          <Rotulo>FAIXAS DA CENA</Rotulo>
          {p.layers.map((c, i) => {
            const personagem = c.kind.type === "character" ? c.kind.character : null;
            const donoFaixa = personagem ? sessao.assignments[personagem] : undefined;
            const minha = !!donoFaixa && idsLocais.has(donoFaixa);
            const cor = corDaCamada(p, c);
            const nomeDono = donoFaixa ? sessao.participants.find((x) => x.id === donoFaixa)?.name : undefined;
            return (
              <div key={c.id} className="faixa js-entrada" style={{ borderColor: minha ? cor : undefined }}>
                <div className="faixa__topo">
                  <span className="quadradinho" style={{ background: cor }} aria-hidden="true" />
                  <span className="faixa__nome">{c.name}</span>
                  <span className="mono texto-suave texto-mini">A{i + 1}</span>
                </div>
                <div className="faixa__botoes">
                  <button
                    type="button"
                    className={`botao-faixa${!c.muted ? " botao-faixa--ligado" : ""}`}
                    aria-pressed={!c.muted}
                    disabled={ocupado}
                    onClick={() => void editar({ type: "set_layer_mute", layer: c.id, muted: !c.muted })}
                  >
                    {personagem ? (c.muted ? "Ouvir guia: não" : "Ouvir guia: sim") : c.muted ? "Mudo" : "Volume: ligado"}
                  </button>
                  {personagem &&
                    (modo === "sozinho" ? (
                      <button
                        type="button"
                        className="botao-faixa botao-faixa--gravar"
                        style={minha ? { background: cor, borderColor: cor, color: COR.fundo } : undefined}
                        aria-pressed={minha}
                        disabled={ocupado}
                        onClick={() => void alternarPersonagem(personagem)}
                      >
                        {minha ? "Você grava" : "Gravar este"}
                      </button>
                    ) : (
                      <span className="faixa__dono">{nomeDono ? `${nomeDono} grava` : "Voz original"}</span>
                    ))}
                </div>
              </div>
            );
          })}
          <p className="texto-suave texto-pequeno">
            A voz original da faixa marcada para gravar fica muda enquanto você grava. Ative "Ouvir guia" para escutá-la antes da fala.
          </p>
        </aside>

        <section className="estudio__video" aria-label="Vídeo">
          <PreviaVideo projeto={aberto} rotuloVazio="QUADRO DO VÍDEO" className="video--estudio">
            {fase === "gravando" && (
              <div className="selo-gravando" role="status">
                ● GRAVANDO
              </div>
            )}
            {fase === "contagem" && estado?.contagem != null && (
              <div className="contagem" role="status" aria-live="assertive">
                <div ref={contagemRef} key={estado.contagem} className="contagem__numero">
                  {estado.contagem}
                </div>
              </div>
            )}
            {fala && (
              <div className="legenda">
                <span className="legenda__quem" style={{ color: corFala }}>
                  {nomePersonagem(fala.character).toUpperCase()} · FALA {indice + 1} DE {falas.length}
                  {takeAtivo ? ` · TAKE ${p.takes.filter((t) => t.line === fala.id).length}` : ""}
                </span>
                <span className="legenda__texto">{fala.text || "(fala sem texto)"}</span>
                <div className="barra">
                  <div ref={progressoRef} className="barra__preenchida" style={{ width: 0, background: corFala }} />
                </div>
              </div>
            )}
          </PreviaVideo>
          {retorno && !ocupado && (
            <div ref={seloRetornoRef} className="retorno" role="status" data-testid="retorno-take">
              <span className="retorno__rotulo">
                Fala {retorno.falaIndice} · take {retorno.numero}
              </span>
              <span className="retorno__nota" ref={notaRef}>
                {retorno.nota.total}
              </span>
              {tempoDaEntrada(retorno.nota) && <span className={`retorno__tempo retorno__tempo--${tempoDaEntrada(retorno.nota)!.replace(" ", "-")}`}>{tempoDaEntrada(retorno.nota)}</span>}
              <span className="retorno__dica">{retorno.nota.hint}</span>
            </div>
          )}
          <div className="transporte">
            <button type="button" className="botao-icone" aria-label="Fala anterior" onClick={() => irPara(indice - 1)} disabled={indice <= 0 || ocupado}>
              <Icone nome="anterior" />
            </button>
            <button type="button" className="botao-redondo botao-redondo--ciano botao-redondo--grande" aria-label={tocando ? "Pausar cena" : "Tocar cena"} onClick={tocarCena} disabled={ocupado}>
              <Icone nome={tocando ? "pausar" : "tocar"} tamanho={20} />
            </button>
            <button type="button" className="botao-icone" aria-label="Próxima fala" onClick={() => irPara(indice + 1)} disabled={indice >= falas.length - 1 || ocupado}>
              <Icone nome="proxima" />
            </button>
            <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => fala && void rodar(() => nucleo.ouvirOriginal(fala.id))} disabled={!fala || ocupado}>
              Ouvir original
            </button>
          </div>
          {proxima && (
            <p className="texto-suave texto-pequeno proxima">
              Próxima: {nomePersonagem(proxima.character)} — “{proxima.text}”
            </p>
          )}
          <Aviso texto={erro ?? aviso} aoFechar={() => (erro ? setErro(null) : setAviso(null))} />
        </section>

        <aside className="estudio__acoes" aria-label="Ações">
          <button
            ref={botaoRecRef}
            type="button"
            className={`botao-rec${ocupado ? " botao-rec--parar" : ""}`}
            onClick={() => void gravar()}
            disabled={!fala}
            aria-keyshortcuts={modo === "mesmo_pc" ? (indiceDono === 1 ? "Enter" : "Space") : "Space"}
          >
            <span className={`botao-rec__forma${ocupado ? " botao-rec__forma--quadrado" : ""}`} aria-hidden="true" />
            <span className="botao-rec__rotulo">{ocupado ? (fase === "contagem" ? "Cancelar" : "Parar") : `Gravar fala ${indice + 1}`}</span>
          </button>
          {ultimo && (
            <p className="ultimo-take" aria-live="polite">
              Último take: <strong>{ultimo.nota.total}</strong>
              {tempoUltimo ? ` · ${tempoUltimo}` : ""}
            </p>
          )}
          <button type="button" className="botao botao--contorno botao--alto" onClick={() => takeAtivo && void rodar(() => nucleo.ouvirTake(takeAtivo))} disabled={!takeAtivo || ocupado}>
            Ouvir take
          </button>
          <button type="button" className="botao botao--contorno botao--alto" onClick={() => void gravar()} disabled={!takeAtivo || ocupado}>
            Refazer fala
          </button>
          <button type="button" className="botao botao--contorno botao--alto" onClick={() => irPara(indice + 1)} disabled={indice >= falas.length - 1 || ocupado}>
            Próxima fala
          </button>
          <div className="cartao-prop cartao-prop--plano">
            <span className="rotulo">EFEITOS DE VOZ</span>
            {camadaDaFala ? (
              ORDEM_EFEITOS.map((tipo) => (
                <label key={tipo} className="efeito__linha">
                  <span>{NOME_EFEITO[tipo]}</span>
                  <input
                    type="checkbox"
                    className="interruptor"
                    checked={efeitoLigado(camadaDaFala.effects, tipo)}
                    disabled={ocupado}
                    onChange={(e) =>
                      void editar({
                        type: "set_layer_effects",
                        layer: camadaDaFala.id,
                        effects: alternarEfeito(camadaDaFala.effects, tipo, e.target.checked),
                      })
                    }
                  />
                </label>
              ))
            ) : (
              <span className="texto-suave texto-pequeno">Crie a camada deste personagem no editor para usar efeitos.</span>
            )}
          </div>
          <div className="estudio__fim">
            <button type="button" className={`botao botao--contorno botao--alto${todasGravadas ? " botao--destaque" : ""}`} onClick={() => navegar({ nome: "editor" })} disabled={ocupado}>
              Revisar no editor
            </button>
            <button type="button" className={`botao botao--claro botao--alto${todasGravadas ? " botao--destaque" : ""}`} onClick={concluir}>
              Concluir cena
            </button>
            {aguardandoHost && <p className="texto-suave texto-pequeno">Aguardando o anfitrião concluir a cena.</p>}
          </div>
        </aside>
      </div>

      <section className="lt-gravacao" aria-label="Linha do tempo de gravação">
        <div className="lt-gravacao__linha">
          <span className="texto-suave texto-pequeno">Falas</span>
          <div className="lt-gravacao__pista">
            {falas.map((f, i) => {
              const cor = corDoPersonagem(p, f.character);
              const atual = f.id === falaId;
              const feita = !!p.active_takes[f.id];
              return (
                <button
                  key={f.id}
                  type="button"
                  className={`fala-bloco${atual ? " fala-bloco--atual" : ""}${feita ? " fala-bloco--feita" : ""}`}
                  style={{ left: `${(f.start_ms / duracao) * 100}%`, width: `${((f.end_ms - f.start_ms) / duracao) * 100}%`, color: cor, borderColor: cor }}
                  onClick={() => irPara(i)}
                  disabled={ocupado}
                  aria-current={atual ? "true" : undefined}
                  aria-label={`Fala ${i + 1}, ${nomePersonagem(f.character)}${feita ? ", com take" : ", pendente"}`}
                >
                  F{i + 1} · {nomePersonagem(f.character)}
                </button>
              );
            })}
          </div>
        </div>
        <div className="lt-gravacao__linha">
          <span className="texto-suave texto-pequeno">Guia{fala ? ` · ${nomePersonagem(fala.character)} original` : ""}</span>
          <div className="lt-gravacao__onda lt-gravacao__onda--guia">
            {fonteGuia && guia && <FormaDeOnda fonte={fonteGuia.id} duracaoFonteMs={fonteGuia.duration_ms} inicioMs={0} duracaoMs={Math.min(fonteGuia.duration_ms, p.duration_ms)} cor={COR.laranja} />}
          </div>
        </div>
        <div className="lt-gravacao__linha">
          <span className="texto-pequeno negrito">Sua gravação</span>
          <div className="lt-gravacao__onda lt-gravacao__onda--sua">
            {takesAtivos.map((t) => {
              const fonte = p.sources.find((s) => s.id === t.source);
              const f = falas.find((x) => x.id === t.line);
              if (!fonte) return null;
              return (
                <div key={t.id} className="take-onda" style={{ left: `${(t.start_ms / duracao) * 100}%`, width: `${(t.duration_ms / duracao) * 100}%` }}>
                  <FormaDeOnda fonte={fonte.id} duracaoFonteMs={fonte.duration_ms} inicioMs={t.trim_in_ms} duracaoMs={t.duration_ms} cor={f ? corDoPersonagem(p, f.character) : COR.laranja} />
                </div>
              );
            })}
            <div ref={vivoRef} className="onda-viva" aria-hidden="true" />
          </div>
        </div>
        <div ref={cursorRef} className="lt-gravacao__cursor" aria-hidden="true" />
      </section>
    </div>
  );
}
