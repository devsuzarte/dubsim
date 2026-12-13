// Tela 4 · Sala — revisões de 30/11 e 01/12/2026.
// - Tela centralizada (como o início). Código da sala com botão de copiar.
// - Todo mundo entra assistindo: quem pega um personagem passa para "Participantes"; quem
//   fica sem personagem (ou chega depois que todos foram pegos) fica em "Espectadores".
// - Microfone separado dos participantes, com o medidor na largura toda.
// - "Começar dublagem" só para quem hospeda, acima dos participantes, com o botão quadrado de
//   "Adicionar jogador neste PC" ao lado.
// - A cena não vai sozinha para os amigos: cada um clica em "Baixar a cena" (fica na
//   biblioteca dele). Só quem dubla precisa da cena para começar.
// - Quem caiu e entra de novo com o código volta para o estúdio ou para a sala de espera.
// Núcleo: iniciarSessao("lan_host"), infoSalaLan, comandoSessao (join, claim/release,
// start_recording), listarDispositivos, escolherEntrada, baixarCena, trocarCena.
import { useEffect, useRef, useState } from "react";
import { useAparencia } from "../estado/aparencia";
import { useAcao, useApp, useEventoNucleo } from "../estado/contexto";
import type { AvisoNucleo } from "../servicos/nucleo";
import { mensagemDeErro } from "../util/formato";
import { abrirSelecao, cmd, comecarGravacao, excluidosDaSessao, jogadoresDoModo, pegarPersonagem } from "../estado/sessao";
import { useEntradaEscalonada, useTituloRevelado } from "../animacao/ganchos";
import { BotaoVoltar } from "../componentes/Basicos";
import { avisar } from "../util/notificar";
import { tr } from "../i18n";
import { Icone } from "../componentes/Icone";
import { Modal } from "../componentes/Modal";
import { MedidorMic } from "../componentes/MedidorMic";
import { SeletorMic } from "../componentes/SeletorMic";
import { useSairDaSala } from "../componentes/SairDaSala";
import { CartaoJogador, dubladores, espectadoresDa } from "../componentes/Jogadores";
import type { InfoSalaLan, JogadorLocal } from "../tipos/estudio";
import type { ProjetoResumo } from "../tipos/projeto";
import type { ParticipantView, SessionView } from "../tipos/sessao";
import { corDoJogador, corDoPersonagem } from "../util/cores";
import { mmss, sigla } from "../util/formato";

const PROTOCOLO = 1;

export function Sala() {
  const app = useApp();
  const { nucleo, tela, navegar, projeto, sessao, modo, locais, perfil, definirSessao, definirModo } = app;
  const aba = tela.nome === "sala" ? tela.aba : "amigos";
  const { urlDaImagem } = useAparencia();
  const { rodar, ocupado } = useAcao();
  const [info, setInfo] = useState<InfoSalaLan | null>(null);
  const [adicionando, setAdicionando] = useState(false);
  const [nomeNovo, setNomeNovo] = useState("");
  const [copiado, setCopiado] = useState(false);
  // Windows: null = fora do Windows ou desconhecido; false = sem regra (pode bloquear amigos)
  const [firewall, setFirewall] = useState<boolean | null>(null);
  const [escolherCena, setEscolherCena] = useState<null | "trocar" | "indicar">(null);
  const [biblioteca, setBiblioteca] = useState<ProjetoResumo[]>([]);
  const raiz = useRef<HTMLDivElement | null>(null);
  const titulo = useRef<HTMLHeadingElement | null>(null);

  useTituloRevelado(titulo);
  const { pedirSair, popup: popupSair } = useSairDaSala();
  useEntradaEscalonada(raiz, ".js-entrada", [sessao?.session_id ?? ""]);

  const emSala =
    modo === "lan_host" &&
    !!sessao &&
    ["lobby", "character_selection", "recording", "review", "results"].includes(sessao.state);
  const souHost = emSala && locais.some((j) => j.id === sessao!.host);
  const p = projeto?.projeto;
  // roteiro da sala: vem da sessão (dá para escolher personagem antes de baixar a cena)
  const roteiro = sessao?.script;
  const statusDe = (id: string) => sessao?.scene_status[id] ?? { ready: true, progress: 100 };
  const euLocal = locais.find((j) => sessao?.participants.some((x) => x.id === j.id));
  const minhaCena = euLocal ? statusDe(euLocal.id) : { ready: true, progress: 100 };
  const quemDubla = emSala ? dubladores(sessao!) : [];
  const quemAssiste = emSala ? espectadoresDa(sessao!) : [];
  // só quem dubla precisa da cena; quem assiste recebe a dublagem pronta
  const todosProntos = emSala && quemDubla.every((x) => statusDe(x.id).ready);
  const escolhendo = emSala && sessao!.state === "character_selection";

  // "Dublar com amigos": abre a sala na rede com a cena escolhida.
  // Uma vez só por montagem (no modo de desenvolvimento o React roda o efeito duas vezes).
  const abrindo = useRef(false);
  useEffect(() => {
    if (aba !== "amigos" || emSala || !p || abrindo.current) return;
    abrindo.current = true;
    const jogadores = jogadoresDoModo("lan_host", perfil);
    void rodar(async () => abrirSelecao(nucleo, await nucleo.iniciarSessao("lan_host", jogadores))).then(async (s) => {
      if (!s) return;
      definirSessao(s);
      definirModo("lan_host", jogadores);
      setInfo(await nucleo.infoSalaLan().catch(() => null));
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [aba]);

  useEffect(() => {
    if (emSala && !info) void nucleo.infoSalaLan().then(setInfo).catch(() => undefined);
  }, [emSala, info, nucleo]);

  useEffect(() => {
    if (!souHost) return;
    let vivo = true;
    void nucleo
      .firewallLiberado()
      .then((f) => vivo && setFirewall(f))
      .catch(() => undefined);
    return () => {
      vivo = false;
    };
  }, [souHost, nucleo]);

  async function liberarFirewall() {
    const ok = await rodar(async () => {
      await nucleo.liberarFirewall();
      return true;
    });
    if (ok) setFirewall(true);
  }


  // Quem está na sala acompanha a rodada: dublando → estúdio; terminou ou só assiste → sala
  // de espera; estreia começou → resultado. Vale também para quem caiu e voltou.
  useEffect(() => {
    if (!emSala || !sessao) return;
    const meus = locais.filter((j) => sessao.participants.some((x) => x.id === j.id));
    const dublo = meus.some((j) => Object.values(sessao.assignments).includes(j.id));
    const falta = meus.some((j) => Object.values(sessao.assignments).includes(j.id) && !sessao.finished.includes(j.id));
    if (sessao.state === "recording") navegar(dublo && falta ? { nome: "estudio" } : { nome: "espera" });
    else if (sessao.state === "review") navegar(sessao.premiere_plays > 0 ? { nome: "resultado" } : { nome: "espera" });
  }, [emSala, sessao, locais, navegar]);

  // capa da cena da sala: a da biblioteca deste PC (se a cena já estiver aqui)
  const [capaDaSala, setCapaDaSala] = useState<string | null>(null);
  useEffect(() => {
    if (!roteiro) return;
    let vivo = true;
    void nucleo
      .biblioteca()
      .then((lista) => {
        if (!vivo) return;
        const mesma = lista.filter((r) => r.cena_id === roteiro.scene);
        const r = mesma.find((x) => x.versao === roteiro.version) ?? mesma[0];
        setCapaDaSala(r?.capa ?? null);
      })
      .catch(() => undefined);
    return () => {
      vivo = false;
    };
  }, [nucleo, roteiro?.scene, roteiro?.version, minhaCena.ready]);

  // sem sala aberta e sem cena: volta ao início (entrar numa sala é pelo popup do início)
  useEffect(() => {
    if (aba === "entrar" && !emSala && !sessao) navegar({ nome: "inicio" });
  }, [aba, emSala, sessao, navegar]);

  async function copiarCodigo() {
    if (!info) return;
    try {
      await navigator.clipboard.writeText(info.codigo);
      setCopiado(true);
      window.setTimeout(() => setCopiado(false), 1600);
    } catch {
      avisar.falha(tr("Não foi possível copiar. Selecione o código e copie com Ctrl+C."));
    }
  }

  async function adicionarJogadorLocal(e: React.FormEvent) {
    e.preventDefault();
    if (!sessao) return;
    const nome = nomeNovo.trim() || tr("Jogador {n}", { n: locais.length + 1 });
    const novo: JogadorLocal = { id: `local-${Date.now().toString(36)}`, nome };
    const s = await rodar(() =>
      nucleo.comandoSessao(novo.id, { type: "join", participant: novo.id, name: nome, protocol_version: PROTOCOLO }),
    );
    if (!s) return;
    definirSessao(s);
    definirModo("lan_host", [...locais, novo]);
    setNomeNovo("");
    setAdicionando(false);
  }

  async function trocar(personagem: string) {
    if (!sessao) return;
    const excl = excluidosDaSessao(sessao.session_id);
    const dono = sessao.assignments[personagem];
    // ciclo entre os jogadores deste PC: livre → J1 → J2 → … → livre
    const ordem = locais.map((j) => j.id);
    const i = dono ? ordem.indexOf(dono) : -1;
    const proximo = dono && i < 0 ? null : (ordem[i + 1] ?? null);
    const s = await rodar(async () => {
      if (proximo) return pegarPersonagem(nucleo, sessao, proximo, personagem, excl);
      return nucleo.comandoSessao(dono!, cmd.liberar(personagem));
    });
    if (s) definirSessao(s);
  }


  async function abrirCenas(tipo: "trocar" | "indicar") {
    const lista = await rodar(() => nucleo.biblioteca());
    if (!lista) return;
    setBiblioteca(lista);
    setEscolherCena(tipo);
  }

  async function escolher(r: ProjetoResumo) {
    const s = await rodar(() => (escolherCena === "trocar" ? nucleo.trocarCena(r.pasta) : nucleo.indicarCena(r.pasta)));
    if (s) definirSessao(s);
    setEscolherCena(null);
  }

  async function usarIndicada(cena: string, versao: string) {
    const s = await rodar(() => nucleo.usarIndicada(cena, versao));
    if (s) definirSessao(s);
  }

  // "Baixar a cena": o botão mostra na hora que está baixando (e quanto) e não aceita outro
  // clique; se der erro (ou o anfitrião não começar a enviar), aparece um popup.
  const [pedidoDeCena, setPedidoDeCena] = useState(false);
  const [erroCena, setErroCena] = useState<string | null>(null);
  const baixando = pedidoDeCena || (minhaCena.progress > 0 && !minhaCena.ready);
  const pctBaixado = Math.max(0, Math.min(99, minhaCena.progress <= 1 ? 0 : minhaCena.progress));

  async function baixar() {
    if (baixando) return;
    setPedidoDeCena(true);
    setErroCena(null);
    try {
      await nucleo.baixarCena();
    } catch (e) {
      setPedidoDeCena(false);
      setErroCena(mensagemDeErro(e));
    }
  }

  // terminou (ou o núcleo voltou a dizer "sem a cena", depois de um erro)
  useEffect(() => {
    if (minhaCena.ready) setPedidoDeCena(false);
  }, [minhaCena.ready]);

  // o núcleo avisa quando a cena chegou mas não pôde ser guardada
  useEventoNucleo<AvisoNucleo>(
    (n, f) => n.aoAviso(f),
    (a) => {
      if (a.contexto !== "cena") return;
      setPedidoDeCena(false);
      setErroCena(a.mensagem);
    },
  );

  // sem nenhum sinal do anfitrião por um tempo: libera o botão e explica
  const ultimoProgresso = minhaCena.progress;
  useEffect(() => {
    if (!pedidoDeCena || minhaCena.ready) return;
    const t = window.setTimeout(() => {
      setPedidoDeCena(false);
      setErroCena(
        tr("O anfitrião não começou a enviar a cena. Confira se os dois PCs estão na mesma rede e se o Firewall do PC de quem hospeda liberou a sala, e tente de novo."),
      );
    }, 45_000);
    return () => window.clearTimeout(t);
  }, [pedidoDeCena, ultimoProgresso, minhaCena.ready]);

  async function comecar() {
    if (!sessao || !p) return;
    if (!todosProntos) {
      avisar.aviso(tr("Ainda não dá para começar"), tr("Espere quem vai dublar baixar a cena antes de começar."));
      return;
    }
    const s = await rodar(() => comecarGravacao(nucleo, sessao, p, excluidosDaSessao(sessao.session_id)));
    if (s) definirSessao(s);
  }

  const participantes = emSala ? sessao!.participants : [];
  const algumDono = emSala && Object.keys(sessao!.assignments).length > 0;
  const eDestePc = (id: string) => locais.some((l) => l.id === id);

  function situacaoDe(s: SessionView, j: ParticipantView, dubla: boolean) {
    if (s.offline?.includes(j.id)) return { tom: "fora" as const, texto: tr("caiu da sala") };
    if (!dubla) return undefined;
    const st = statusDe(j.id);
    if (st.ready) return { tom: "ok" as const, texto: tr("cena pronta") };
    if (st.progress > 0) return { tom: "andamento" as const, texto: tr("baixando a cena ({p}%)", { p: st.progress }) };
    return { tom: "falta" as const, texto: tr("sem a cena") };
  }

  return (
    <div className="tela tela--sala tela--centro" ref={raiz}>
      <main className="sala">
        <div className="sala__topo js-entrada" data-tauri-drag-region>
          <BotaoVoltar
            rotulo={emSala ? tr("Sair da sala") : tr("Voltar ao início")}
            aoClicar={() => {
              if (!emSala) return navegar({ nome: "inicio" });
              pedirSair();
            }}
          />
          <h1 className="sala__topo-titulo" ref={titulo}>
            {souHost || (aba === "amigos" && !emSala) ? tr("Hospedar sala") : tr("Sala")}
          </h1>
        </div>
        <section className="sala__principal">
          {aba === "amigos" && !p && (
            <p className="texto-suave">{tr("Escolha uma cena na biblioteca da tela inicial antes de chamar os amigos.")}</p>
          )}

          {emSala && info && (
            <div className="sala__codigo js-entrada">
              <div className="sala__codigo-bloco">
                <span className="rotulo">{tr("CÓDIGO DA SALA")}</span>
                <span className="sala__codigo-linha">
                  <span className="sala__codigo-valor mono">{info.codigo}</span>
                  <button
                    type="button"
                    className={`icone-botao sala__copiar${copiado ? " sala__copiar--ok" : ""}`}
                    onClick={() => void copiarCodigo()}
                    aria-label={copiado ? tr("Código copiado") : tr("Copiar código da sala")}
                    title={copiado ? tr("Copiado!") : tr("Copiar código")}
                  >
                    <Icone nome={copiado ? "feito" : "copiar"} tamanho={18} />
                  </button>
                </span>
              </div>
              <div className="sala__codigo-bloco">
                <span className="rotulo">{tr("ENDEREÇO")}</span>
                {(info.enderecos?.length ? info.enderecos : [info.endereco]).map((ip) => (
                  <span key={ip} className="mono">
                    {ip}:{info.porta}
                  </span>
                ))}
              </div>
              {souHost && firewall === false && (
                <div className="aviso-leve sala__firewall" role="status">
                  <span className="texto-pequeno">
                    {tr("O Firewall do Windows pode estar bloqueando seus amigos. Libere a sala uma vez (o Windows pede confirmação).")}</span>
                  <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => void liberarFirewall()} disabled={ocupado}>
                    {tr("Liberar no Firewall")}</button>
                </div>
              )}
            </div>
          )}

          {emSala && roteiro && (
            <div className="painel sala__cena js-entrada">
              <span className="sala__cena-capa" aria-hidden="true">
                {capaDaSala ? <img src={urlDaImagem(capaDaSala)} alt="" draggable={false} /> : <Icone nome="midia" tamanho={22} />}
              </span>
              <div className="sala__cena-dados">
                <span className="rotulo">{tr("CENA DA SALA")}</span>
                <span className="sala__cena-nome">{roteiro.name || tr("Cena")}</span>
                <span className="texto-suave texto-pequeno">
                  {mmss(roteiro.duration_ms)} · {roteiro.characters.length} {" "}{tr("personagens ·")}{" "}{roteiro.lines.length} {" "}{tr("falas")}</span>
              </div>
              <div className="sala__cena-acoes">
                {!souHost && !minhaCena.ready && (
                  <button
                    type="button"
                    className={`botao botao--laranja botao-baixar${baixando ? " botao-baixar--ativo" : ""}`}
                    onClick={() => void baixar()}
                    disabled={baixando}
                    aria-busy={baixando}
                    style={baixando ? ({ "--progresso": `${pctBaixado}%` } as React.CSSProperties) : undefined}
                  >
                    <span className="botao-baixar__texto" role={baixando ? "status" : undefined} aria-live="polite">
                      <Icone nome="baixar" tamanho={16} />{" "}
                      {baixando ? tr("Baixando… {p}%", { p: pctBaixado }) : tr("Baixar a cena")}
                    </span>
                  </button>
                )}
                {!souHost && minhaCena.ready && <span className="selo-pronto">{tr("Cena pronta neste PC")}</span>}
                {souHost && ["lobby", "character_selection", "results"].includes(sessao!.state) && (
                  <button type="button" className="botao botao--contorno" onClick={() => void abrirCenas("trocar")} disabled={ocupado}>
                    <Icone nome="pasta" tamanho={16} /> {" "}{tr("Trocar cena")}</button>
                )}
                {!souHost && ["lobby", "character_selection", "results"].includes(sessao!.state) && (
                  <button type="button" className="botao botao--fantasma botao--pequeno" onClick={() => void abrirCenas("indicar")} disabled={ocupado}>
                    <Icone nome="enviar" tamanho={16} /> {" "}{tr("Indicar uma cena minha")}</button>
                )}
              </div>
            </div>
          )}

          {emSala && (sessao!.suggestions?.length ?? 0) > 0 && (
            <div className="painel sala__indicadas js-entrada">
              <span className="rotulo">{tr("CENAS INDICADAS")}</span>
              {sessao!.suggestions.map((c) => (
                <div key={`${c.scene}-${c.version}`} className="sala__indicada">
                  <span>
                    <span className="negrito">{c.name}</span>
                    <span className="texto-suave texto-pequeno">
                      {" "}
                      · {mmss(c.duration_ms)} · {c.characters} {" "}{tr("personagens · por")}{" "}{participantes.find((x) => x.id === c.by)?.name ?? c.by}
                    </span>
                  </span>
                  {souHost && (
                    <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => void usarIndicada(c.scene, c.version)} disabled={ocupado}>
                      {tr("Usar esta")}</button>
                  )}
                </div>
              ))}
            </div>
          )}

          {emSala && sessao!.state === "results" && (
            <p className="aviso-leve js-entrada">
              {souHost
                ? tr("A rodada terminou. Troque a cena ou abra a próxima rodada na tela de resultado.")
                : tr("A rodada terminou. Espere o anfitrião abrir a próxima rodada ou trocar a cena.")}
            </p>
          )}

          {emSala && (
            <>
              <div className="sala__titulo">
                <h2 className="titulo-grande">{tr("Quem dubla quem?")}</h2>
                <p className="texto-suave">{tr("Pegue um personagem para dublar. Personagem sem dono fica com a voz original.")}</p>
              </div>
              <div className="elenco">
                {(roteiro?.characters ?? []).map((c, ci) => {
                  const dono = sessao!.assignments[c.id];
                  const nomeDono = dono ? (participantes.find((x) => x.id === dono)?.name ?? dono) : null;
                  const cor = p?.characters.some((x) => x.id === c.id) ? corDoPersonagem(p, c.id) : corDoJogador(ci);
                  const falas = roteiro?.lines.filter((l) => l.character === c.id).length ?? 0;
                  const podeMexer = locais.length > 0 && (!dono || eDestePc(dono));
                  return (
                    <div key={c.id} className="cartao-personagem js-entrada" style={{ borderColor: dono ? cor : undefined }}>
                      <div className="cartao-personagem__topo">
                        <div className="cartao-personagem__avatar" style={{ background: cor }} aria-hidden="true">
                          {sigla(c.name).slice(0, 1)}
                        </div>
                        <div className="cartao-personagem__dados">
                          <span className="cartao-personagem__nome">{c.name}</span>
                          <span className="texto-suave texto-pequeno">
                            {falas} {falas === 1 ? tr("fala") : tr("falas")}
                          </span>
                        </div>
                      </div>
                      <div className="cartao-personagem__dono">
                        <span>{nomeDono ?? tr("Livre (voz original)")}</span>
                        <button
                          type="button"
                          className="botao botao--contorno botao--pequeno"
                          onClick={() => void trocar(c.id)}
                          disabled={ocupado || !podeMexer || !escolhendo}
                        >
                          {dono ? (eDestePc(dono) && locais.length === 1 ? tr("Soltar") : tr("Trocar")) : tr("Pegar")}
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </>
          )}
        </section>

        {emSala && (
          <aside className="sala__lateral">
            <section className="painel sala__mic js-entrada" aria-labelledby="titulo-mic">
              <h2 className="rotulo sala__mic-titulo" id="titulo-mic">
                <Icone nome="microfone" tamanho={14} /> {tr("MICROFONE")}
              </h2>
              {locais
                .filter((j) => participantes.some((x) => x.id === j.id))
                .map((j) => (
                  <div key={j.id} className="sala__mic-jogador">
                    {locais.length > 1 && <span className="texto-pequeno negrito">{j.nome}</span>}
                    <SeletorMic participante={j.id} rotulo={tr("Microfone de {nome}", { nome: j.nome })} />
                    <MedidorMic participante={j.id} largo rotulo={tr("Nível do microfone de {nome}", { nome: j.nome })} />
                  </div>
                ))}
            </section>

            {souHost ? (
              <div className="sala__comecar js-entrada">
                <button
                  type="button"
                  className="sala__adicionar-botao"
                  onClick={() => setAdicionando(true)}
                  disabled={ocupado || !escolhendo}
                  aria-label={tr("Adicionar jogador neste PC")}
                  title={tr("Adicionar jogador neste PC")}
                >
                  <Icone nome="novo-personagem" tamanho={20} />
                </button>
                <button
                  type="button"
                  className="botao botao--laranja botao--grande sala__comecar-botao"
                  onClick={() => void comecar()}
                  disabled={ocupado || !algumDono || !todosProntos || !escolhendo}
                  title={!algumDono ? tr("Ninguém pegou personagem ainda") : todosProntos ? undefined : tr("Quem dubla precisa ter a cena")}
                >
                  {todosProntos ? tr("Começar dublagem") : tr("Esperando baixarem a cena")}
                </button>
              </div>
            ) : (
              <p className="texto-suave texto-pequeno js-entrada">{tr("Escolha seu personagem. O anfitrião começa a dublagem para todos.")}</p>
            )}

            <section className="sala__grupo js-entrada" aria-labelledby="titulo-participantes">
              <h2 className="rotulo sala__grupo-titulo" id="titulo-participantes">
                {tr("PARTICIPANTES")} <span className="sala__contagem">{quemDubla.length}</span>
              </h2>
              {quemDubla.length === 0 ? (
                <p className="texto-suave texto-pequeno sala__vazio">{tr("Ninguém pegou personagem ainda.")}</p>
              ) : (
                <ul className="lista-jogadores">
                  {quemDubla.map((j) => (
                    <CartaoJogador
                      key={j.id}
                      jogador={j}
                      anfitriao={j.id === sessao!.host}
                      voce={eDestePc(j.id)}
                      situacao={situacaoDe(sessao!, j, true)}
                    />
                  ))}
                </ul>
              )}
            </section>

            <section className="sala__grupo js-entrada" aria-labelledby="titulo-espectadores">
              <h2 className="rotulo sala__grupo-titulo" id="titulo-espectadores">
                {tr("ESPECTADORES")} <span className="sala__contagem">{quemAssiste.length}</span>
              </h2>
              {quemAssiste.length === 0 ? (
                <p className="texto-suave texto-pequeno sala__vazio">{tr("Todo mundo vai dublar.")}</p>
              ) : (
                <ul className="lista-jogadores">
                  {quemAssiste.map((j) => (
                    <CartaoJogador
                      key={j.id}
                      jogador={j}
                      anfitriao={j.id === sessao!.host}
                      voce={eDestePc(j.id)}
                      situacao={situacaoDe(sessao!, j, false)}
                    />
                  ))}
                </ul>
              )}
            </section>
          </aside>
        )}
      </main>

      {popupSair}

      <Modal titulo={tr("Não foi possível baixar a cena")} aberto={erroCena !== null} aoFechar={() => setErroCena(null)} largura="estreita">
        <p className="texto-suave">{erroCena}</p>
        <div className="linha-botoes linha-botoes--fim">
          <button type="button" className="botao botao--fantasma" onClick={() => setErroCena(null)}>
            {tr("Fechar")}
          </button>
          <button
            type="button"
            className="botao botao--laranja"
            onClick={() => {
              setErroCena(null);
              void baixar();
            }}
          >
            <Icone nome="baixar" tamanho={16} /> {tr("Tentar de novo")}
          </button>
        </div>
      </Modal>

      <Modal titulo={tr("Adicionar jogador neste PC")} aberto={adicionando} aoFechar={() => setAdicionando(false)} largura="estreita">
        <form className="form-inline" onSubmit={adicionarJogadorLocal}>
          <p className="texto-suave texto-pequeno">{tr("Para mais alguém dublar neste mesmo computador, com outro microfone.")}</p>
          <label className="campo">
            <span className="campo__rotulo">{tr("Nome")}</span>
            <input className="entrada" value={nomeNovo} placeholder={tr("Jogador {n}", { n: locais.length + 1 })} onChange={(e) => setNomeNovo(e.target.value)} autoFocus />
          </label>
          <div className="linha-botoes linha-botoes--fim">
            <button type="button" className="botao botao--fantasma" onClick={() => setAdicionando(false)}>
              {tr("Cancelar")}
            </button>
            <button type="submit" className="botao botao--ciano" disabled={ocupado}>
              <Icone nome="novo-personagem" tamanho={16} /> {tr("Adicionar")}
            </button>
          </div>
        </form>
      </Modal>

      <Modal
        titulo={escolherCena === "trocar" ? tr("Trocar a cena da sala") : tr("Indicar uma cena")}
        aberto={escolherCena !== null}
        aoFechar={() => setEscolherCena(null)}
        largura="media"
      >
        <p className="texto-suave texto-pequeno">
          {escolherCena === "trocar"
            ? tr("Quem já tiver essa cena (mesma versão) não precisa baixar de novo.")
            : tr("O anfitrião vê a sua indicação. Se ele não tiver a cena, ela vai do seu PC para o dele.")}
        </p>
        <ul className="lista-cenas">
          {biblioteca.map((r) => {
            const atual = r.cena_id === roteiro?.scene && r.versao === roteiro?.version;
            return (
              <li key={r.pasta}>
                <button type="button" className="opcao-grande" onClick={() => void escolher(r)} disabled={ocupado || atual || r.falas === 0}>
                  <span className="modo__textos">
                    <span className="modo__nome">{r.nome}</span>
                    <span className="modo__texto">
                      {mmss(r.duracao_ms)} · {r.personagens} {" "}{tr("personagens ·")}{" "}{r.falas} {" "}{tr("falas")}{atual ? tr(" · é a cena da sala") : r.falas === 0 ? tr(" · sem falas marcadas") : ""}
                    </span>
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      </Modal>
    </div>
  );
}
