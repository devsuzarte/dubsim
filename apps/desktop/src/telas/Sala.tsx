// Tela 4 · Sala (design Sala.dc.html): elenco do mesmo PC ou da sala na rede (LAN).
// Núcleo: iniciarSessao("mesmo_pc" | "lan_host"), entrarSalaLan, infoSalaLan, comandoSessao
// (claim/release/exclude/include/start_recording), listarDispositivos, escolherEntrada.
// Quem decide se um comando vale é o núcleo de sessão no Rust (CLAUDE.md, regra 3).
import { useEffect, useRef, useState } from "react";
import { useAcao, useApp, useEventoNucleo } from "../estado/contexto";
import {
  abrirSelecao,
  cmd,
  comecarGravacao,
  excluidosDaSessao,
  jogadoresDoModo,
  participanteLocalLan,
  pegarPersonagem,
} from "../estado/sessao";
import { useEntradaEscalonada, useIndicadorFlip, useTituloRevelado } from "../animacao/ganchos";
import { Aviso, BotaoVoltar } from "../componentes/Basicos";
import { MedidorMic } from "../componentes/MedidorMic";
import type { Dispositivos, InfoSalaLan } from "../tipos/estudio";
import { corDoJogador, corDoPersonagem } from "../util/cores";
import { sigla } from "../util/formato";

const TECLAS = ["Gravar: Espaço · Refazer: R", "Gravar: Enter · Refazer: Backspace"];

export function Sala() {
  const app = useApp();
  const { nucleo, tela, navegar, projeto, sessao, modo, locais, perfil, definirSessao, definirModo } = app;
  const aba = tela.nome === "sala" ? tela.aba : "local";
  const { rodar, erro, setErro, ocupado } = useAcao();
  const [info, setInfo] = useState<InfoSalaLan | null>(null);
  const [dispositivos, setDispositivos] = useState<Dispositivos | null>(null);
  const [entradas, setEntradas] = useState<Record<string, string>>({});
  const [alvo, setAlvo] = useState("");
  const raiz = useRef<HTMLDivElement | null>(null);
  const titulo = useRef<HTMLHeadingElement | null>(null);
  const abas = useRef<HTMLDivElement | null>(null);
  const capturarAba = useIndicadorFlip(abas, aba);

  useTituloRevelado(titulo);
  useEntradaEscalonada(raiz, ".js-entrada", [sessao?.session_id ?? ""]);

  const modoDaAba = aba === "local" ? "mesmo_pc" : "lan_host";
  const sessaoDaAba = modo === modoDaAba ? sessao : null;
  const souHost = !!sessaoDaAba && locais.some((j) => j.id === sessaoDaAba.host);
  const p = projeto?.projeto;

  // Mesmo PC: cria a sessão de dois jogadores ao abrir a aba.
  useEffect(() => {
    if (aba !== "local" || modo === "mesmo_pc") return;
    let vivo = true;
    const jogadores = jogadoresDoModo("mesmo_pc", perfil);
    void rodar(async () => abrirSelecao(nucleo, await nucleo.iniciarSessao("mesmo_pc", jogadores))).then((s) => {
      if (!vivo || !s) return;
      definirSessao(s);
      definirModo("mesmo_pc", jogadores);
    });
    return () => {
      vivo = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [aba]);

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

  // Convidado da LAN: vai para o estúdio quando o anfitrião começar a gravação.
  useEffect(() => {
    if (sessaoDaAba?.state === "recording" && !souHost) navegar({ nome: "estudio" });
  }, [sessaoDaAba?.state, souHost, navegar]);

  async function criarSala() {
    const jogadores = jogadoresDoModo("lan_host", perfil);
    const s = await rodar(async () => abrirSelecao(nucleo, await nucleo.iniciarSessao("lan_host", jogadores)));
    if (!s) return;
    definirSessao(s);
    definirModo("lan_host", jogadores);
    setInfo(await nucleo.infoSalaLan().catch(() => null));
  }

  async function entrar() {
    const nome = perfil?.nome ?? "Convidado";
    const s = await rodar(() => nucleo.entrarSalaLan(alvo.trim(), nome));
    if (!s) return;
    const eu = participanteLocalLan(s, perfil, nome);
    definirSessao(s);
    definirModo("lan_host", eu ? [eu] : []);
    setInfo(await nucleo.infoSalaLan().catch(() => null));
  }

  async function trocar(personagem: string) {
    if (!sessaoDaAba) return;
    const excl = excluidosDaSessao(sessaoDaAba.session_id);
    const dono = sessaoDaAba.assignments[personagem];
    // Ciclo do design: livre → J1 → J2 → livre (no mesmo PC); livre ↔ eu (na LAN).
    const ordem = locais.map((j) => j.id);
    const i = dono ? ordem.indexOf(dono) : -1;
    const proximo = dono && i < 0 ? null : ordem[i + 1] ?? null;
    const s = await rodar(async () => {
      if (proximo) return pegarPersonagem(nucleo, sessaoDaAba, proximo, personagem, excl);
      return nucleo.comandoSessao(dono!, cmd.liberar(personagem));
    });
    if (s) definirSessao(s);
  }

  async function escolherMic(participante: string, id: string) {
    setEntradas((e) => ({ ...e, [participante]: id }));
    await rodar(() => nucleo.escolherEntrada(participante, id));
  }

  async function comecar() {
    if (!sessaoDaAba || !p) return;
    const s = await rodar(() => comecarGravacao(nucleo, sessaoDaAba, p, excluidosDaSessao(sessaoDaAba.session_id)));
    if (!s) return;
    definirSessao(s);
    if (s.state === "recording") navegar({ nome: "estudio" });
  }

  function trocarAba(nova: "local" | "lan") {
    if (nova === aba) return;
    capturarAba();
    navegar({ nome: "sala", aba: nova });
  }

  const algumDono = !!sessaoDaAba && Object.keys(sessaoDaAba.assignments).length > 0;
  const participantes = sessaoDaAba?.participants ?? [];

  return (
    <div className="tela tela--sala" ref={raiz}>
      <header className="topo">
        <BotaoVoltar rotulo="Voltar ao início" aoClicar={() => navegar({ nome: "inicio" })} />
        <span className="topo__titulo">Montar o elenco</span>
        <div role="tablist" aria-label="Modo" className="abas" ref={abas}>
          {(["local", "lan"] as const).map((a) => (
            <button
              key={a}
              type="button"
              role="tab"
              aria-selected={aba === a}
              className={`abas__item${aba === a ? " abas__item--ativa" : ""}`}
              onClick={() => trocarAba(a)}
            >
              {aba === a && <span className="abas__fundo" data-flip-id="aba-ativa" aria-hidden="true" />}
              <span className="abas__texto">{a === "local" ? "Mesmo PC" : "Na rede (LAN)"}</span>
            </button>
          ))}
        </div>
        <span className="texto-suave texto-pequeno">{p ? `Cena: ${p.name}` : "Nenhuma cena aberta"}</span>
      </header>

      <main className="sala">
        <section className="sala__principal">
          {aba === "lan" && !sessaoDaAba && (
            <div className="sala__entrar js-entrada">
              <div className="painel">
                <h2 className="titulo-painel">Criar uma sala</h2>
                <p className="texto-suave texto-pequeno">
                  {p ? `Você hospeda a cena «${p.name}». Os outros entram pelo código.` : "Abra ou importe uma cena antes de criar a sala."}
                </p>
                <button type="button" className="botao botao--laranja" onClick={criarSala} disabled={!p || ocupado}>
                  Criar sala com esta cena
                </button>
              </div>
              <form
                className="painel"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (alvo.trim()) void entrar();
                }}
              >
                <h2 className="titulo-painel">Entrar numa sala</h2>
                <label className="campo">
                  <span className="campo__rotulo">Código da sala ou endereço do anfitrião</span>
                  <input
                    className="entrada mono"
                    value={alvo}
                    placeholder="ABC234 ou 192.168.0.10:47800"
                    onChange={(e) => setAlvo(e.target.value)}
                    autoComplete="off"
                  />
                </label>
                <button type="submit" className="botao botao--ciano" disabled={!alvo.trim() || ocupado}>
                  {ocupado ? "Procurando…" : "Entrar"}
                </button>
              </form>
            </div>
          )}

          {aba === "lan" && sessaoDaAba && info && (
            <div className="sala__codigo js-entrada">
              <div className="sala__codigo-bloco">
                <span className="rotulo">CÓDIGO DA SALA</span>
                <span className="sala__codigo-valor mono">{info.codigo}</span>
              </div>
              <div className="sala__codigo-bloco">
                <span className="rotulo">ENDEREÇO DO ANFITRIÃO</span>
                <span className="mono">
                  {info.endereco}:{info.porta}
                </span>
              </div>
              <span className="texto-suave texto-pequeno sala__dica">
                Os outros entram pela tela inicial, em "Na rede", digitando o código. A cena vai junto; quem quiser jogar
                depois também pode receber o pacote .dub.
              </span>
            </div>
          )}

          {sessaoDaAba && (
            <>
              <div className="sala__titulo">
                <h1 className="titulo-grande" ref={titulo}>
                  Quem dubla quem?
                </h1>
                <p className="texto-suave">Cada jogador pega um personagem. Personagem sem dono fica com a voz original.</p>
              </div>
              <div className="elenco">
                {(p?.characters ?? []).map((c) => {
                  const dono = sessaoDaAba.assignments[c.id];
                  const nomeDono = dono ? participantes.find((x) => x.id === dono)?.name ?? dono : null;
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
                          disabled={ocupado || !podeMexer || sessaoDaAba.state !== "character_selection"}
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

        <aside className="sala__lateral">
          <h2 className="rotulo">JOGADORES</h2>
          {participantes.map((j) => {
            const indiceLocal = locais.findIndex((l) => l.id === j.id);
            const local = indiceLocal >= 0;
            const indiceSessao = participantes.indexOf(j);
            const cor = corDoJogador(indiceSessao);
            const escolhido = entradas[j.id] ?? dispositivos?.entradas.find((d) => d.padrao)?.id ?? "";
            return (
              <div key={j.id} className="cartao-jogador js-entrada">
                <div className="cartao-jogador__topo">
                  <div className="cartao-jogador__avatar" style={{ background: cor }} aria-hidden="true">
                    {sigla(j.name)}
                  </div>
                  <div className="cartao-jogador__dados">
                    <span className="negrito">{j.name}</span>
                    <span className="texto-suave texto-pequeno">
                      {j.id === sessaoDaAba?.host ? "Anfitrião" : "Participante"}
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
                    {modo === "mesmo_pc" && <span className="texto-suave texto-pequeno">{TECLAS[indiceLocal] ?? ""}</span>}
                  </>
                )}
              </div>
            );
          })}
          {sessaoDaAba && souHost && (
            <button type="button" className="botao botao--laranja botao--grande" onClick={comecar} disabled={ocupado || !algumDono}>
              Começar a gravação
            </button>
          )}
          {sessaoDaAba && !souHost && (
            <p className="texto-suave texto-pequeno">Escolha seu personagem. O anfitrião começa a gravação para todos.</p>
          )}
          {sessaoDaAba && (
            <span className="texto-suave texto-pequeno">
              {aba === "lan"
                ? "Só o anfitrião começa. Quem cair pode voltar com o mesmo código; os takes já enviados ficam guardados."
                : "Os dois gravam na mesma tela, um de cada vez, cada um no seu microfone."}
            </span>
          )}
        </aside>
      </main>
    </div>
  );
}
