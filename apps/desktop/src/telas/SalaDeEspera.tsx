// Sala de espera (01/12/2026) — entre a gravação e a estreia, na sala da rede.
// - Gravando: mostra quem dubla; quem ainda não concluiu fica apagado. Quem só assiste e
//   quem já clicou em "Concluir" esperam aqui. Só o anfitrião pode finalizar a dublagem do
//   jeito que ficou (end_recording); quem caiu pode voltar até lá.
// - Revisão: o anfitrião monta a dublagem final e manda a cada PC (só as vozes para quem
//   já tem a cena). Cada um clica em "Pronto" (ready_to_watch) quando a dublagem chega.
//   "Assistir vídeo final" (anfitrião) toca a estreia para todos ao mesmo tempo
//   (play_premiere → premiere_plays), e todos vão juntos para o resultado.
import { useEffect, useRef, useState } from "react";
import { Modal } from "../componentes/Modal";
import { useSairDaSala } from "../componentes/SairDaSala";
import { useAcao, useApp } from "../estado/contexto";
import { cmd } from "../estado/sessao";
import { useEntradaEscalonada, useTituloRevelado } from "../animacao/ganchos";
import { BotaoVoltar } from "../componentes/Basicos";
import { Icone } from "../componentes/Icone";
import { FotoJogador, dubladores } from "../componentes/Jogadores";
import { tr } from "../i18n";

export function SalaDeEspera() {
  const { nucleo, navegar, sessao, locais, definirSessao } = useApp();
  const { rodar, ocupado } = useAcao();
  const { pedirSair, popup: popupSair } = useSairDaSala();
  const [confirmarSemTodos, setConfirmarSemTodos] = useState(false);
  const raiz = useRef<HTMLDivElement | null>(null);
  const titulo = useRef<HTMLHeadingElement | null>(null);
  useTituloRevelado(titulo);
  useEntradaEscalonada(raiz, ".js-entrada", [sessao?.state ?? ""]);

  const estado = sessao?.state;
  const souHost = !!sessao && locais.some((j) => j.id === sessao.host);
  const meus = sessao ? locais.filter((j) => sessao.participants.some((x) => x.id === j.id)) : [];

  // segue a rodada: a estreia começou → resultado; nova rodada → sala. Não volta sozinha para
  // o estúdio: logo depois de "Concluir" a sessão ainda pode não ter chegado do anfitrião.
  useEffect(() => {
    if (!sessao) {
      navegar({ nome: "inicio" });
      return;
    }
    if ((sessao.state === "review" || sessao.state === "results") && sessao.premiere_plays > 0) navegar({ nome: "resultado" });
    else if (sessao.state === "results") navegar({ nome: "resultado" });
    else if (sessao.state === "lobby" || sessao.state === "character_selection") navegar({ nome: "sala", aba: "amigos" });
    else if (sessao.state === "closed") navegar({ nome: "inicio" });
  }, [sessao, navegar]);

  // se o "Concluir" não chegou ao anfitrião (alguns segundos depois ainda consta gravando),
  // oferece voltar ao estúdio
  const falta =
    !!sessao &&
    sessao.state === "recording" &&
    meus.some((j) => Object.values(sessao.assignments).includes(j.id) && !sessao.finished.includes(j.id));
  const [mostrarVoltar, setMostrarVoltar] = useState(false);
  useEffect(() => {
    if (!falta) {
      setMostrarVoltar(false);
      return;
    }
    const t = window.setTimeout(() => setMostrarVoltar(true), 4000);
    return () => window.clearTimeout(t);
  }, [falta]);

  if (!sessao) return null;

  const gravando = estado === "recording";
  const revisao = estado === "review";
  const elenco = dubladores(sessao);
  // na revisão todo mundo (quem dublou e quem assistiu) dá "pronto" para assistir
  const pessoas = revisao ? sessao.participants : elenco;
  const assistindo = sessao.participants.filter((p) => !elenco.some((d) => d.id === p.id));
  const online = sessao.participants.filter((p) => !sessao.offline?.includes(p.id));
  const terminaram = elenco.filter((p) => sessao.finished.includes(p.id)).length;
  const prontos = online.filter((p) => sessao.ready_to_watch?.includes(p.id)).length;
  const finalAqui = meus.length > 0 && meus.every((j) => sessao.final_ready?.includes(j.id));
  const jaPronto = meus.length > 0 && meus.every((j) => sessao.ready_to_watch?.includes(j.id));
  const todosProntos =
    online.length > 0 && online.every((p) => sessao.ready_to_watch?.includes(p.id) && sessao.final_ready?.includes(p.id));

  // revisão: quanto do vídeo final já está em cada PC (quem está em final_ready tem 100%)
  const pctDe = (id: string) => (sessao.final_ready?.includes(id) ? 100 : (sessao.final_progress?.[id] ?? 0));
  const pctTotal = online.length > 0 ? Math.round(online.reduce((t, p) => t + pctDe(p.id), 0) / online.length) : 0;
  const hostPronto = sessao.final_ready?.includes(sessao.host);
  const ativo = (id: string) => (revisao ? !!sessao.ready_to_watch?.includes(id) : sessao.finished.includes(id));

  async function pronto() {
    let s = sessao!;
    for (const j of meus) {
      if (s.ready_to_watch?.includes(j.id)) continue;
      const nova = await rodar(() => nucleo.comandoSessao(j.id, cmd.prontoParaAssistir()));
      if (!nova) return;
      s = nova;
    }
    definirSessao(s);
  }

  async function finalizar() {
    const s = await rodar(() => nucleo.comandoSessao(sessao!.host, cmd.encerrarGravacao()), { titulo: tr("Não deu para finalizar") });
    if (s) definirSessao(s);
  }

  async function assistir() {
    const s = await rodar(() => nucleo.comandoSessao(sessao!.host, cmd.tocarEstreia()));
    if (s) {
      definirSessao(s);
      navegar({ nome: "resultado" });
    }
  }


  return (
    <div className="tela tela--centro tela--espera" ref={raiz}>
      <main className="espera">
        <div className="espera__topo js-entrada" data-tauri-drag-region>
          <BotaoVoltar rotulo={tr("Sair da sala")} aoClicar={pedirSair} />
          <span className="rotulo">{tr("SALA DE ESPERA")}</span>
          <span className={`etapa${revisao ? " etapa--revisao" : ""}`} role="status">
            <span className="etapa__ponto" aria-hidden="true" />
            {gravando ? tr("Etapa: gravação") : revisao ? tr("Etapa: revisão") : tr("Etapa: consolidação")}
          </span>
        </div>

        <header className="espera__cabeca js-entrada">
          <h1 className="espera__titulo" ref={titulo}>
            {gravando
              ? tr("Esperando a dublagem terminar")
              : !finalAqui
                ? tr("Preparando o vídeo final")
                : tr("O vídeo final está pronto")}
          </h1>
          <p className="texto-suave espera__sub" role="status" aria-live="polite">
            {gravando
              ? tr("{feitos} de {total} terminaram de dublar", { feitos: terminaram, total: elenco.length })
              : !hostPronto
                ? tr("O anfitrião está juntando as vozes de todo mundo…")
                : !finalAqui
                  ? tr("Recebendo o vídeo final neste PC: {p}%", { p: meus.length ? Math.min(...meus.map((j) => pctDe(j.id))) : 0 })
                  : tr("{prontos} de {total} prontos para assistir", { prontos, total: online.length })}
          </p>
          {revisao && (
            <div className="espera__progresso" aria-label={tr("Vídeo final em todos os PCs: {p}%", { p: pctTotal })}>
              <div className="barra" aria-hidden="true">
                <div className="barra__preenchida" style={{ width: `${pctTotal}%` }} />
              </div>
              <span className="texto-mini texto-suave">{tr("Vídeo final em todos os PCs: {p}%", { p: pctTotal })}</span>
            </div>
          )}
        </header>

        <ul className="espera__rostos js-entrada" aria-label={revisao ? tr("Quem está pronto") : tr("Quem está dublando")}>
          {pessoas.map((p) => {
            const ok = ativo(p.id);
            const fora = sessao.offline?.includes(p.id);
            const situacao = fora
              ? tr("caiu da sala")
              : revisao
                ? ok
                  ? tr("pronto")
                  : sessao.final_ready?.includes(p.id)
                    ? tr("esperando")
                    : tr("recebendo {p}%", { p: pctDe(p.id) })
                : ok
                  ? tr("terminou")
                  : tr("dublando");
            return (
              <li key={p.id} className={`rosto${ok ? " rosto--ok" : ""}${fora ? " rosto--fora" : ""}`}>
                <span className="rosto__foto-caixa">
                  <FotoJogador jogador={p} className="rosto__foto" />
                  {ok && (
                    <span className="rosto__selo" aria-hidden="true">
                      <Icone nome="feito" tamanho={14} />
                    </span>
                  )}
                  {p.id === sessao.host && (
                    <span className="rosto__coroa" aria-hidden="true">
                      <Icone nome="coroa" tamanho={14} />
                    </span>
                  )}
                </span>
                <span className="rosto__nome">{p.name}</span>
                <span className="rosto__situacao texto-mini">{situacao}</span>
              </li>
            );
          })}
        </ul>

        {gravando && assistindo.length > 0 && (
          <p className="texto-suave texto-pequeno espera__plateia js-entrada">
            <Icone nome="assistir" tamanho={14} /> {tr("Assistindo:")} {assistindo.map((p) => p.name).join(", ")}
          </p>
        )}

        <div className="espera__acoes js-entrada">
          {mostrarVoltar && (
            <button type="button" className="botao botao--contorno botao--grande" onClick={() => navegar({ nome: "estudio" })}>
              <Icone nome="microfone" tamanho={16} /> {tr("Voltar a gravar")}
            </button>
          )}
          {revisao && meus.length > 0 && (
            <button
              type="button"
              className={`botao botao--grande ${jaPronto ? "botao--contorno" : "botao--ciano"}`}
              onClick={() => void pronto()}
              disabled={ocupado || jaPronto || !finalAqui}
            >
              <Icone nome="feito" tamanho={18} /> {jaPronto ? tr("Você está pronto") : finalAqui ? tr("Pronto") : tr("Recebendo o vídeo…")}
            </button>
          )}
          {souHost && gravando && (
            <button type="button" className="botao botao--contorno botao--grande" onClick={() => void finalizar()} disabled={ocupado}>
              <Icone nome="parar" tamanho={16} /> {tr("Finalizar dublagem")}
            </button>
          )}
          {souHost && revisao && (
            <button
              type="button"
              className="botao botao--laranja botao--grande"
              onClick={() => (todosProntos ? void assistir() : setConfirmarSemTodos(true))}
              disabled={ocupado || !finalAqui}
              title={todosProntos ? undefined : tr("Nem todos estão prontos: dá para começar mesmo assim")}
            >
              <Icone nome="tocar" tamanho={18} /> {tr("Assistir vídeo final")}
            </button>
          )}
        </div>
        {souHost && gravando && (
          <p className="texto-suave texto-mini espera__nota js-entrada">
            {tr("Finalizar encerra a gravação para todos com as falas que já chegaram.")}
          </p>
        )}
        {!souHost && revisao && jaPronto && (
          <p className="texto-suave texto-mini espera__nota js-entrada">{tr("O vídeo começa para todos quando o anfitrião der o play.")}</p>
        )}
      </main>
      {popupSair}

      <Modal titulo={tr("Começar sem todo mundo?")} aberto={confirmarSemTodos} aoFechar={() => setConfirmarSemTodos(false)} largura="estreita">
        <p className="texto-suave">
          {tr("Ainda faltam: {nomes}. O vídeo começa para quem já está pronto; quem caiu ou não terminou fica com o que conseguiu dublar (as falas que faltam ficam com a voz original).", {
            nomes: online
              .filter((p) => !(sessao.ready_to_watch?.includes(p.id) && sessao.final_ready?.includes(p.id)))
              .map((p) => p.name)
              .join(", ") || tr("quem caiu da sala"),
          })}
        </p>
        <div className="linha-botoes linha-botoes--fim">
          <button type="button" className="botao botao--fantasma" onClick={() => setConfirmarSemTodos(false)}>
            {tr("Esperar mais")}
          </button>
          <button
            type="button"
            className="botao botao--laranja"
            onClick={() => {
              setConfirmarSemTodos(false);
              void assistir();
            }}
          >
            <Icone nome="tocar" tamanho={16} /> {tr("Começar assim mesmo")}
          </button>
        </div>
      </Modal>
    </div>
  );
}
