// Tela 1 · Início — revisões de 30/11/2026: a cena a dublar é escolhida aqui, na biblioteca.
// - "Importar vídeo": um pacote .dub entra na biblioteca;
// - "Criar novo vídeo": a partir de um MP4 ou de um .dub, abre direto no editor;
// - botão direito numa cena (ou o botão ⋯): editar, renomear ou remover;
// - "Dublar sozinho" e, sob "Multijogador", "Hospedar sala" e "Entrar em sala".
// Revisão de 01/12/2026: sem nível/XP; o chip do perfil abre "Seu perfil" (nome e foto/GIF até 4 MB).
// Núcleo: biblioteca, abrirProjeto, importarMp4, importarPacote, renomearCena,
// removerDaBiblioteca, iniciarSessao.
import { useCallback, useEffect, useRef, useState, type ChangeEvent, type MouseEvent as ME } from "react";
import { useAcao, useApp } from "../estado/contexto";
import { jogadoresDoModo, prepararSozinho } from "../estado/sessao";
import { useEntradaEscalonada, useTituloRevelado } from "../animacao/ganchos";
import { Aviso } from "../componentes/Basicos";
import { Avatar } from "../componentes/Avatar";
import { Icone } from "../componentes/Icone";
import { Modal } from "../componentes/Modal";
import type { ProjetoAberto, ProjetoResumo } from "../tipos/projeto";
import { COR, corDaClassificacao } from "../util/cores";
import { mmss } from "../util/formato";

const MAX_FOTO = 4 * 1024 * 1024;

export function Inicio() {
  const app = useApp();
  const { nucleo, perfil, navegar, definirProjeto, definirSessao, definirModo, recarregarPerfil } = app;
  const [editarPerfil, setEditarPerfil] = useState<string | null>(null);
  const seletorFoto = useRef<HTMLInputElement | null>(null);
  const fecharPerfil = useCallback(() => setEditarPerfil(null), []);
  const [biblioteca, setBiblioteca] = useState<ProjetoResumo[] | null>(null);
  const [escolhida, setEscolhida] = useState<string | null>(null);
  const { rodar, erro, setErro, ocupado } = useAcao();
  const [importando, setImportando] = useState(false);
  const [criar, setCriar] = useState(false);
  const [menu, setMenu] = useState<{ pasta: string; x: number; y: number } | null>(null);
  const [renomear, setRenomear] = useState<{ pasta: string; nome: string } | null>(null);
  const [remover, setRemover] = useState<ProjetoResumo | null>(null);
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

  const resumoDe = (p: ProjetoAberto): ProjetoResumo => ({
    pasta: p.pasta,
    nome: p.projeto.name,
    duracao_ms: p.projeto.duration_ms,
    personagens: p.projeto.characters.length,
    falas: p.projeto.lines.length,
    classificacao: null,
    atualizado_em_ms: Date.now(),
  });
  const naBiblioteca = (p: ProjetoAberto) => {
    setBiblioteca((b) => [resumoDe(p), ...(b ?? []).filter((x) => x.pasta !== p.pasta)]);
    setEscolhida(p.pasta);
  };

  /** "Importar vídeo": o pacote .dub entra na biblioteca, pronto para dublar. */
  async function importarVideo() {
    const caminho = await rodar(() => nucleo.escolherArquivoDub());
    if (!caminho) return;
    setImportando(true);
    const p = await rodar(() => nucleo.importarPacote(caminho));
    setImportando(false);
    if (!p) return;
    definirProjeto(p);
    naBiblioteca(p);
  }

  /** "Criar novo vídeo": a partir de um MP4 ou de um .dub, direto no editor. */
  async function criarDe(origem: "mp4" | "dub") {
    const caminho = await rodar(() => (origem === "mp4" ? nucleo.escolherArquivoMp4() : nucleo.escolherArquivoDub()));
    if (!caminho) return;
    setCriar(false);
    setImportando(true);
    const p = await rodar(() => (origem === "mp4" ? nucleo.importarMp4(caminho) : nucleo.importarPacote(caminho)));
    setImportando(false);
    if (!p) return;
    definirProjeto(p);
    navegar({ nome: "editor" });
  }

  function abrirMenu(e: ME, pasta: string) {
    e.preventDefault();
    setEscolhida(pasta);
    setMenu({ pasta, x: e.clientX, y: e.clientY });
  }

  async function confirmarRenomear() {
    if (!renomear) return;
    const nome = renomear.nome.trim();
    if (!nome) return;
    const ok = await rodar(async () => {
      await nucleo.renomearCena(renomear.pasta, nome);
      return true;
    });
    if (!ok) return;
    setBiblioteca((b) => (b ?? []).map((x) => (x.pasta === renomear.pasta ? { ...x, nome } : x)));
    if (app.projeto?.pasta === renomear.pasta) definirProjeto({ ...app.projeto, projeto: { ...app.projeto.projeto, name: nome } });
    setRenomear(null);
  }

  async function confirmarRemover() {
    if (!remover) return;
    const pasta = remover.pasta;
    const ok = await rodar(async () => {
      await nucleo.removerDaBiblioteca(pasta);
      return true;
    });
    if (!ok) return;
    const resto = (biblioteca ?? []).filter((x) => x.pasta !== pasta);
    setBiblioteca(resto);
    if (escolhida === pasta) setEscolhida(resto[0]?.pasta ?? null);
    if (app.projeto?.pasta === pasta) definirProjeto(null);
    setRemover(null);
  }

  // fecha o menu de contexto com clique fora, rolagem ou Esc
  useEffect(() => {
    if (!menu) return;
    const fechar = () => setMenu(null);
    const tecla = (e: KeyboardEvent) => e.key === "Escape" && setMenu(null);
    window.addEventListener("pointerdown", fechar);
    window.addEventListener("scroll", fechar, true);
    window.addEventListener("keydown", tecla);
    return () => {
      window.removeEventListener("pointerdown", fechar);
      window.removeEventListener("scroll", fechar, true);
      window.removeEventListener("keydown", tecla);
    };
  }, [menu]);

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

  async function hospedarSala(pasta: string) {
    if (await abrir(pasta)) navegar({ nome: "sala", aba: "amigos" });
  }

  async function editar(pasta: string) {
    if (await abrir(pasta)) navegar({ nome: "editor" });
  }

  async function salvarNome() {
    if (editarPerfil === null) return;
    const ok = await rodar(() => nucleo.renomearPerfil(editarPerfil));
    if (!ok) return;
    await recarregarPerfil();
    setEditarPerfil(null);
  }

  async function trocarFoto() {
    const caminho = await rodar(() => nucleo.escolherImagem());
    if (caminho === undefined) return;
    if (caminho === null) {
      // sem diálogo do sistema (modo de demonstração no navegador)
      if (!app.simulado) return;
      seletorFoto.current?.click();
      return;
    }
    if (await rodar(() => nucleo.definirFotoPerfil(caminho))) await recarregarPerfil();
  }

  function fotoDoNavegador(e: ChangeEvent<HTMLInputElement>) {
    const f = e.target.files?.[0];
    e.target.value = "";
    if (!f) return;
    if (f.size > MAX_FOTO) {
      setErro(`A imagem tem ${(f.size / 1_048_576).toFixed(1)} MB; o limite é 4 MB.`);
      return;
    }
    const leitor = new FileReader();
    leitor.onload = () => {
      void rodar(() => nucleo.definirFotoPerfil(String(leitor.result))).then((p) => p && recarregarPerfil());
    };
    leitor.readAsDataURL(f);
  }

  async function tirarFoto() {
    if (await rodar(() => nucleo.definirFotoPerfil(null))) await recarregarPerfil();
  }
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
        <button
          type="button"
          className="perfil perfil--botao"
          aria-label={perfil ? `Perfil: ${perfil.nome} (clique para mudar nome e foto)` : "Perfil"}
          title="Mudar nome e foto"
          onClick={() => perfil && setEditarPerfil(perfil.nome)}
          disabled={!perfil}
        >
          <Avatar nome={perfil?.nome ?? "?"} foto={perfil?.avatar} />
          <span className="perfil__texto perfil__nome">{perfil ? perfil.nome : "Carregando perfil…"}</span>
          <Icone nome="editar" tamanho={14} />
        </button>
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
            <button type="button" className="botao botao--contorno" onClick={() => void importarVideo()} disabled={importando}>
              <Icone nome="pacote" tamanho={16} /> {importando ? "Importando…" : "Importar vídeo"}
            </button>
            <button type="button" className="botao botao--laranja" onClick={() => setCriar(true)} disabled={importando}>
              <Icone nome="mais" tamanho={16} /> Criar novo vídeo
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
              <p className="texto-suave">Nenhuma cena ainda. Use "Importar vídeo" (.dub) ou "Criar novo vídeo".</p>
            )}
            <ul className="cenas" role="listbox" aria-label="Cenas da biblioteca">
              {biblioteca?.map((r) => {
                const sel = r.pasta === escolhida;
                return (
                  <li key={r.pasta} className="js-entrada cena__item" onContextMenu={(e) => abrirMenu(e, r.pasta)}>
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
                    <button
                      type="button"
                      className="icone-botao cena__mais"
                      aria-label={`Opções de ${r.nome}`}
                      title="Editar, renomear ou remover"
                      onClick={(e) => {
                        const b = e.currentTarget.getBoundingClientRect();
                        setEscolhida(r.pasta);
                        setMenu({ pasta: r.pasta, x: b.left, y: b.bottom + 4 });
                      }}
                      onPointerDown={(e) => e.stopPropagation()}
                    >
                      <Icone nome="mais_opcoes" tamanho={18} />
                    </button>
                  </li>
                );
              })}
            </ul>
          </section>

          <div className="biblioteca__coluna">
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
              </>
            ) : (
              <p className="texto-suave">Escolha uma cena na biblioteca.</p>
            )}
            <div className="multijogador">
              <span className="rotulo">MULTIJOGADOR</span>
              <div className="multijogador__botoes">
                <button
                  type="button"
                  className="modo modo--amigos modo--compacto"
                  onClick={() => cena && void hospedarSala(cena.pasta)}
                  disabled={!prontaParaDublar || ocupado}
                  title={prontaParaDublar ? "Abre uma sala com a cena escolhida" : "Escolha uma cena com falas"}
                >
                  <Icone nome="rede" tamanho={20} />
                  <span className="modo__nome">Hospedar sala</span>
                </button>
                <button
                  type="button"
                  className="modo modo--entrar modo--compacto"
                  onClick={() => navegar({ nome: "sala", aba: "entrar" })}
                  disabled={ocupado}
                  title="Entrar na sala de um amigo com o código"
                >
                  <Icone nome="entrar" tamanho={20} />
                  <span className="modo__nome">Entrar em sala</span>
                </button>
              </div>
            </div>
          </aside>
          {cena && <p className="texto-suave texto-mini biblioteca__dica">Botão direito na cena para editar, renomear ou remover.</p>}
          </div>
        </div>
      </main>

      <Modal titulo="Seu perfil" aberto={editarPerfil !== null} aoFechar={fecharPerfil} largura="estreita">
        {perfil && editarPerfil !== null && (
          <div className="perfil-edicao">
            <div className="perfil-edicao__foto">
              <Avatar nome={editarPerfil || perfil.nome} foto={perfil.avatar} className="perfil__avatar perfil__avatar--grande" />
              <div className="perfil-edicao__botoes">
                <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => void trocarFoto()} disabled={ocupado}>
                  {perfil.avatar ? "Trocar foto" : "Escolher foto"}
                </button>
                {perfil.avatar && (
                  <button type="button" className="botao botao--fantasma botao--pequeno" onClick={() => void tirarFoto()} disabled={ocupado}>
                    Tirar foto
                  </button>
                )}
                <span className="texto-suave texto-mini">Imagem ou GIF, até 4 MB.</span>
              </div>
              <input ref={seletorFoto} type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden onChange={fotoDoNavegador} />
            </div>
            <label className="campo">
              <span className="campo__rotulo">Nome</span>
              <input
                className="entrada"
                value={editarPerfil}
                maxLength={40}
                onChange={(e) => setEditarPerfil(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && void salvarNome()}
              />
            </label>
            <span className="texto-suave texto-mini">É o nome que os amigos veem na sala.</span>
            <div className="linha-botoes">
              <button type="button" className="botao botao--fantasma" onClick={fecharPerfil}>
                Cancelar
              </button>
              <button type="button" className="botao botao--laranja" onClick={() => void salvarNome()} disabled={ocupado || !editarPerfil.trim()}>
                Salvar
              </button>
            </div>
          </div>
        )}
      </Modal>

      {menu && (
        <div
          className="menu-contexto"
          role="menu"
          style={{ left: Math.min(menu.x, window.innerWidth - 220), top: Math.min(menu.y, window.innerHeight - 160) }}
          onPointerDown={(e) => e.stopPropagation()}
        >
          <button
            type="button"
            role="menuitem"
            className="menu-contexto__item"
            autoFocus
            onClick={() => {
              const pasta = menu.pasta;
              setMenu(null);
              void editar(pasta);
            }}
          >
            <Icone nome="editar" tamanho={16} /> Editar cena
          </button>
          <button
            type="button"
            role="menuitem"
            className="menu-contexto__item"
            onClick={() => {
              const r = biblioteca?.find((x) => x.pasta === menu.pasta);
              setMenu(null);
              if (r) setRenomear({ pasta: r.pasta, nome: r.nome });
            }}
          >
            <Icone nome="ajustes" tamanho={16} /> Renomear
          </button>
          <button
            type="button"
            role="menuitem"
            className="menu-contexto__item menu-contexto__item--perigo"
            onClick={() => {
              const r = biblioteca?.find((x) => x.pasta === menu.pasta);
              setMenu(null);
              if (r) setRemover(r);
            }}
          >
            <Icone nome="excluir" tamanho={16} /> Remover da biblioteca
          </button>
        </div>
      )}

      <Modal titulo="Criar novo vídeo" aberto={criar} aoFechar={() => setCriar(false)} largura="estreita">
        <p className="texto-suave texto-pequeno">De onde vem o vídeo? Ele abre no editor para você separar as vozes e marcar as falas.</p>
        <button type="button" className="opcao-grande" onClick={() => void criarDe("mp4")} disabled={importando}>
          <Icone nome="enviar" tamanho={22} />
          <span className="modo__textos">
            <span className="modo__nome">Usar um MP4</span>
            <span className="modo__texto">Um vídeo qualquer, com o áudio original.</span>
          </span>
        </button>
        <button type="button" className="opcao-grande" onClick={() => void criarDe("dub")} disabled={importando}>
          <Icone nome="pacote" tamanho={22} />
          <span className="modo__textos">
            <span className="modo__nome">Usar um pacote .dub</span>
            <span className="modo__texto">Parte de uma cena pronta (sua ou de um amigo) e cria uma cópia para editar.</span>
          </span>
        </button>
      </Modal>

      <Modal titulo="Renomear cena" aberto={renomear !== null} aoFechar={() => setRenomear(null)} largura="estreita">
        <form
          className="form-inline"
          onSubmit={(e) => {
            e.preventDefault();
            void confirmarRenomear();
          }}
        >
          <label className="campo">
            <span className="campo__rotulo">Nome da cena</span>
            <input className="entrada" value={renomear?.nome ?? ""} onChange={(e) => renomear && setRenomear({ ...renomear, nome: e.target.value })} autoFocus />
          </label>
          <div className="linha-botoes">
            <button type="submit" className="botao botao--laranja botao--pequeno" disabled={!renomear?.nome.trim() || ocupado}>
              Salvar nome
            </button>
          </div>
        </form>
      </Modal>

      <Modal titulo="Remover da biblioteca" aberto={remover !== null} aoFechar={() => setRemover(null)} largura="estreita">
        <p>
          Remover <strong>{remover?.nome}</strong>? A pasta da cena é apagada do computador, com o vídeo, as edições e as
          gravações. Não dá para desfazer.
        </p>
        <div className="linha-botoes">
          <button type="button" className="botao botao--perigo botao--pequeno" onClick={() => void confirmarRemover()} disabled={ocupado}>
            Remover
          </button>
          <button type="button" className="botao botao--fantasma botao--pequeno" onClick={() => setRemover(null)}>
            Cancelar
          </button>
        </div>
      </Modal>
    </div>
  );
}
