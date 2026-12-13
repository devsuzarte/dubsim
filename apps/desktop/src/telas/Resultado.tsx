// Tela 5 · Estreia e nota da cena (revisão de 30/11/2026).
// 1) Estreia: quando todos concluem (ou o jogador sozinho clica em Concluir) a sessão entra em
//    revisão e a cena dublada toca para todos ao mesmo tempo (comando play_premiere; cada
//    aumento de `premiere_plays` toca do início). Dá para maximizar e rever.
// 2) Nota: depois da primeira exibição, cada jogador clica em "Ver resultado"
//    (ready_for_results); a nota aparece quando todos clicarem (estado results).
// Salvar = só o vídeo final (MP4). Sem pacote .dub e sem voltar ao editor aqui.
// Revisão de 01/12/2026: sem XP/nível; com amigos, "Voltar ao lobby" (todos voltam para a
// sala do anfitrião, rodada do zero) e "Sair da sala".
import { useEffect, useRef, useState } from "react";
import { useAcao, useApp, useEventoNucleo } from "../estado/contexto";
import { cmd, jogadoresDoModo, prepararSozinho } from "../estado/sessao";
import { useQuadroDoRelogio } from "../estado/relogio";
import { animarNumero, destacar, useEntradaEscalonada } from "../animacao/ganchos";
import { BotaoVoltar } from "../componentes/Basicos";
import { Icone } from "../componentes/Icone";
import { PreviaVideo } from "../componentes/PreviaVideo";
import { useSairDaSala } from "../componentes/SairDaSala";
import type { ProgressoExportacao, ResultadoCena } from "../tipos/estudio";
import { corDaClassificacao, corDoPersonagem, COR } from "../util/cores";
import { tr } from "../i18n";

const COMPONENTES: { chave: string; nome: string; dica: string }[] = [
  { chave: "sync", nome: "Sincronia", dica: "Quanto sua fala começou e terminou junto com a original." },
  { chave: "coverage", nome: "Cobertura", dica: "Quanto da janela da fala teve a sua voz." },
  { chave: "technical", nome: "Técnica", dica: "Volume estável, sem estourar nem sumir." },
];

const FASES: Record<string, string> = {
  mixando: "Mixando as vozes",
  codificando: "Codificando o vídeo",
  concluida: "Vídeo salvo",
  cancelada: "Cancelado",
  erro: "Não foi possível salvar o vídeo",
};

export function Resultado() {
  const app = useApp();
  const { nucleo, navegar, projeto, sessao, modo, locais, perfil, recarregarPerfil, definirSessao, definirModo } = app;
  const { rodar, erro, ocupado } = useAcao();
  const { pedirSair, popup: popupSair } = useSairDaSala();
  const [r, setR] = useState<ResultadoCena | null>(null);
  const [exportacao, setExportacao] = useState<ProgressoExportacao | null>(null);
  const [tocando, setTocando] = useState(false);
  const [assistiu, setAssistiu] = useState(false);
  const [maximizado, setMaximizado] = useState(false);
  const raiz = useRef<HTMLDivElement | null>(null);
  const palco = useRef<HTMLDivElement | null>(null);
  const notaRef = useRef<HTMLSpanElement | null>(null);
  const pontosRef = useRef<HTMLSpanElement | null>(null);
  const exibicoesVistas = useRef(0);
  const estavaTocando = useRef(false);

  const fase: "estreia" | "nota" = sessao?.state === "review" ? "estreia" : "nota";
  const p = projeto?.projeto;

  useEntradaEscalonada(raiz, ".js-entrada", [fase, r !== null]);

  // Estreia para todos: cada aumento do contador toca a cena do início, em todos os PCs.
  const exibicoes = sessao?.premiere_plays ?? 0;
  useEffect(() => {
    if (exibicoes > exibicoesVistas.current) {
      exibicoesVistas.current = exibicoes;
      void rodar(() => nucleo.tocar(0, null));
    }
  }, [exibicoes, nucleo, rodar]);

  // "Ver resultado" libera depois que a cena tocou uma vez até parar.
  useQuadroDoRelogio(nucleo, (_ms, t) => {
    if (estavaTocando.current && !t) setAssistiu(true);
    estavaTocando.current = t;
    setTocando((v) => (v === t ? v : t));
  });

  // A nota só é calculada (e registrada no perfil) na fase da nota.
  useEffect(() => {
    if (fase !== "nota" || r) return;
    let vivo = true;
    void rodar(() => nucleo.resultadoCena()).then((res) => {
      if (!vivo || !res) return;
      setR(res);
      void recarregarPerfil();
    });
    return () => {
      vivo = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fase, nucleo]);

  useEffect(() => {
    if (!r) return;
    destacar(notaRef.current);
    if (pontosRef.current) animarNumero(pontosRef.current, 0, r.nota);
  }, [r]);

  useEventoNucleo<ProgressoExportacao>((n, f) => n.aoExportacao(f), setExportacao);

  // maximizar: tela cheia de verdade quando o sistema deixa; senão, ocupa a janela
  useEffect(() => {
    const sair = () => {
      if (!document.fullscreenElement) setMaximizado(false);
    };
    document.addEventListener("fullscreenchange", sair);
    return () => document.removeEventListener("fullscreenchange", sair);
  }, []);
  useEffect(() => {
    if (!maximizado) return;
    const tecla = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMaximizado(false);
    };
    window.addEventListener("keydown", tecla);
    return () => window.removeEventListener("keydown", tecla);
  }, [maximizado]);

  function alternarMaximizado() {
    if (maximizado) {
      if (document.fullscreenElement) void document.exitFullscreen?.().catch(() => undefined);
      setMaximizado(false);
      return;
    }
    setMaximizado(true);
    void palco.current?.requestFullscreen?.().catch(() => undefined);
  }

  const exportando = exportacao?.fase === "mixando" || exportacao?.fase === "codificando";
  const nomePersonagem = (id: string) => p?.characters.find((c) => c.id === id)?.name ?? id;
  const nomeParticipante = (id: string | null) => (id ? sessao?.participants.find((x) => x.id === id)?.name ?? id : tr("Sem take"));
  const participantes = sessao?.participants.length ?? 1;
  const prontos = sessao?.ready_for_results.length ?? 0;
  const meusNaSessao = locais.filter((j) => sessao?.participants.some((x) => x.id === j.id));
  const jaPedi = meusNaSessao.length > 0 && meusNaSessao.every((j) => sessao?.ready_for_results.includes(j.id));
  const comAmigos = participantes > 1;
  // espectador: assiste à estreia e vê a nota quando os dubladores pedirem
  const souEspectador =
    !!sessao && locais.length > 0 && locais.every((j) => (sessao.spectators ?? []).some((x) => x.id === j.id));
  const emSala = modo === "lan_host" || modo === "mesmo_pc";
  const souHost = !!sessao && locais.some((j) => j.id === sessao.host);

  // o anfitrião abriu a próxima rodada (ou trocou a cena): todos voltam para a sala dele
  useEffect(() => {
    if (modo === "lan_host" && sessao && (sessao.state === "character_selection" || sessao.state === "lobby")) {
      navegar({ nome: "sala", aba: "amigos" });
    }
  }, [modo, sessao, navegar]);

  function rever() {
    if (tocando) {
      void rodar(() => nucleo.pausar());
      return;
    }
    // revisão em grupo: toca para todos; sem sessão, só aqui
    const quem = meusNaSessao[0];
    if (sessao && quem && (sessao.state === "review" || sessao.state === "results")) {
      void rodar(() => nucleo.comandoSessao(quem.id, cmd.tocarEstreia())).then((s) => s && definirSessao(s));
    } else {
      void rodar(() => nucleo.tocar(0, null));
    }
  }

  async function verResultado() {
    if (!sessao) return;
    let s = sessao;
    for (const j of meusNaSessao) {
      if (s.state !== "review" || s.ready_for_results.includes(j.id)) continue;
      const nova = await rodar(() => nucleo.comandoSessao(j.id, cmd.verResultado()));
      if (!nova) return;
      s = nova;
    }
    if (tocando) void nucleo.pausar().catch(() => undefined);
    definirSessao(s);
  }

  async function salvarVideo() {
    if (exportando) {
      await rodar(() => nucleo.cancelarExportacao());
      return;
    }
    const destino = await rodar(() => nucleo.escolherDestino(p?.name ?? "dublagem", "mp4"));
    if (!destino) return;
    setExportacao({ fase: "mixando", fracao: 0, destino, mensagem: null });
    await rodar(() => nucleo.exportarMp4(destino));
  }

  async function voltarAoLobby() {
    if (sessao && souHost && sessao.state === "results") {
      const s = await rodar(() => nucleo.comandoSessao(sessao.host, { type: "new_round" }));
      if (!s) return;
      definirSessao(s);
    }
    navegar({ nome: "sala", aba: "amigos" });
  }


  async function dublarDeNovo() {
    if (!p) return;
    // nova rodada: começa do zero (o núcleo descarta as gravações anteriores)
    const jogadores = jogadoresDoModo("sozinho", perfil);
    const s = await rodar(async () => prepararSozinho(nucleo, await nucleo.iniciarSessao("sozinho", jogadores), p, jogadores[0]!.id));
    if (!s) return;
    definirSessao(s);
    definirModo("sozinho", jogadores);
    navegar({ nome: "estudio" });
  }

  const video = projeto && (
    <div ref={palco} className={`estreia__palco${maximizado ? " estreia__palco--max" : ""}`}>
      <PreviaVideo projeto={projeto} rotuloVazio={tr("CENA DUBLADA")} className={maximizado ? "video--max" : "video--resultado"} />
      <div className="estreia__controles">
        <button type="button" className="icone-botao icone-botao--play" aria-label={tocando ? tr("Pausar") : comAmigos ? tr("Assistir de novo para todos") : tr("Assistir de novo")} title={tocando ? tr("Pausar") : comAmigos ? tr("Assistir de novo (toca para todos)") : tr("Assistir de novo")} onClick={rever}>
          <Icone nome={tocando ? "pausar" : "tocar"} />
        </button>
        <span className="topo__espaco" data-tauri-drag-region />
        <button type="button" className="icone-botao" aria-label={maximizado ? tr("Sair da tela cheia") : tr("Maximizar vídeo")} title={maximizado ? tr("Sair da tela cheia (Esc)") : tr("Maximizar")} onClick={alternarMaximizado}>
          <Icone nome={maximizado ? "minimizar" : "maximizar"} />
        </button>
      </div>
    </div>
  );

  if (fase === "estreia") {
    return (
      <div className="tela tela--estreia" ref={raiz}>
        <header className="topo" data-tauri-drag-region>
          <span className="topo__titulo">{p ? `${p.name} · ${tr("Estreia")}` : tr("Estreia")}</span>
          <span className="topo__espaco" data-tauri-drag-region />
        </header>
        <main className="estreia">
          <div className="estreia__video js-entrada">{video}</div>
          <div className="estreia__rodape js-entrada">
            <p className="texto-suave" aria-live="polite">
              {souEspectador
                ? tr("Você está assistindo. A nota aparece quando os dubladores pedirem ({n} de {total}).", { n: prontos, total: participantes })
                : !assistiu
                ? comAmigos
                  ? tr("A dublagem de vocês está passando para todos.")
                  : tr("Sua dublagem está passando.")
                : comAmigos
                  ? tr("{n} de {total} querem ver a nota. Dá para rever antes.", { n: prontos, total: participantes })
                  : tr("Reveja quantas vezes quiser antes de ver a nota.")}
            </p>
            {souEspectador ? (
              <span className="selo-pronto selo-pronto--assistindo">
                <Icone nome="assistir" tamanho={14} /> {" "}{tr("Espectador")}</span>
            ) : (
              <button type="button" className="botao botao--laranja botao--grande" onClick={() => void verResultado()} disabled={!assistiu || jaPedi || ocupado}>
                {jaPedi ? tr("Esperando os outros…") : tr("Ver resultado")}
              </button>
            )}
          </div>
        </main>
      </div>
    );
  }

  return (
    <div className="tela tela--resultado" ref={raiz}>
      <header className="topo" data-tauri-drag-region>
        {!emSala && <BotaoVoltar rotulo={tr("Voltar ao início")} aoClicar={() => navegar({ nome: "inicio" })} />}
        <span className="topo__titulo">{p ? `${p.name} · ${tr("Resultado")}` : tr("Resultado")}</span>
        <span className="topo__espaco" data-tauri-drag-region />
      </header>

      <main className="resultado">
        <section className="resultado__principal">
          {!r && !erro && <p className="texto-suave">{tr("Calculando a nota…")}</p>}
          {r && (
            <>
              <div className="placar js-entrada">
                <div className="placar__nota">
                  <span className="sobretitulo sobretitulo--suave">{tr("NOTA DA CENA")}</span>
                  <span ref={notaRef} className="placar__classificacao" style={{ color: corDaClassificacao(r.classificacao) }} aria-label={`Classificação ${r.classificacao}`}>
                    {r.classificacao}
                  </span>
                </div>
                <div className="placar__pontos">
                  <span className="placar__numero">
                    <span ref={pontosRef}>{r.nota}</span> {" "}{tr("pontos")}</span>
                  {perfil && <span className="texto-suave texto-pequeno">{perfil.nome}</span>}
                </div>
              </div>

              <div className="componentes">
                {COMPONENTES.map((c) => {
                  const v = r.componentes[c.chave] ?? 0;
                  return (
                    <div key={c.chave} className="painel componente js-entrada">
                      <span className="texto-suave texto-pequeno">{tr(c.nome)}</span>
                      <span className="componente__valor">{v}%</span>
                      <div className="barra">
                        <div className="barra__preenchida" style={{ width: `${v}%`, background: v >= 70 ? COR.ciano : COR.laranja }} />
                      </div>
                      <span className="texto-suave texto-mini">{tr(c.dica)}</span>
                    </div>
                  );
                })}
              </div>

              <section className="painel js-entrada" aria-labelledby="titulo-falas">
                <h2 className="rotulo" id="titulo-falas">
                  {tr("FALA POR FALA")}</h2>
                <ul className="falas-resultado">
                  {r.falas.map((f, i) => (
                    <li key={f.fala} className="falas-resultado__item">
                      <span className="mono texto-suave">{tr("F")}{i + 1}</span>
                      <span className="negrito" style={{ color: corDoPersonagem(p, f.personagem) }}>
                        {nomePersonagem(f.personagem)}
                      </span>
                      <span className="texto-suave falas-resultado__quem">
                        {nomeParticipante(f.participante)}
                        {f.nota?.hint ? ` · ${f.nota.hint}` : ""}
                      </span>
                      <span className="falas-resultado__nota">{f.nota ? f.nota.total : "—"}</span>
                    </li>
                  ))}
                </ul>
              </section>

              {r.desafios.length > 0 && (
                <section className="painel js-entrada" aria-labelledby="titulo-desafios">
                  <h2 className="rotulo" id="titulo-desafios">
                    {tr("DESAFIOS")}</h2>
                  <ul className="desafios">
                    {r.desafios.map((d) => (
                      <li key={d.id} className={`desafios__item${d.concluido ? " desafios__item--feito" : ""}`}>
                        <span aria-hidden="true">{d.concluido ? "✓" : "○"}</span>
                        {d.nome}
                        <span className="sr-only">{d.concluido ? tr(" (cumprido)") : tr(" (não cumprido)")}</span>
                      </li>
                    ))}
                  </ul>
                </section>
              )}
            </>
          )}
        </section>

        <aside className="resultado__lateral">
          {video}
          <button type="button" className="botao botao--laranja botao--grande" onClick={salvarVideo} disabled={!p?.video}>
            <Icone nome={exportando ? "fechar" : "salvar"} tamanho={18} />
            {exportando ? tr("Cancelar") : tr("Salvar vídeo")}
          </button>
          {exportacao && (
            <div className="painel progresso-exportacao" role="status" aria-live="polite">
              <div className="progresso-exportacao__topo">
                <span>{tr(FASES[exportacao.fase] ?? exportacao.fase)}</span>
                {exportando && <span className="mono">{Math.round(exportacao.fracao * 100)}%</span>}
              </div>
              <div className="barra">
                <div className="barra__preenchida" style={{ width: `${Math.round(exportacao.fracao * 100)}%` }} />
              </div>
              {exportacao.fase === "concluida" && <span className="texto-suave texto-mini">{exportacao.destino}</span>}
              {exportacao.mensagem && <span className="texto-erro texto-mini">{exportacao.mensagem}</span>}
            </div>
          )}
          <span className="texto-suave texto-mini">{tr("Salva só o vídeo final (MP4) com as vozes de vocês.")}</span>
          {emSala ? (
            <>
              <button type="button" className="botao botao--contorno botao--alto" onClick={() => void voltarAoLobby()} disabled={ocupado}>
                {tr("Voltar ao lobby")}</button>
              {modo === "lan_host" && !souHost && sessao?.state === "results" && !souEspectador && (
                <span className="texto-suave texto-mini">{tr("O anfitrião abre a próxima rodada; você volta para a sala junto.")}</span>
              )}
              <button type="button" className="botao botao--fantasma botao--alto" onClick={pedirSair} disabled={ocupado}>
                {tr("Sair da sala")}</button>
            </>
          ) : (
            <>
              <button type="button" className="botao botao--contorno botao--alto" onClick={() => void dublarDeNovo()} disabled={!p || ocupado}>
                {tr("Dublar de novo")}</button>
              <button type="button" className="botao botao--fantasma botao--alto" onClick={() => navegar({ nome: "inicio" })}>
                {tr("Voltar ao início")}</button>
            </>
          )}
        </aside>
      </main>
      {popupSair}
    </div>
  );
}
