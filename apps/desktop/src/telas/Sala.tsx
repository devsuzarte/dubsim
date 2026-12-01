// Tela 4 · Sala — revisão de 30/11/2026: "Dublar com amigos" junta mesmo PC e rede.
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
import { Icone } from "../componentes/Icone";
import { MedidorMic } from "../componentes/MedidorMic";
import type { Dispositivos, InfoSalaLan, JogadorLocal } from "../tipos/estudio";
import { corDoJogador, corDoPersonagem } from "../util/cores";
import { sigla } from "../util/formato";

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
  const raiz = useRef<HTMLDivElement | null>(null);
  const titulo = useRef<HTMLHeadingElement | null>(null);

  useTituloRevelado(titulo);
  useEntradaEscalonada(raiz, ".js-entrada", [sessao?.session_id ?? ""]);

  const emSala =
    modo === "lan_host" && !!sessao && ["lobby", "character_selection", "recording"].includes(sessao.state);
  const souHost = emSala && locais.some((j) => j.id === sessao!.host);
  const p = projeto?.projeto;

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

  async function comecar() {
    if (!sessao || !p) return;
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
        <BotaoVoltar rotulo="Voltar ao início" aoClicar={() => navegar({ nome: "inicio" })} />
        <span className="topo__titulo">{aba === "entrar" && !emSala ? "Entrar em sala" : souHost || aba === "amigos" ? "Hospedar sala" : "Sala"}</span>
        <span className="topo__espaco" />
        {p && emSala && <span className="texto-suave texto-pequeno">Cena: {p.name}</span>}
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
              <p className="texto-suave">Peça o código da sala (ou o endereço) a quem está hospedando. A cena vem junto.</p>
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

          {emSala && (
            <>
              <div className="sala__titulo">
                <h1 className="titulo-grande" ref={aba === "amigos" ? titulo : undefined}>
                  Quem dubla quem?
                </h1>
                <p className="texto-suave">Cada jogador pega um personagem. Personagem sem dono fica com a voz original.</p>
              </div>
              <div className="elenco">
                {(p?.characters ?? []).map((c) => {
                  const dono = sessao!.assignments[c.id];
                  const nomeDono = dono ? (participantes.find((x) => x.id === dono)?.name ?? dono) : null;
                  const cor = corDoPersonagem(p, c.id);
                  const falas = p?.lines.filter((l) => l.character === c.id).length ?? 0;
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
                      {sigla(j.name)}
                    </div>
                    <div className="cartao-jogador__dados">
                      <span className="negrito">{j.name}</span>
                      <span className="texto-suave texto-pequeno">
                        {j.id === sessao!.host ? "Anfitrião" : "Participante"}
                        {local ? " · este PC" : " · na rede"}
                      </span>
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
              <button type="button" className="botao botao--laranja botao--grande" onClick={comecar} disabled={ocupado || !algumDono}>
                Começar a dublagem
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
    </div>
  );
}
