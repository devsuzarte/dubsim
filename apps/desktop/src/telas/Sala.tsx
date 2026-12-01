// Tela 4 · Sala — revisões de 30/11 e 01/12/2026.
// - A cena não vai sozinha para os amigos: cada um clica em "Baixar a cena" (fica na
//   biblioteca dele; quem já tem a mesma versão não baixa de novo). A sala mostra quem está
//   pronto, baixando (%) ou sem a cena, e a dublagem só começa com todos prontos.
// - O anfitrião troca a cena sem fechar a sala; os amigos indicam cenas da biblioteca deles.
// - Ao fim de cada rodada todos voltam para cá ("Voltar ao lobby").
// A sala é sempre aberta na rede (código e endereço); quem está no mesmo computador entra
// por "Adicionar jogador neste PC". Aba "entrar": participar da sala de outra pessoa.
// Cada jogador pega seu personagem; o anfitrião começa a gravação para todos.
// Núcleo: iniciarSessao("lan_host"), entrarSalaLan, infoSalaLan, comandoSessao
// (join, claim/release, start_recording), listarDispositivos, escolherEntrada.
import { useEffect, useRef, useState } from "react";
import { useAcao, useApp, useEventoNucleo } from "../estado/contexto";
import { abrirSelecao, cmd, comecarGravacao, excluidosDaSessao, jogadoresDoModo, participanteLocalLan, pegarPersonagem } from "../estado/sessao";
import { useEntradaEscalonada, useTituloRevelado } from "../animacao/ganchos";
import { Aviso, BotaoVoltar } from "../componentes/Basicos";
import { Avatar } from "../componentes/Avatar";
import { Icone } from "../componentes/Icone";
import { Modal } from "../componentes/Modal";
import { MedidorMic } from "../componentes/MedidorMic";
import type { Dispositivos, InfoSalaLan, JogadorLocal } from "../tipos/estudio";
import type { ProjetoResumo } from "../tipos/projeto";
import { corDoJogador, corDoPersonagem } from "../util/cores";
import { mmss, sigla } from "../util/formato";

const PROTOCOLO = 1;

export function Sala() {
  const app = useApp();
  const { nucleo, tela, navegar, projeto, sessao, modo, locais, perfil, definirSessao, definirModo } = app;
  const aba = tela.nome === "sala" ? tela.aba : "amigos";
  const { rodar, erro, setErro, ocupado } = useAcao();
  const [info, setInfo] = useState<InfoSalaLan | null>(null);
  const [dispositivos, setDispositivos] = useState<Dispositivos | null>(null);
  const [entradas, setEntradas] = useState<Record<string, string>>({});
  const [alvo, setAlvo] = useState("");
  const [nomeNovo, setNomeNovo] = useState("");
  // Windows: null = fora do Windows ou desconhecido; false = sem regra (pode bloquear amigos)
  const [firewall, setFirewall] = useState<boolean | null>(null);
  const [escolherCena, setEscolherCena] = useState<null | "trocar" | "indicar">(null);
  const [biblioteca, setBiblioteca] = useState<ProjetoResumo[]>([]);
  const raiz = useRef<HTMLDivElement | null>(null);
  const titulo = useRef<HTMLHeadingElement | null>(null);

  useTituloRevelado(titulo);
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
  const todosProntos = emSala && sessao!.participants.every((x) => statusDe(x.id).ready);

  // "Dublar com amigos": abre a sala na rede com a cena escolhida.
  useEffect(() => {
    if (aba !== "amigos" || emSala || !p) return;
    let vivo = true;
    const jogadores = jogadoresDoModo("lan_host", perfil);
    void rodar(async () => abrirSelecao(nucleo, await nucleo.iniciarSessao("lan_host", jogadores))).then(async (s) => {
      if (!vivo || !s) return;
      definirSessao(s);
      definirModo("lan_host", jogadores);
      setInfo(await nucleo.infoSalaLan().catch(() => null));
    });
    return () => {
      vivo = false;
    };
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

  useEffect(() => {
    let vivo = true;
    nucleo
      .listarDispositivos()
      .then((d) => vivo && setDispositivos(d))
      .catch(() => vivo && setDispositivos({ entradas: [], saidas: [] }));
    return () => {
      vivo = false;
    };
  }, [nucleo]);
  useEventoNucleo<Dispositivos>((n, f) => n.aoDispositivos(f), setDispositivos);

  // Convidado: vai para o estúdio quando o anfitrião começar a gravação.
  useEffect(() => {
    if (emSala && sessao?.state === "recording" && !souHost) navegar({ nome: "estudio" });
  }, [emSala, sessao?.state, souHost, navegar]);

  async function entrar() {
    const nome = perfil?.nome ?? "Convidado";
    const s = await rodar(() => nucleo.entrarSalaLan(alvo.trim(), nome));
    if (!s) return;
    const eu = participanteLocalLan(s, perfil, nome);
    definirSessao(s);
    definirModo("lan_host", eu ? [eu] : []);
    setInfo(await nucleo.infoSalaLan().catch(() => null));
  }

  async function adicionarJogadorLocal(e: React.FormEvent) {
    e.preventDefault();
    if (!sessao) return;
    const nome = nomeNovo.trim() || `Jogador ${locais.length + 1}`;
    const novo: JogadorLocal = { id: `local-${Date.now().toString(36)}`, nome };
    const s = await rodar(() =>
      nucleo.comandoSessao(novo.id, { type: "join", participant: novo.id, name: nome, protocol_version: PROTOCOLO }),
    );
    if (!s) return;
    definirSessao(s);
    definirModo("lan_host", [...locais, novo]);
    setNomeNovo("");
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

  async function escolherMic(participante: string, id: string) {
    setEntradas((e) => ({ ...e, [participante]: id }));
    await rodar(() => nucleo.escolherEntrada(participante, id));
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

  async function baixar() {
    await rodar(async () => {
      await nucleo.baixarCena();
      return true;
    });
  }

  async function comecar() {
    if (!sessao || !p) return;
    if (!todosProntos) {
      setErro("Espere todos baixarem a cena antes de começar.");
      return;
    }
    const s = await rodar(() => comecarGravacao(nucleo, sessao, p, excluidosDaSessao(sessao.session_id)));
    if (!s) return;
    definirSessao(s);
    if (s.state === "recording") navegar({ nome: "estudio" });
  }

  const participantes = emSala ? sessao!.participants : [];
  const algumDono = emSala && Object.keys(sessao!.assignments).length > 0;

  return (
    <div className="tela tela--sala" ref={raiz}>
      <header className="topo">
        <BotaoVoltar
          rotulo={emSala ? "Sair da sala" : "Voltar ao início"}
          aoClicar={() => {
            if (!emSala) return navegar({ nome: "inicio" });
            void nucleo.sairSala().finally(() => {
              definirSessao(null);
              definirModo(null, []);
              navegar({ nome: "inicio" });
            });
          }}
        />
        <span className="topo__titulo">{aba === "entrar" && !emSala ? "Entrar em sala" : souHost || aba === "amigos" ? "Hospedar sala" : "Sala"}</span>
        <span className="topo__espaco" />
        {emSala && roteiro && <span className="texto-suave texto-pequeno">Cena: {roteiro.name || p?.name}</span>}
      </header>

      <main className="sala">
        <section className="sala__principal">
          {aba === "entrar" && !emSala && (
            <form
              className="painel sala__entrar-form js-entrada"
              onSubmit={(e) => {
                e.preventDefault();
                if (alvo.trim()) void entrar();
              }}
            >
              <h1 className="titulo-grande" ref={titulo}>
                Entrar em sala
              </h1>
              <p className="texto-suave">
                Peça o código da sala (ou o endereço) a quem está hospedando. Depois de entrar, você baixa a cena (se ainda
                não tiver).
              </p>
              <label className="campo">
                <span className="campo__rotulo">Código da sala ou endereço do anfitrião</span>
                <input className="entrada mono" value={alvo} placeholder="ABC234 ou 192.168.0.10:47800" onChange={(e) => setAlvo(e.target.value)} autoComplete="off" />
              </label>
              <button type="submit" className="botao botao--ciano" disabled={!alvo.trim() || ocupado}>
                <Icone nome="entrar" tamanho={16} /> {ocupado ? "Procurando…" : "Entrar"}
              </button>
            </form>
          )}

          {aba === "amigos" && !p && (
            <p className="texto-suave">Escolha uma cena na biblioteca da tela inicial antes de chamar os amigos.</p>
          )}

          {emSala && info && (
            <div className="sala__codigo js-entrada">
              <div className="sala__codigo-bloco">
                <span className="rotulo">CÓDIGO DA SALA</span>
                <span className="sala__codigo-valor mono">{info.codigo}</span>
              </div>
              <div className="sala__codigo-bloco">
                <span className="rotulo">ENDEREÇO</span>
                {(info.enderecos?.length ? info.enderecos : [info.endereco]).map((ip) => (
                  <span key={ip} className="mono">
                    {ip}:{info.porta}
                  </span>
                ))}
              </div>
              <span className="texto-suave texto-pequeno sala__dica">
                Na rede, os amigos usam "Entrar em sala" com este código (ou o endereço, se o código não achar). No mesmo
                PC, use "Adicionar jogador neste PC".
              </span>
              {souHost && firewall === false && (
                <div className="aviso-leve sala__firewall" role="status">
                  <span className="texto-pequeno">
                    O Firewall do Windows pode estar bloqueando seus amigos. Libere a sala uma vez (o Windows pede
                    confirmação).
                  </span>
                  <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => void liberarFirewall()} disabled={ocupado}>
                    Liberar no Firewall
                  </button>
                </div>
              )}
            </div>
          )}

          {emSala && roteiro && (
            <div className="painel sala__cena js-entrada">
              <div className="sala__cena-dados">
                <span className="rotulo">CENA DA SALA</span>
                <span className="sala__cena-nome">{roteiro.name || "Cena"}</span>
                <span className="texto-suave texto-pequeno">
                  {mmss(roteiro.duration_ms)} · {roteiro.characters.length} personagens · {roteiro.lines.length} falas
                </span>
              </div>
              <div className="sala__cena-acoes">
                {!souHost && !minhaCena.ready && minhaCena.progress === 0 && (
                  <button type="button" className="botao botao--laranja" onClick={() => void baixar()} disabled={ocupado}>
                    <Icone nome="baixar" tamanho={16} /> Baixar a cena
                  </button>
                )}
                {!souHost && !minhaCena.ready && minhaCena.progress > 0 && (
                  <div className="sala__progresso" role="status" aria-live="polite">
                    <span className="texto-pequeno">Baixando a cena… {minhaCena.progress}%</span>
                    <div className="barra">
                      <div className="barra__preenchida" style={{ width: `${minhaCena.progress}%` }} />
                    </div>
                  </div>
                )}
                {!souHost && minhaCena.ready && <span className="selo-pronto">Cena pronta neste PC</span>}
                {souHost && ["lobby", "character_selection", "results"].includes(sessao!.state) && (
                  <button type="button" className="botao botao--contorno" onClick={() => void abrirCenas("trocar")} disabled={ocupado}>
                    <Icone nome="pasta" tamanho={16} /> Trocar cena
                  </button>
                )}
                {!souHost && ["lobby", "character_selection", "results"].includes(sessao!.state) && (
                  <button type="button" className="botao botao--fantasma botao--pequeno" onClick={() => void abrirCenas("indicar")} disabled={ocupado}>
                    <Icone nome="enviar" tamanho={16} /> Indicar uma cena minha
                  </button>
                )}
              </div>
            </div>
          )}

          {emSala && (sessao!.suggestions?.length ?? 0) > 0 && (
            <div className="painel sala__indicadas js-entrada">
              <span className="rotulo">CENAS INDICADAS</span>
              {sessao!.suggestions.map((c) => (
                <div key={`${c.scene}-${c.version}`} className="sala__indicada">
                  <span>
                    <span className="negrito">{c.name}</span>
                    <span className="texto-suave texto-pequeno">
                      {" "}
                      · {mmss(c.duration_ms)} · {c.characters} personagens · por {participantes.find((x) => x.id === c.by)?.name ?? c.by}
                    </span>
                  </span>
                  {souHost && (
                    <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => void usarIndicada(c.scene, c.version)} disabled={ocupado}>
                      Usar esta
                    </button>
                  )}
                </div>
              ))}
            </div>
          )}

          {emSala && (sessao!.state === "review" || sessao!.state === "results") && (
            <p className="aviso-leve js-entrada">
              {souHost
                ? "A rodada terminou. Troque a cena ou abra a próxima rodada na tela de resultado."
                : "A rodada terminou. Espere o anfitrião abrir a próxima rodada ou trocar a cena."}
            </p>
          )}

          {emSala && (
            <>
              <div className="sala__titulo">
                <h1 className="titulo-grande" ref={aba === "amigos" ? titulo : undefined}>
                  Quem dubla quem?
                </h1>
                <p className="texto-suave">Cada jogador pega um personagem. Personagem sem dono fica com a voz original.</p>
              </div>
              <div className="elenco">
                {(roteiro?.characters ?? []).map((c, ci) => {
                  const dono = sessao!.assignments[c.id];
                  const nomeDono = dono ? (participantes.find((x) => x.id === dono)?.name ?? dono) : null;
                  const cor = p?.characters.some((x) => x.id === c.id) ? corDoPersonagem(p, c.id) : corDoJogador(ci);
                  const falas = roteiro?.lines.filter((l) => l.character === c.id).length ?? 0;
                  const podeMexer = !dono || locais.some((j) => j.id === dono);
                  return (
                    <div key={c.id} className="cartao-personagem js-entrada" style={{ borderColor: dono ? cor : undefined }}>
                      <div className="cartao-personagem__topo">
                        <div className="cartao-personagem__avatar" style={{ background: cor }} aria-hidden="true">
                          {sigla(c.name).slice(0, 1)}
                        </div>
                        <div className="cartao-personagem__dados">
                          <span className="cartao-personagem__nome">{c.name}</span>
                          <span className="texto-suave texto-pequeno">
                            {falas} {falas === 1 ? "fala" : "falas"}
                          </span>
                        </div>
                      </div>
                      <div className="cartao-personagem__dono">
                        <span>{nomeDono ?? "Livre (voz original)"}</span>
                        <button
                          type="button"
                          className="botao botao--contorno botao--pequeno"
                          onClick={() => void trocar(c.id)}
                          disabled={ocupado || !podeMexer || sessao!.state !== "character_selection"}
                        >
                          {dono ? "Trocar" : "Pegar"}
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </>
          )}
          <Aviso texto={erro} aoFechar={() => setErro(null)} />
        </section>

        {emSala && (
          <aside className="sala__lateral">
            <h2 className="rotulo">JOGADORES</h2>
            {participantes.map((j, indice) => {
              const local = locais.some((l) => l.id === j.id);
              const escolhido = entradas[j.id] ?? dispositivos?.entradas.find((d) => d.padrao)?.id ?? "";
              return (
                <div key={j.id} className="cartao-jogador js-entrada">
                  <div className="cartao-jogador__topo">
                    <div className="cartao-jogador__avatar" style={{ background: corDoJogador(indice) }} aria-hidden="true">
                      {j.id === perfil?.id && perfil.avatar ? <Avatar nome={j.name} foto={perfil.avatar} className="avatar__dentro" /> : sigla(j.name)}
                    </div>
                    <div className="cartao-jogador__dados">
                      <span className="negrito">{j.name}</span>
                      <span className="texto-suave texto-pequeno">
                        {j.id === sessao!.host ? "Anfitrião" : "Participante"}
                        {local ? " · este PC" : " · na rede"}
                      </span>
                      <SituacaoDaCena status={statusDe(j.id)} />
                    </div>
                  </div>
                  {local && (
                    <>
                      <label className="campo">
                        <span className="campo__rotulo">Microfone</span>
                        <select className="selecao" value={escolhido} onChange={(e) => void escolherMic(j.id, e.target.value)}>
                          {(dispositivos?.entradas ?? []).length === 0 && <option value="">Nenhum microfone encontrado</option>}
                          {dispositivos?.entradas.map((d) => (
                            <option key={d.id} value={d.id}>
                              {d.nome}
                              {d.padrao ? " (padrão)" : ""}
                            </option>
                          ))}
                        </select>
                      </label>
                      <MedidorMic participante={j.id} compacto />
                    </>
                  )}
                </div>
              );
            })}

            {souHost && sessao!.state === "character_selection" && (
              <form className="sala__adicionar" onSubmit={adicionarJogadorLocal}>
                <label className="campo">
                  <span className="campo__rotulo">Adicionar jogador neste PC</span>
                  <input className="entrada" value={nomeNovo} placeholder={`Jogador ${locais.length + 1}`} onChange={(e) => setNomeNovo(e.target.value)} />
                </label>
                <button type="submit" className="botao botao--contorno botao--pequeno" disabled={ocupado}>
                  <Icone nome="novo-personagem" tamanho={16} /> Adicionar
                </button>
              </form>
            )}

            {souHost ? (
              <button
                type="button"
                className="botao botao--laranja botao--grande"
                onClick={comecar}
                disabled={ocupado || !algumDono || !todosProntos || sessao!.state !== "character_selection"}
                title={todosProntos ? undefined : "Todos precisam ter a cena"}
              >
                {todosProntos ? "Começar a dublagem" : "Esperando todos baixarem a cena"}
              </button>
            ) : (
              <p className="texto-suave texto-pequeno">Escolha seu personagem. O anfitrião começa a dublagem para todos.</p>
            )}
            <span className="texto-suave texto-pequeno">
              Cada um dubla as falas dos seus personagens. O resultado sai quando todos terminarem.
            </span>
          </aside>
        )}
      </main>

      <Modal
        titulo={escolherCena === "trocar" ? "Trocar a cena da sala" : "Indicar uma cena"}
        aberto={escolherCena !== null}
        aoFechar={() => setEscolherCena(null)}
        largura="media"
      >
        <p className="texto-suave texto-pequeno">
          {escolherCena === "trocar"
            ? "Quem já tiver essa cena (mesma versão) não precisa baixar de novo."
            : "O anfitrião vê a sua indicação. Se ele não tiver a cena, ela vai do seu PC para o dele."}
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
                      {mmss(r.duracao_ms)} · {r.personagens} personagens · {r.falas} falas
                      {atual ? " · é a cena da sala" : r.falas === 0 ? " · sem falas marcadas" : ""}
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

function SituacaoDaCena({ status }: { status: { ready: boolean; progress: number } }) {
  if (status.ready) return <span className="situacao situacao--pronto">Pronto</span>;
  if (status.progress > 0) return <span className="situacao situacao--baixando">Baixando {status.progress}%</span>;
  return <span className="situacao situacao--falta">Sem a cena</span>;
}
