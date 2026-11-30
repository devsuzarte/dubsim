// Tela 5 · Resultado (design Resultado.dc.html): nota da cena, fala por fala, XP, desafios,
// exportar MP4, pacote .dub e próximos passos.
// Núcleo: resultadoCena, perfilAtual, exportarMp4 (+ aoExportacao), cancelarExportacao,
// exportarPacote, salvarProjeto, tocar, iniciarSessao (refazer no modo sozinho).
import { useEffect, useRef, useState } from "react";
import { useAcao, useApp, useEventoNucleo } from "../estado/contexto";
import { jogadoresDoModo } from "../estado/sessao";
import { animarNumero, destacar, useEntradaEscalonada } from "../animacao/ganchos";
import { Aviso, BotaoVoltar } from "../componentes/Basicos";
import { Icone } from "../componentes/Icone";
import { PreviaVideo } from "../componentes/PreviaVideo";
import type { ProgressoExportacao, ResultadoCena } from "../tipos/estudio";
import { corDaClassificacao, corDoPersonagem, COR } from "../util/cores";

const COMPONENTES: { chave: string; nome: string; dica: string }[] = [
  { chave: "sync", nome: "Sincronia", dica: "Quanto sua fala começou e terminou junto com a original." },
  { chave: "coverage", nome: "Cobertura", dica: "Quanto da janela da fala teve a sua voz." },
  { chave: "technical", nome: "Técnica", dica: "Volume estável, sem estourar nem sumir." },
];

const FASES: Record<string, string> = {
  mixando: "Mixando as vozes",
  codificando: "Codificando o vídeo",
  concluida: "Vídeo exportado",
  cancelada: "Exportação cancelada",
  erro: "A exportação falhou",
};

export function Resultado() {
  const app = useApp();
  const { nucleo, navegar, projeto, modo, perfil, recarregarPerfil, definirSessao, definirModo, anunciar } = app;
  const { rodar, erro, setErro, ocupado } = useAcao();
  const [r, setR] = useState<ResultadoCena | null>(null);
  const [exportacao, setExportacao] = useState<ProgressoExportacao | null>(null);
  const [incluirGravacoes, setIncluirGravacoes] = useState(false);
  const [pacoteSalvo, setPacoteSalvo] = useState<string | null>(null);
  const raiz = useRef<HTMLDivElement | null>(null);
  const notaRef = useRef<HTMLSpanElement | null>(null);
  const pontosRef = useRef<HTMLSpanElement | null>(null);
  const xpRef = useRef<HTMLSpanElement | null>(null);

  useEntradaEscalonada(raiz, ".js-entrada", [r !== null]);

  useEffect(() => {
    let vivo = true;
    void rodar(() => nucleo.resultadoCena()).then((res) => {
      if (!vivo || !res) return;
      setR(res);
      void recarregarPerfil();
      if (res.xp_ganho > 0) anunciar({ titulo: `+${res.xp_ganho} XP`, detalhe: "Resultado guardado no seu perfil", tom: "ciano" });
    });
    return () => {
      vivo = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [nucleo]);

  useEffect(() => {
    if (!r) return;
    destacar(notaRef.current);
    if (pontosRef.current) animarNumero(pontosRef.current, 0, r.nota);
    if (xpRef.current) animarNumero(xpRef.current, 0, r.xp_ganho, (v) => `+${Math.round(v)} XP`);
  }, [r]);

  useEventoNucleo<ProgressoExportacao>((n, f) => n.aoExportacao(f), setExportacao);

  const p = projeto?.projeto;
  const exportando = exportacao?.fase === "mixando" || exportacao?.fase === "codificando";
  const nomePersonagem = (id: string) => p?.characters.find((c) => c.id === id)?.name ?? id;
  const nomeParticipante = (id: string | null) =>
    id ? app.sessao?.participants.find((x) => x.id === id)?.name ?? id : "Sem take";

  async function exportarMp4() {
    if (exportando) {
      await rodar(() => nucleo.cancelarExportacao());
      return;
    }
    const destino = await rodar(() => nucleo.escolherDestino(p?.name ?? "dublagem", "mp4"));
    if (!destino) return;
    setExportacao({ fase: "mixando", fracao: 0, destino, mensagem: null });
    await rodar(() => nucleo.exportarMp4(destino));
  }

  async function exportarPacote() {
    const destino = await rodar(() => nucleo.escolherDestino(p?.name ?? "cena", "dub"));
    if (!destino) return;
    const ok = await rodar(async () => {
      await nucleo.exportarPacote(destino, incluirGravacoes);
      return true;
    });
    if (ok) {
      setPacoteSalvo(destino);
      anunciar({ titulo: "Pacote .dub criado", detalhe: "Mande para os amigos dublarem", tom: "laranja" });
    }
  }

  async function refazer(fala: string) {
    if (modo === "sozinho" || modo === null) {
      const jogadores = jogadoresDoModo("sozinho", perfil);
      const s = await rodar(() => nucleo.iniciarSessao("sozinho", jogadores));
      if (!s) return;
      definirSessao(s);
      definirModo("sozinho", jogadores);
      navegar({ nome: "estudio", fala });
      return;
    }
    navegar({ nome: "sala", aba: modo === "mesmo_pc" ? "local" : "lan" });
  }

  return (
    <div className="tela tela--resultado" ref={raiz}>
      <header className="topo">
        <BotaoVoltar rotulo="Voltar ao início" aoClicar={() => navegar({ nome: "inicio" })} />
        <span className="topo__titulo">{p ? `${p.name} · Resultado` : "Resultado"}</span>
        <span className="topo__espaco" />
      </header>

      <main className="resultado">
        <section className="resultado__principal">
          {!r && !erro && <p className="texto-suave">Calculando a nota…</p>}
          {r && (
            <>
              <div className="placar js-entrada">
                <div className="placar__nota">
                  <span className="sobretitulo sobretitulo--suave">NOTA DA CENA</span>
                  <span
                    ref={notaRef}
                    className="placar__classificacao"
                    style={{ color: corDaClassificacao(r.classificacao) }}
                    aria-label={`Classificação ${r.classificacao}`}
                  >
                    {r.classificacao}
                  </span>
                </div>
                <div className="placar__pontos">
                  <span className="placar__numero">
                    <span ref={pontosRef}>{r.nota}</span> pontos
                  </span>
                  <span className="placar__xp" ref={xpRef}>
                    +{r.xp_ganho} XP
                  </span>
                  {perfil && (
                    <span className="texto-suave texto-pequeno">
                      {perfil.nome} · nível {perfil.nivel}
                    </span>
                  )}
                </div>
              </div>

              <div className="componentes">
                {COMPONENTES.map((c) => {
                  const v = r.componentes[c.chave] ?? 0;
                  return (
                    <div key={c.chave} className="painel componente js-entrada">
                      <span className="texto-suave texto-pequeno">{c.nome}</span>
                      <span className="componente__valor">{v}%</span>
                      <div className="barra">
                        <div className="barra__preenchida" style={{ width: `${v}%`, background: v >= 70 ? COR.ciano : COR.laranja }} />
                      </div>
                      <span className="texto-suave texto-mini">{c.dica}</span>
                    </div>
                  );
                })}
              </div>

              <section className="painel js-entrada" aria-labelledby="titulo-falas">
                <h2 className="rotulo" id="titulo-falas">
                  FALA POR FALA
                </h2>
                <ul className="falas-resultado">
                  {r.falas.map((f, i) => (
                    <li key={f.fala} className="falas-resultado__item">
                      <span className="mono texto-suave">F{i + 1}</span>
                      <span className="negrito" style={{ color: corDoPersonagem(p, f.personagem) }}>
                        {nomePersonagem(f.personagem)}
                      </span>
                      <span className="texto-suave falas-resultado__quem">
                        {nomeParticipante(f.participante)}
                        {f.nota?.hint ? ` · ${f.nota.hint}` : ""}
                      </span>
                      <span className="falas-resultado__nota">{f.nota ? f.nota.total : "—"}</span>
                      <button type="button" className="link" onClick={() => void refazer(f.fala)}>
                        Refazer fala
                      </button>
                    </li>
                  ))}
                </ul>
              </section>

              {r.desafios.length > 0 && (
                <section className="painel js-entrada" aria-labelledby="titulo-desafios">
                  <h2 className="rotulo" id="titulo-desafios">
                    DESAFIOS
                  </h2>
                  <ul className="desafios">
                    {r.desafios.map((d) => (
                      <li key={d.id} className={`desafios__item${d.concluido ? " desafios__item--feito" : ""}`}>
                        <span aria-hidden="true">{d.concluido ? "✓" : "○"}</span>
                        {d.nome}
                        <span className="sr-only">{d.concluido ? " (cumprido)" : " (não cumprido)"}</span>
                      </li>
                    ))}
                  </ul>
                </section>
              )}
            </>
          )}
          <Aviso texto={erro} aoFechar={() => setErro(null)} />
        </section>

        <aside className="resultado__lateral">
          {projeto && (
            <PreviaVideo projeto={projeto} rotuloVazio="CENA DUBLADA" className="video--resultado">
              <button
                type="button"
                className="botao-redondo botao-redondo--claro botao-redondo--grande video__tocar"
                aria-label="Assistir à cena dublada"
                onClick={() => void rodar(() => nucleo.tocar(0))}
              >
                <Icone nome="tocar" tamanho={20} />
              </button>
            </PreviaVideo>
          )}
          <button type="button" className="botao botao--laranja botao--grande" onClick={exportarMp4} disabled={!p?.video}>
            {exportando ? "Cancelar exportação" : "Exportar MP4 para o PC"}
          </button>
          {exportacao && (
            <div className="painel progresso-exportacao" role="status" aria-live="polite">
              <div className="progresso-exportacao__topo">
                <span>{FASES[exportacao.fase] ?? exportacao.fase}</span>
                {exportando && <span className="mono">{Math.round(exportacao.fracao * 100)}%</span>}
              </div>
              <div className="barra">
                <div className="barra__preenchida" style={{ width: `${Math.round(exportacao.fracao * 100)}%` }} />
              </div>
              {exportacao.fase === "concluida" && <span className="texto-suave texto-mini">{exportacao.destino}</span>}
              {exportacao.mensagem && <span className="texto-erro texto-mini">{exportacao.mensagem}</span>}
            </div>
          )}
          <div className="painel pacote">
            <span className="negrito">Pacote .dub</span>
            <span className="texto-suave texto-pequeno">
              Um arquivo só com o vídeo, as camadas e as falas. É o que você manda para os amigos dublarem.
            </span>
            <label className="efeito__linha">
              <span>Incluir minhas gravações</span>
              <input type="checkbox" className="interruptor" checked={incluirGravacoes} onChange={(e) => setIncluirGravacoes(e.target.checked)} />
            </label>
            <button type="button" className="botao botao--contorno" onClick={exportarPacote} disabled={!p || ocupado}>
              Exportar pacote .dub
            </button>
            {pacoteSalvo && <span className="texto-suave texto-mini">Salvo em {pacoteSalvo}</span>}
          </div>
          <button type="button" className="botao botao--contorno botao--alto" onClick={() => void rodar(() => nucleo.salvarProjeto())} disabled={!p}>
            Salvar projeto
          </button>
          <button type="button" className="botao botao--contorno botao--alto" onClick={() => navegar({ nome: "editor" })} disabled={!p}>
            Ajustar no editor
          </button>
          <button type="button" className="botao botao--contorno botao--alto" onClick={() => navegar({ nome: "sala", aba: "lan" })}>
            Jogar com amigos nesta cena
          </button>
          <button type="button" className="botao botao--fantasma botao--alto" onClick={() => navegar({ nome: "inicio" })}>
            Voltar ao início
          </button>
        </aside>
      </main>
    </div>
  );
}
