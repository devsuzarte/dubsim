// Painel direito do editor: propriedades do que está selecionado (clipe, camada, fala, take),
// efeitos de voz da camada ou do take (RF-FX), e "Marcar fala" (RF-EDT-14).
// Cada controle envia uma `Edicao`; o painel mostra sempre o projeto devolvido pelo núcleo.
import { useEffect, useRef, useState } from "react";
import { Deslizante, Rotulo } from "../../componentes/Basicos";
import type { CadeiaEfeitos, Edicao, Projeto, ProjetoAberto, TipoCamada } from "../../tipos/projeto";
import { COR, corDaCamada, corDoPersonagem } from "../../util/cores";
import {
  NOME_EFEITO,
  ORDEM_EFEITOS,
  TONICAS,
  alternarEfeito,
  efeitoDoTipo,
  trocarParametros,
  type TipoEfeito,
} from "../../util/efeitos";
import { mmss } from "../../util/formato";
import { idCurtoDaCamada } from "./LinhaDoTempo";
import type { Ferramenta, Intervalo, Selecao } from "./tipos";

interface Props {
  aberto: ProjetoAberto;
  selecao: Selecao;
  intervalo: Intervalo | null;
  ferramenta: Ferramenta;
  aoEditar: (e: Edicao) => Promise<boolean>;
  aoSelecionar: (s: Selecao) => void;
  aoLimparIntervalo: () => void;
  aoOuvirTake: (take: string) => void;
  /** Regravar fica no Estúdio; o editor não leva a ele (edição e dublagem separadas). */
  aoRegravar?: (fala: string) => void;
}

function valorDoTipo(kind: TipoCamada): string {
  return kind.type === "character" ? `personagem:${kind.character}` : kind.type;
}

function tipoDoValor(v: string): TipoCamada {
  if (v.startsWith("personagem:")) return { type: "character", character: v.slice("personagem:".length) };
  return v === "original" ? { type: "original" } : { type: "background" };
}

export function PainelPropriedades(props: Props) {
  const { aberto, selecao, ferramenta } = props;
  const p = aberto.projeto;
  const volumeRef = useRef<HTMLDivElement | null>(null);
  const efeitosRef = useRef<HTMLDivElement | null>(null);

  // As ferramentas Volume (G) e Efeito (E) levam o foco ao controle correspondente.
  useEffect(() => {
    const alvo = ferramenta === "volume" ? volumeRef.current : ferramenta === "efeito" ? efeitosRef.current : null;
    alvo?.querySelector<HTMLElement>("input, select, button")?.focus();
    alvo?.scrollIntoView?.({ block: "nearest" });
  }, [ferramenta, selecao]);

  const camadaSel =
    selecao?.tipo === "clipe" || selecao?.tipo === "camada" ? p.layers.find((l) => l.id === selecao.camada) : undefined;
  const clipeSel = selecao?.tipo === "clipe" ? camadaSel?.clips.find((k) => k.id === selecao.clipe) : undefined;
  const falaSel = selecao?.tipo === "fala" ? p.lines.find((l) => l.id === selecao.fala) : undefined;
  const takeSel = selecao?.tipo === "take" ? p.takes.find((t) => t.id === selecao.take) : undefined;

  return (
    <div className="propriedades">
      {!selecao && (
        <>
          <Rotulo>SELEÇÃO</Rotulo>
          <p className="texto-suave texto-pequeno">
            Clique num clipe, numa camada, numa fala ou num take da linha do tempo para ver e ajustar.
          </p>
        </>
      )}

      {camadaSel && (
        <>
          <Rotulo>{clipeSel ? "CLIPE SELECIONADO" : "CAMADA SELECIONADA"}</Rotulo>
          <div className="cartao-prop" style={{ borderColor: corDaCamada(p, camadaSel) }} ref={volumeRef}>
            <div className="cartao-prop__topo">
              <span className="quadradinho" style={{ background: corDaCamada(p, camadaSel) }} aria-hidden="true" />
              <span className="cartao-prop__titulo">
                {idCurtoDaCamada(p, camadaSel.id)} · {camadaSel.name}
                {clipeSel && ` · ${mmss(clipeSel.start_ms)}–${mmss(clipeSel.start_ms + clipeSel.duration_ms)}`}
              </span>
            </div>
            {clipeSel && (
              <Deslizante
                rotulo="Volume do clipe"
                valor={clipeSel.gain_db}
                min={-24}
                max={6}
                passo={0.5}
                aoConfirmar={(v) =>
                  void props.aoEditar({ type: "set_clip_gain", layer: camadaSel.id, clip: clipeSel.id, gain_db: v })
                }
              />
            )}
            <Deslizante
              rotulo="Volume da camada"
              valor={camadaSel.volume_db}
              min={-24}
              max={6}
              passo={0.5}
              aoConfirmar={(v) => void props.aoEditar({ type: "set_layer_volume", layer: camadaSel.id, volume_db: v })}
            />
            <label className="campo">
              <span className="campo__rotulo">Personagem da camada</span>
              <select
                className="selecao"
                value={valorDoTipo(camadaSel.kind)}
                onChange={(e) =>
                  void props.aoEditar({ type: "set_layer_kind", layer: camadaSel.id, kind: tipoDoValor(e.target.value) })
                }
              >
                {p.characters.map((c) => (
                  <option key={c.id} value={`personagem:${c.id}`}>
                    {c.name}
                  </option>
                ))}
                <option value="background">Fundo (sem personagem)</option>
                <option value="original">Áudio original</option>
              </select>
            </label>
            {!clipeSel && <RenomearCamada camadaId={camadaSel.id} nome={camadaSel.name} aoEditar={props.aoEditar} />}
            {!clipeSel && (
              <button
                type="button"
                className="botao botao--perigo botao--pequeno"
                onClick={async () => {
                  if (await props.aoEditar({ type: "delete_layer", layer: camadaSel.id })) props.aoSelecionar(null);
                }}
              >
                Excluir camada
              </button>
            )}
          </div>
          <div ref={efeitosRef}>
            <Efeitos
              titulo="EFEITOS DA CAMADA"
              cadeia={camadaSel.effects}
              aoMudar={(c) => props.aoEditar({ type: "set_layer_effects", layer: camadaSel.id, effects: c })}
            />
          </div>
        </>
      )}

      {falaSel && <PainelFala {...props} projeto={p} falaId={falaSel.id} />}

      {takeSel && (
        <>
          <Rotulo>TAKE SELECIONADO</Rotulo>
          <PainelTake {...props} projeto={p} takeId={takeSel.id} volumeRef={volumeRef} />
          <div ref={efeitosRef}>
            <Efeitos
              titulo="EFEITOS DO TAKE"
              cadeia={takeSel.effects}
              aoMudar={(c) => props.aoEditar({ type: "set_take_effects", take: takeSel.id, effects: c })}
            />
          </div>
        </>
      )}

      <MarcarFala {...props} projeto={p} />
    </div>
  );
}

function RenomearCamada({ camadaId, nome, aoEditar }: { camadaId: string; nome: string; aoEditar: Props["aoEditar"] }) {
  const [texto, setTexto] = useState(nome);
  useEffect(() => setTexto(nome), [nome]);
  const confirmar = () => {
    const t = texto.trim();
    if (t && t !== nome) void aoEditar({ type: "rename_layer", layer: camadaId, name: t });
    else setTexto(nome);
  };
  return (
    <label className="campo">
      <span className="campo__rotulo">Nome da camada</span>
      <input
        className="entrada"
        value={texto}
        onChange={(e) => setTexto(e.target.value)}
        onBlur={confirmar}
        onKeyDown={(e) => e.key === "Enter" && confirmar()}
      />
    </label>
  );
}

function PainelFala({ projeto, falaId, aoEditar, aoSelecionar, aoRegravar }: Props & { projeto: Projeto; falaId: string }) {
  const fala = projeto.lines.find((l) => l.id === falaId)!;
  const [texto, setTexto] = useState(fala.text);
  useEffect(() => setTexto(fala.text), [fala.text]);
  const indice = projeto.lines.indexOf(fala) + 1;
  const cor = corDoPersonagem(projeto, fala.character);
  const atualizar = (parcial: Partial<{ character: string; text: string }>) =>
    aoEditar({
      type: "update_line",
      line: fala.id,
      character: parcial.character ?? fala.character,
      start_ms: fala.start_ms,
      end_ms: fala.end_ms,
      text: parcial.text ?? fala.text,
    });
  return (
    <>
      <Rotulo>FALA SELECIONADA</Rotulo>
      <div className="cartao-prop" style={{ borderColor: cor }}>
        <div className="cartao-prop__topo">
          <span className="quadradinho" style={{ background: cor }} aria-hidden="true" />
          <span className="cartao-prop__titulo">
            F{indice} · {mmss(fala.start_ms)}–{mmss(fala.end_ms)}
          </span>
        </div>
        <label className="campo">
          <span className="campo__rotulo">Personagem</span>
          <select className="selecao" value={fala.character} onChange={(e) => void atualizar({ character: e.target.value })}>
            {projeto.characters.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>
        </label>
        <label className="campo">
          <span className="campo__rotulo">Texto da fala</span>
          <textarea
            className="entrada entrada--texto"
            rows={2}
            value={texto}
            onChange={(e) => setTexto(e.target.value)}
            onBlur={() => texto !== fala.text && void atualizar({ text: texto })}
          />
        </label>
        <div className="linha-botoes">
          {aoRegravar && (
            <button type="button" className="botao botao--ciano botao--pequeno" onClick={() => aoRegravar(fala.id)}>
              Regravar fala
            </button>
          )}
          <button
            type="button"
            className="botao botao--perigo botao--pequeno"
            onClick={async () => {
              if (await aoEditar({ type: "delete_line", line: fala.id })) aoSelecionar(null);
            }}
          >
            Excluir fala
          </button>
        </div>
      </div>
    </>
  );
}

function PainelTake({
  projeto,
  takeId,
  aoEditar,
  aoOuvirTake,
  volumeRef,
}: Props & { projeto: Projeto; takeId: string; volumeRef: React.RefObject<HTMLDivElement | null> }) {
  const take = projeto.takes.find((t) => t.id === takeId)!;
  const fala = projeto.lines.find((l) => l.id === take.line);
  const doMesmo = projeto.takes.filter((t) => t.line === take.line);
  const cor = fala ? corDoPersonagem(projeto, fala.character) : COR.secundario;
  const ativo = fala ? projeto.active_takes[fala.id] : undefined;
  return (
    <div className="cartao-prop" style={{ borderColor: cor }} ref={volumeRef}>
      <div className="cartao-prop__topo">
        <span className="quadradinho" style={{ background: cor }} aria-hidden="true" />
        <span className="cartao-prop__titulo">
          F{fala ? projeto.lines.indexOf(fala) + 1 : "?"} · take {doMesmo.indexOf(take) + 1}
          {take.score && ` · nota ${take.score.total}`}
        </span>
      </div>
      <Deslizante
        rotulo="Volume do take"
        valor={take.gain_db}
        min={-24}
        max={6}
        passo={0.5}
        aoConfirmar={(v) => void aoEditar({ type: "set_take_gain", take: take.id, gain_db: v })}
      />
      <p className="texto-suave texto-pequeno">Use ← e → para mover 10 ms (Shift: 100 ms).</p>
      <ul className="lista-takes" aria-label="Takes desta fala">
        {doMesmo.map((t, i) => (
          <li key={t.id} className="lista-takes__item">
            <span>
              Take {i + 1}
              {t.score ? ` · ${t.score.total}` : ""}
              {t.id === ativo ? " · ativo" : ""}
            </span>
            <span className="linha-botoes">
              <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => aoOuvirTake(t.id)}>
                Ouvir
              </button>
              {fala && t.id !== ativo && (
                <button
                  type="button"
                  className="botao botao--ciano botao--pequeno"
                  onClick={() => void aoEditar({ type: "set_active_take", line: fala.id, take: t.id })}
                >
                  Usar este
                </button>
              )}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}

function Efeitos({ titulo, cadeia, aoMudar }: { titulo: string; cadeia: CadeiaEfeitos; aoMudar: (c: CadeiaEfeitos) => Promise<boolean> }) {
  return (
    <section className="cartao-prop cartao-prop--plano" aria-label={titulo.toLowerCase()}>
      <span className="rotulo">{titulo}</span>
      {ORDEM_EFEITOS.map((tipo) => (
        <Efeito key={tipo} tipo={tipo} cadeia={cadeia} aoMudar={aoMudar} />
      ))}
    </section>
  );
}

function Efeito({ tipo, cadeia, aoMudar }: { tipo: TipoEfeito; cadeia: CadeiaEfeitos; aoMudar: (c: CadeiaEfeitos) => Promise<boolean> }) {
  const e = efeitoDoTipo(cadeia, tipo);
  const ligado = !!e && !e.bypass;
  return (
    <div className="efeito">
      <label className="efeito__linha">
        <span>{NOME_EFEITO[tipo]}</span>
        <span className="efeito__estado" style={{ color: ligado ? COR.ciano : COR.secundario }}>
          {ligado ? "Ligado" : "Desligado"}
        </span>
        <input
          type="checkbox"
          className="interruptor"
          checked={ligado}
          onChange={(ev) => void aoMudar(alternarEfeito(cadeia, tipo, ev.target.checked))}
          aria-label={`${NOME_EFEITO[tipo]}: ${ligado ? "ligado" : "desligado"}`}
        />
      </label>
      {ligado && e?.tipo === "autotune" && (
        <div className="efeito__parametros">
          <label className="campo campo--linha">
            <span className="campo__rotulo">Tônica</span>
            <select
              className="selecao"
              value={e.parametros.tonica}
              onChange={(ev) => void aoMudar(trocarParametros(cadeia, "autotune", { tonica: ev.target.value as typeof e.parametros.tonica }))}
            >
              {TONICAS.map((t) => (
                <option key={t.valor} value={t.valor}>
                  {t.nome}
                </option>
              ))}
            </select>
          </label>
          <label className="campo campo--linha">
            <span className="campo__rotulo">Escala</span>
            <select
              className="selecao"
              value={e.parametros.escala}
              onChange={(ev) =>
                void aoMudar(trocarParametros(cadeia, "autotune", { escala: ev.target.value as typeof e.parametros.escala }))
              }
            >
              <option value="maior">Maior</option>
              <option value="menor">Menor</option>
              <option value="cromatica">Cromática</option>
            </select>
          </label>
          <Deslizante
            rotulo="Velocidade da correção"
            valor={e.parametros.velocidade}
            min={0}
            max={1}
            passo={0.05}
            formatar={(v) => `${Math.round(v * 100)}%`}
            aoConfirmar={(v) => void aoMudar(trocarParametros(cadeia, "autotune", { velocidade: v }))}
          />
        </div>
      )}
      {ligado && e?.tipo === "compressor" && (
        <div className="efeito__parametros">
          <Deslizante
            rotulo="Limiar"
            valor={e.parametros.limiar_db}
            min={-60}
            max={0}
            passo={1}
            aoConfirmar={(v) => void aoMudar(trocarParametros(cadeia, "compressor", { limiar_db: v }))}
          />
          <Deslizante
            rotulo="Razão"
            valor={e.parametros.razao}
            min={1}
            max={20}
            passo={0.5}
            formatar={(v) => `${v.toLocaleString("pt-BR")}:1`}
            aoConfirmar={(v) => void aoMudar(trocarParametros(cadeia, "compressor", { razao: v }))}
          />
        </div>
      )}
      {ligado && e?.tipo === "reverb" && (
        <div className="efeito__parametros">
          <Deslizante
            rotulo="Tamanho da sala"
            valor={e.parametros.tamanho}
            min={0}
            max={1}
            passo={0.05}
            formatar={(v) => `${Math.round(v * 100)}%`}
            aoConfirmar={(v) => void aoMudar(trocarParametros(cadeia, "reverb", { tamanho: v }))}
          />
          <Deslizante
            rotulo="Mistura"
            valor={e.parametros.mistura}
            min={0}
            max={1}
            passo={0.05}
            formatar={(v) => `${Math.round(v * 100)}%`}
            aoConfirmar={(v) => void aoMudar(trocarParametros(cadeia, "reverb", { mistura: v }))}
          />
        </div>
      )}
    </div>
  );
}

/** "Marcar fala" a partir do trecho selecionado, do clipe selecionado ou da fala atual. */
function MarcarFala({ projeto, selecao, intervalo, aoEditar, aoLimparIntervalo, aoSelecionar }: Props & { projeto: Projeto }) {
  const camadaId = intervalo?.camada ?? (selecao?.tipo === "clipe" ? selecao.camada : undefined);
  const camada = camadaId ? projeto.layers.find((l) => l.id === camadaId) : undefined;
  const clipe = selecao?.tipo === "clipe" ? camada?.clips.find((k) => k.id === selecao.clipe) : undefined;
  const inicio = intervalo?.inicio ?? clipe?.start_ms;
  const fim = intervalo?.fim ?? (clipe ? clipe.start_ms + clipe.duration_ms : undefined);
  const personagemDaCamada = camada?.kind.type === "character" ? camada.kind.character : undefined;
  const [personagem, setPersonagem] = useState<string>(personagemDaCamada ?? projeto.characters[0]?.id ?? "");
  const [texto, setTexto] = useState("");
  useEffect(() => {
    if (personagemDaCamada) setPersonagem(personagemDaCamada);
    else if (!projeto.characters.some((c) => c.id === personagem)) setPersonagem(projeto.characters[0]?.id ?? "");
  }, [personagemDaCamada, projeto.characters, personagem]);

  if (inicio === undefined || fim === undefined) return null;
  const marcar = async () => {
    const ok = await aoEditar({
      type: "add_line",
      character: personagem,
      start_ms: Math.round(inicio),
      end_ms: Math.round(fim),
      text: texto.trim(),
    });
    if (ok) {
      setTexto("");
      aoLimparIntervalo();
    }
  };
  return (
    <>
      <Rotulo>MARCAR FALA</Rotulo>
      <div className="cartao-prop cartao-prop--plano">
        <span className="texto-pequeno">
          Trecho {mmss(inicio)} – {mmss(fim)}
        </span>
        {projeto.characters.length === 0 ? (
          <p className="texto-suave texto-pequeno">Crie um personagem em "Nova camada de personagem" para marcar falas.</p>
        ) : (
          <>
            <label className="campo">
              <span className="campo__rotulo">Personagem</span>
              <select className="selecao" value={personagem} onChange={(e) => setPersonagem(e.target.value)}>
                {projeto.characters.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="campo">
              <span className="campo__rotulo">Texto da fala</span>
              <input className="entrada" value={texto} onChange={(e) => setTexto(e.target.value)} placeholder="O que o personagem diz" />
            </label>
            <div className="linha-botoes">
              <button type="button" className="botao botao--laranja botao--pequeno" onClick={marcar} disabled={!personagem}>
                Marcar fala
              </button>
              {intervalo && (
                <button
                  type="button"
                  className="botao botao--contorno botao--pequeno"
                  onClick={() => {
                    aoLimparIntervalo();
                    aoSelecionar(null);
                  }}
                >
                  Limpar trecho
                </button>
              )}
            </div>
          </>
        )}
      </div>
    </>
  );
}
