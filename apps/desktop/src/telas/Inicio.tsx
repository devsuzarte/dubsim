// Tela 1 · Início — revisão de 30/11/2026: a cena a dublar é escolhida aqui, na biblioteca
// (projetos salvos: importados de MP4 ou .dub, editados ou gravados). Para cada cena:
// dublar sozinho, dublar com amigos (mesmo PC e rede juntos) ou editar. Sem o card de
// desafio. Núcleo: biblioteca, abrirProjeto, importarMp4, importarPacote, iniciarSessao.
import { useEffect, useRef, useState } from "react";
import { useAcao, useApp } from "../estado/contexto";
import { jogadoresDoModo, prepararSozinho } from "../estado/sessao";
import { useEntradaEscalonada, useTituloRevelado } from "../animacao/ganchos";
import { Aviso } from "../componentes/Basicos";
import { Icone } from "../componentes/Icone";
import type { ProjetoAberto, ProjetoResumo } from "../tipos/projeto";
import { COR, corDaClassificacao } from "../util/cores";
import { mmss, sigla } from "../util/formato";

export function Inicio() {
  const app = useApp();
  const { nucleo, perfil, navegar, definirProjeto, definirSessao, definirModo } = app;
  const [biblioteca, setBiblioteca] = useState<ProjetoResumo[] | null>(null);
  const [escolhida, setEscolhida] = useState<string | null>(null);
  const { rodar, erro, setErro, ocupado } = useAcao();
  const [importando, setImportando] = useState(false);
  const titulo = useRef<HTMLHeadingElement | null>(null);
  const raiz = useRef<HTMLDivElement | null>(null);

  useTituloRevelado(titulo);
  useEntradaEscalonada(raiz, ".js-entrada", [biblioteca !== null]);

  useEffect(() => {
    let vivo = true;
    nucleo
      .biblioteca()
      .then((r) => {
        if (!vivo) return;
        setBiblioteca(r);
        setEscolhida((e) => e ?? app.projeto?.pasta ?? r[0]?.pasta ?? null);
      })
      .catch(() => vivo && setBiblioteca([]));
    return () => {
      vivo = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [nucleo]);

  async function abrir(pasta: string): Promise<ProjetoAberto | undefined> {
    if (app.projeto?.pasta === pasta) return app.projeto;
    const p = await rodar(() => nucleo.abrirProjeto(pasta));
    if (p) definirProjeto(p);
    return p;
  }

  async function importarMp4() {
    const caminho = await rodar(() => nucleo.escolherArquivoMp4());
    if (!caminho) return;
    setImportando(true);
    const p = await rodar(() => nucleo.importarMp4(caminho));
    setImportando(false);
    if (!p) return;
    definirProjeto(p);
    navegar({ nome: "editor" });
  }

  async function abrirPacote() {
    const caminho = await rodar(() => nucleo.escolherArquivoDub());
    if (!caminho) return;
    setImportando(true);
    const p = await rodar(() => nucleo.importarPacote(caminho));
    setImportando(false);
    if (!p) return;
    definirProjeto(p);
    setBiblioteca((b) => [
      { pasta: p.pasta, nome: p.projeto.name, duracao_ms: p.projeto.duration_ms, personagens: p.projeto.characters.length, falas: p.projeto.lines.length, classificacao: null, atualizado_em_ms: Date.now() },
      ...(b ?? []).filter((x) => x.pasta !== p.pasta),
    ]);
    setEscolhida(p.pasta);
  }

  async function dublarSozinho(pasta: string) {
    const p = await abrir(pasta);
    if (!p) return;
    const jogadores = jogadoresDoModo("sozinho", perfil);
    const s = await rodar(async () =>
      prepararSozinho(nucleo, await nucleo.iniciarSessao("sozinho", jogadores), p.projeto, jogadores[0]!.id),
    );
    if (!s) return;
    definirSessao(s);
    definirModo("sozinho", jogadores);
    navegar({ nome: "estudio" });
  }

  async function dublarComAmigos(pasta: string) {
    if (await abrir(pasta)) navegar({ nome: "sala", aba: "amigos" });
  }

  async function editar(pasta: string) {
    if (await abrir(pasta)) navegar({ nome: "editor" });
  }

  const progresso =
    perfil && perfil.xp_proximo_nivel > perfil.xp_nivel_atual
      ? Math.max(0, Math.min(1, (perfil.xp - perfil.xp_nivel_atual) / (perfil.xp_proximo_nivel - perfil.xp_nivel_atual)))
      : 0;
  const cena = biblioteca?.find((b) => b.pasta === escolhida) ?? null;
  const prontaParaDublar = !!cena && cena.falas > 0;

  return (
    <div className="tela tela--inicio" ref={raiz}>
      <header className="topo topo--inicio">
        <div className="marca">
          <span className="marca__logo" aria-hidden="true">
            <Icone nome="logo" tamanho={20} />
          </span>
          <span className="marca__nome">Simulador de Dublagem</span>
        </div>
        <div className="perfil" aria-label="Perfil">
          <div className="perfil__avatar" aria-hidden="true">
            {sigla(perfil?.nome ?? "Jogador 1")}
          </div>
          <div className="perfil__dados">
            <span className="perfil__texto">
              {perfil ? `${perfil.nome} · Nível ${perfil.nivel}` : "Carregando perfil…"}
            </span>
            <div className="barra barra--fina" aria-hidden="true">
              <div className="barra__preenchida barra__preenchida--ciano" style={{ width: `${progresso * 100}%` }} />
            </div>
          </div>
        </div>
      </header>

      <main className="inicio">
        <section className="inicio__topo">
          <div className="heroi">
            <span className="sobretitulo">● ESTÚDIO ABERTO</span>
            <h1 className="heroi__titulo" ref={titulo}>
              Escolha a cena.
              <br />
              Dê a sua voz a ela.
            </h1>
          </div>
          <div className="heroi__acoes">
            <button type="button" className="botao botao--contorno" onClick={importarMp4} disabled={importando}>
              <Icone nome="enviar" tamanho={16} /> {importando ? "Importando…" : "Importar vídeo MP4"}
            </button>
            <button type="button" className="botao botao--contorno" onClick={abrirPacote} disabled={importando}>
              <Icone nome="pacote" tamanho={16} /> Abrir pacote .dub
            </button>
            <button type="button" className="botao botao--contorno" onClick={() => navegar({ nome: "sala", aba: "entrar" })}>
              <Icone nome="entrar" tamanho={16} /> Entrar numa sala
            </button>
          </div>
        </section>

        <Aviso texto={erro} aoFechar={() => setErro(null)} />

        <div className="biblioteca">
          <section className="biblioteca__lista" aria-labelledby="titulo-biblioteca">
            <h2 className="titulo-secao" id="titulo-biblioteca">
              Sua biblioteca
            </h2>
            {biblioteca === null && <p className="texto-suave">Carregando…</p>}
            {biblioteca?.length === 0 && (
              <p className="texto-suave">Nenhuma cena ainda. Importe um MP4 ou abra um pacote .dub.</p>
            )}
            <ul className="cenas" role="listbox" aria-label="Cenas da biblioteca">
              {biblioteca?.map((r) => {
                const sel = r.pasta === escolhida;
                return (
                  <li key={r.pasta} className="js-entrada">
                    <button
                      type="button"
                      role="option"
                      aria-selected={sel}
                      className={`cena${sel ? " cena--escolhida" : ""}`}
                      onClick={() => setEscolhida(r.pasta)}
                      onDoubleClick={() => r.falas > 0 && void dublarSozinho(r.pasta)}
                    >
                      <span className="cena__miniatura" aria-hidden="true">
                        <span className="cena__duracao">{mmss(r.duracao_ms)}</span>
                      </span>
                      <span className="cena__dados">
                        <span className="cena__nome">{r.nome}</span>
                        <span className="cena__info">
                          {r.personagens} {r.personagens === 1 ? "personagem" : "personagens"} · {r.falas}{" "}
                          {r.falas === 1 ? "fala" : "falas"}
                        </span>
                      </span>
                      <span className="cena__nota" style={{ color: r.classificacao ? corDaClassificacao(r.classificacao) : COR.secundario }}>
                        {r.classificacao ?? "—"}
                      </span>
                    </button>
                  </li>
                );
              })}
            </ul>
          </section>

          <aside className="biblioteca__acao js-entrada" aria-label="Cena escolhida">
            {cena ? (
              <>
                <span className="rotulo">CENA ESCOLHIDA</span>
                <h2 className="biblioteca__titulo">{cena.nome}</h2>
                <p className="texto-suave texto-pequeno">
                  {mmss(cena.duracao_ms)} · {cena.personagens} {cena.personagens === 1 ? "personagem" : "personagens"} ·{" "}
                  {cena.falas} {cena.falas === 1 ? "fala" : "falas"}
                </p>
                {!prontaParaDublar && (
                  <p className="texto-pequeno aviso-leve">Esta cena ainda não tem falas marcadas. Abra no editor para separar as vozes e marcar as falas.</p>
                )}
                <button
                  type="button"
                  className="modo modo--sozinho"
                  onClick={() => void dublarSozinho(cena.pasta)}
                  disabled={!prontaParaDublar || ocupado}
                >
                  <Icone nome="microfone" tamanho={22} />
                  <span className="modo__textos">
                    <span className="modo__nome">Dublar sozinho</span>
                    <span className="modo__texto">Você grava todas as falas, no seu ritmo.</span>
                  </span>
                </button>
                <button
                  type="button"
                  className="modo modo--amigos"
                  onClick={() => void dublarComAmigos(cena.pasta)}
                  disabled={!prontaParaDublar || ocupado}
                >
                  <Icone nome="dupla" tamanho={22} />
                  <span className="modo__textos">
                    <span className="modo__nome">Dublar com amigos</span>
                    <span className="modo__texto">No mesmo PC e pela rede, cada um com seu personagem.</span>
                  </span>
                </button>
                <button type="button" className="botao botao--fantasma" onClick={() => void editar(cena.pasta)} disabled={ocupado}>
                  <Icone nome="editar" tamanho={16} /> Editar cena
                </button>
              </>
            ) : (
              <p className="texto-suave">Escolha uma cena na biblioteca.</p>
            )}
          </aside>
        </div>
      </main>
    </div>
  );
}
