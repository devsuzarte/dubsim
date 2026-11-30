// Tela 1 · Início (design Main.dc.html).
// Núcleo: biblioteca, escolherArquivoDub → importarPacote, escolherArquivoMp4 → importarMp4, abrirProjeto,
// escolherPastaProjeto, iniciarSessao("sozinho") + comandoSessao(start_character_selection).
import { useEffect, useRef, useState } from "react";
import { useAcao, useApp } from "../estado/contexto";
import { abrirSelecao, jogadoresDoModo } from "../estado/sessao";
import { useEntradaEscalonada, useTituloRevelado } from "../animacao/ganchos";
import { Aviso } from "../componentes/Basicos";
import { Icone, IconeSozinho } from "../componentes/Icone";
import type { ProjetoAberto, ProjetoResumo } from "../tipos/projeto";
import { corDaClassificacao } from "../util/cores";
import { mmss, sigla } from "../util/formato";

export function Inicio() {
  const app = useApp();
  const { nucleo, perfil, navegar, definirProjeto, definirSessao, definirModo } = app;
  const [recentes, setRecentes] = useState<ProjetoResumo[] | null>(null);
  const { rodar, erro, setErro, ocupado } = useAcao();
  const [importando, setImportando] = useState(false);
  const [semFalas, setSemFalas] = useState(false);
  const titulo = useRef<HTMLHeadingElement | null>(null);
  const raiz = useRef<HTMLDivElement | null>(null);

  useTituloRevelado(titulo);
  useEntradaEscalonada(raiz, ".js-entrada", [recentes !== null]);

  useEffect(() => {
    let vivo = true;
    nucleo
      .biblioteca()
      .then((r) => vivo && setRecentes(r))
      .catch(() => vivo && setRecentes([]));
    return () => {
      vivo = false;
    };
  }, [nucleo]);

  async function importar() {
    setSemFalas(false);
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
    setSemFalas(false);
    const caminho = await rodar(() => nucleo.escolherArquivoDub());
    if (!caminho) return;
    setImportando(true);
    const p = await rodar(() => nucleo.importarPacote(caminho));
    setImportando(false);
    if (!p) return;
    definirProjeto(p);
    // Pacote com falas marcadas já pode ser jogado; sem falas, vai para o editor.
    if (p.projeto.lines.length > 0) await jogarSozinho(p);
    else navegar({ nome: "editor" });
  }

  /** Projeto aberto agora, ou o mais recente. */
  async function garantirProjeto(): Promise<ProjetoAberto | undefined> {
    if (app.projeto) return app.projeto;
    const primeiro = recentes?.[0];
    if (!primeiro) {
      setErro("Importe um vídeo MP4 para começar.");
      return undefined;
    }
    const p = await rodar(() => nucleo.abrirProjeto(primeiro.pasta));
    if (p) definirProjeto(p);
    return p;
  }

  async function jogarSozinho(p?: ProjetoAberto) {
    setSemFalas(false);
    const aberto = p ?? (await garantirProjeto());
    if (!aberto) return;
    const jogadores = jogadoresDoModo("sozinho", perfil);
    const s = await rodar(async () => abrirSelecao(nucleo, await nucleo.iniciarSessao("sozinho", jogadores)));
    if (!s) {
      setSemFalas(true);
      return;
    }
    definirSessao(s);
    definirModo("sozinho", jogadores);
    navegar({ nome: "estudio" });
  }

  async function abrirRecente(r: ProjetoResumo) {
    const p = await rodar(() => nucleo.abrirProjeto(r.pasta));
    if (!p) return;
    definirProjeto(p);
    await jogarSozinho(p);
  }

  async function abrirPasta() {
    const pasta = await rodar(() => nucleo.escolherPastaProjeto());
    if (!pasta) return;
    const p = await rodar(() => nucleo.abrirProjeto(pasta));
    if (!p) return;
    definirProjeto(p);
    navegar({ nome: "editor" });
  }

  async function irParaSala(aba: "local" | "lan") {
    if (aba === "local" && !(await garantirProjeto())) return;
    navegar({ nome: "sala", aba });
  }

  const progresso =
    perfil && perfil.xp_proximo_nivel > perfil.xp_nivel_atual
      ? Math.max(0, Math.min(1, (perfil.xp - perfil.xp_nivel_atual) / (perfil.xp_proximo_nivel - perfil.xp_nivel_atual)))
      : 0;

  return (
    <div className="tela tela--inicio" ref={raiz}>
      <header className="topo topo--inicio">
        <div className="marca">
          <Icone nome="logo" tamanho={32} />
          <span className="marca__nome">Simulador de Dublagem</span>
        </div>
        <nav aria-label="Principal" className="nav">
          <button type="button" className="nav__item nav__item--ativo" aria-current="page">
            Início
          </button>
          <button type="button" className="nav__item" onClick={abrirPasta}>
            Projetos
          </button>
          <button type="button" className="nav__item" aria-disabled="true" title="Em breve">
            Conquistas
          </button>
          <button type="button" className="nav__item" aria-disabled="true" title="Em breve">
            Configurações
          </button>
        </nav>
        <div className="perfil" aria-label="Perfil">
          <div className="perfil__avatar" aria-hidden="true">
            {perfil ? sigla(perfil.nome) : "J1"}
          </div>
          <div className="perfil__dados">
            <span className="perfil__texto">
              {perfil ? `${perfil.nome} · Nível ${perfil.nivel}` : "Carregando perfil…"}
            </span>
            <div
              className="barra barra--fina"
              role="progressbar"
              aria-label="Experiência até o próximo nível"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(progresso * 100)}
            >
              <div className="barra__preenchida barra__preenchida--ciano" style={{ width: `${progresso * 100}%` }} />
            </div>
          </div>
        </div>
      </header>

      <main className="inicio">
        <section className="inicio__principal">
          <div className="heroi">
            <span className="sobretitulo">● ESTÚDIO ABERTO</span>
            <h1 className="heroi__titulo" ref={titulo}>
              Pegue qualquer cena.
              <br />
              Dê a sua voz a ela.
            </h1>
            <p className="heroi__texto">
              Suba um MP4 ou abra um pacote .dub, separe as vozes em camadas, escolha o personagem e grave por cima,
              sozinho ou com amigos.
            </p>
            <div className="heroi__acoes">
              <button type="button" className="botao botao--laranja botao--grande" onClick={importar} disabled={importando}>
                <Icone nome="enviar" />
                {importando ? "Importando o vídeo…" : "Importar vídeo MP4"}
              </button>
              <button type="button" className="botao botao--ciano botao--grande" onClick={abrirPacote} disabled={importando}>
                <Icone nome="enviar" />
                Abrir pacote .dub
              </button>
              <button
                type="button"
                className="botao botao--contorno botao--grande"
                onClick={() => (recentes?.[0] ? abrirRecente(recentes[0]) : jogarSozinho())}
                disabled={ocupado || recentes?.length === 0}
              >
                Continuar último projeto
              </button>
            </div>
            <Aviso texto={erro} aoFechar={() => setErro(null)} />
            {app.projeto && !importando && (
              <div className="cena-aberta js-entrada" role="status">
                <span className="texto-pequeno">
                  Cena aberta: <strong>{app.projeto.projeto.name}</strong>
                  {" · "}
                  {app.projeto.projeto.lines.length} {app.projeto.projeto.lines.length === 1 ? "fala" : "falas"}
                </span>
                <div className="linha-botoes">
                  <button type="button" className="botao botao--laranja botao--pequeno" onClick={() => jogarSozinho(app.projeto!)}>
                    Jogar
                  </button>
                  <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => navegar({ nome: "editor" })}>
                    Editar
                  </button>
                </div>
              </div>
            )}
            {semFalas && app.projeto && (
              <button type="button" className="botao botao--contorno" onClick={() => navegar({ nome: "editor" })}>
                Abrir no editor para marcar as falas
              </button>
            )}
          </div>

          <div className="modos">
            <h2 className="titulo-secao">Como você quer jogar?</h2>
            <div className="modos__grade">
              <button type="button" className="cartao-modo js-entrada" onClick={() => jogarSozinho()}>
                <IconeSozinho />
                <span className="cartao-modo__nome">Sozinho</span>
                <span className="cartao-modo__texto">Grave um ou todos os personagens, fala por fala, no seu ritmo.</span>
                <span className="cartao-modo__acao cartao-modo__acao--laranja">Jogar →</span>
              </button>
              <button type="button" className="cartao-modo js-entrada" onClick={() => irParaSala("local")}>
                <Icone nome="dupla" tamanho={40} className="icone-ciano" />
                <span className="cartao-modo__nome">Mesmo PC</span>
                <span className="cartao-modo__texto">Dois jogadores, cada um com seu microfone e seu personagem.</span>
                <span className="cartao-modo__acao cartao-modo__acao--ciano">Montar dupla →</span>
              </button>
              <button type="button" className="cartao-modo js-entrada" onClick={() => irParaSala("lan")}>
                <Icone nome="rede" tamanho={40} className="icone-ciano" />
                <span className="cartao-modo__nome">Na rede (LAN)</span>
                <span className="cartao-modo__texto">Crie uma sala ou entre com o código. Cada um grava no seu PC.</span>
                <span className="cartao-modo__acao cartao-modo__acao--ciano">Criar ou entrar →</span>
              </button>
            </div>
          </div>
        </section>

        <aside className="inicio__lateral">
          <section className="painel js-entrada" aria-labelledby="titulo-recentes">
            <div className="painel__topo">
              <h2 className="titulo-painel" id="titulo-recentes">
                Sua biblioteca
              </h2>
              <button type="button" className="link" onClick={abrirPasta}>
                Abrir pasta…
              </button>
            </div>
            {recentes === null && <p className="texto-suave">Carregando…</p>}
            {recentes?.length === 0 && <p className="texto-suave">Nenhuma cena ainda. Importe um MP4 ou abra um pacote .dub.</p>}
            <ul className="recentes">
              {recentes?.map((r) => (
                <li key={r.pasta}>
                  <button type="button" className="recente" onClick={() => abrirRecente(r)}>
                    <span className="recente__miniatura">
                      <span className="recente__duracao">{mmss(r.duracao_ms)}</span>
                    </span>
                    <span className="recente__dados">
                      <span className="recente__nome">{r.nome}</span>
                      <span className="recente__info">
                        {r.personagens} {r.personagens === 1 ? "personagem" : "personagens"} · {r.falas}{" "}
                        {r.falas === 1 ? "fala" : "falas"}
                      </span>
                    </span>
                    <span
                      className="recente__nota"
                      style={{ color: corDaClassificacao(r.classificacao) }}
                      aria-label={r.classificacao ? `Classificação ${r.classificacao}` : "Sem nota"}
                    >
                      {r.classificacao ?? "—"}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          </section>

          <section className="desafio js-entrada" aria-labelledby="titulo-desafio">
            <span className="desafio__rotulo">DESAFIO</span>
            <h2 className="desafio__titulo" id="titulo-desafio">
              Acerte o tempo de todas as falas de uma cena
            </h2>
            <p className="desafio__texto">Os desafios cumpridos aparecem no resultado de cada cena e contam experiência.</p>
            <button type="button" className="botao botao--escuro" onClick={() => jogarSozinho()}>
              Aceitar desafio
            </button>
          </section>
        </aside>
      </main>
    </div>
  );
}
