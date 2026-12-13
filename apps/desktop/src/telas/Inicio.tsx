// Tela 1 · Início — revisão de 01/12/2026: tudo centralizado, sem cabeçalho.
// - topo: marca DUBSIM e o título; à direita o perfil (abre "Perfil e aparência") em cima de
//   "Importar vídeo" e "Criar novo vídeo";
// - "Sua biblioteca" com rolagem própria, da mesma altura do quadro da cena escolhida, em três
//   visualizações (grade, lista, compacta) e capa (escolhida ou o primeiro quadro do vídeo);
// - botão direito numa cena (ou ⋯): editar, renomear, capa, remover.
// Núcleo: biblioteca, abrirProjeto, importarMp4, importarPacote, renomearCena, definirCapa,
// removerDaBiblioteca, iniciarSessao.
import { useEffect, useRef, useState, type MouseEvent as ME } from "react";
import { useAcao, useApp } from "../estado/contexto";
import { useAparencia } from "../estado/aparencia";
import { jogadoresDoModo, prepararSozinho } from "../estado/sessao";
import { useEntradaEscalonada, useTituloRevelado } from "../animacao/ganchos";
import { Avatar } from "../componentes/Avatar";
import { ErroNoCampo } from "../componentes/Basicos";
import { useEscolherImagem } from "../componentes/EscolherImagem";
import { Icone, type NomeIcone } from "../componentes/Icone";
import { Modal } from "../componentes/Modal";
import { PerfilAparencia } from "../componentes/PerfilAparencia";
import { EntrarEmSala, VoltarParaSala } from "../componentes/EntrarEmSala";
import { tr, trn } from "../i18n";
import type { ProjetoAberto, ProjetoResumo } from "../tipos/projeto";
import { COR, corDaClassificacao } from "../util/cores";
import { mmss } from "../util/formato";
import { avisar } from "../util/notificar";

type Visao = "grade" | "lista" | "compacta";
const VISOES: { id: Visao; icone: NomeIcone; nome: string }[] = [
  { id: "grade", icone: "grade", nome: "Grade" },
  { id: "lista", icone: "lista", nome: "Lista" },
  { id: "compacta", icone: "compacta", nome: "Compacta" },
];
const CHAVE_VISAO = "dubsim.biblioteca.visao";

/** Texto para comparar na busca: minúsculo e sem acentos. */
function semAcento(t: string): string {
  return t.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
}

function visaoSalva(): Visao {
  try {
    const v = localStorage.getItem(CHAVE_VISAO);
    return v === "lista" || v === "compacta" ? v : "grade";
  } catch {
    return "grade";
  }
}

export function Inicio() {
  const app = useApp();
  const { nucleo, perfil, navegar, definirProjeto, definirSessao, definirModo } = app;
  const { urlDaImagem } = useAparencia();
  const [biblioteca, setBiblioteca] = useState<ProjetoResumo[] | null>(null);
  const [escolhida, setEscolhida] = useState<string | null>(null);
  // busca na biblioteca (pedido de 02/12/2026): pelo nome da cena, sem acento nem maiúscula
  const [busca, setBusca] = useState("");
  const { rodar, ocupado } = useAcao();
  const [importando, setImportando] = useState(false);
  const [criar, setCriar] = useState(false);
  const [menu, setMenu] = useState<{ pasta: string; x: number; y: number } | null>(null);
  const [renomear, setRenomear] = useState<{ pasta: string; nome: string } | null>(null);
  const [erroRenomear, setErroRenomear] = useState<string | null>(null);
  const [remover, setRemover] = useState<ProjetoResumo | null>(null);
  const [perfilAberto, setPerfilAberto] = useState(false);
  const [entrarAberto, setEntrarAberto] = useState(false);
  const [visao, setVisao] = useState<Visao>(visaoSalva);
  const { escolher: escolherImagem, seletor } = useEscolherImagem();
  const titulo = useRef<HTMLHeadingElement | null>(null);
  const raiz = useRef<HTMLDivElement | null>(null);

  useTituloRevelado(titulo);
  useEntradaEscalonada(raiz, ".js-entrada", [biblioteca !== null]);

  const recarregar = () =>
    nucleo
      .biblioteca()
      .then((r) => {
        setBiblioteca(r);
        setEscolhida((e) => (e && r.some((x) => x.pasta === e) ? e : (app.projeto?.pasta ?? r[0]?.pasta ?? null)));
      })
      .catch(() => setBiblioteca([]));

  useEffect(() => {
    void recarregar();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [nucleo]);

  function mudarVisao(v: Visao) {
    setVisao(v);
    try {
      localStorage.setItem(CHAVE_VISAO, v);
    } catch {
      /* sem armazenamento: vale só agora */
    }
  }

  async function abrir(pasta: string): Promise<ProjetoAberto | undefined> {
    if (app.projeto?.pasta === pasta) return app.projeto;
    const p = await rodar(() => nucleo.abrirProjeto(pasta), { titulo: tr("A cena não abriu") });
    if (p) definirProjeto(p);
    return p;
  }

  /** "Importar vídeo": o pacote .dub entra na biblioteca, pronto para dublar. */
  async function importarVideo() {
    const caminho = await rodar(() => nucleo.escolherArquivoDub());
    if (!caminho) return;
    setImportando(true);
    const p = await rodar(() => nucleo.importarPacote(caminho), { titulo: tr("Importação falhou") });
    setImportando(false);
    if (!p) return;
    definirProjeto(p);
    setEscolhida(p.pasta);
    await recarregar();
    avisar.sucesso(tr("Cena importada"), tr("«{nome}» está na sua biblioteca.", { nome: p.projeto.name }));
  }

  /** "Criar novo vídeo": a partir de um MP4 ou de um .dub, direto no editor. */
  async function criarDe(origem: "mp4" | "dub") {
    const caminho = await rodar(() => (origem === "mp4" ? nucleo.escolherArquivoMp4() : nucleo.escolherArquivoDub()));
    if (!caminho) return;
    setCriar(false);
    setImportando(true);
    const p = await rodar(() => (origem === "mp4" ? nucleo.importarMp4(caminho) : nucleo.importarPacote(caminho)), {
      titulo: tr("Não foi possível criar o vídeo"),
    });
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
    if (!nome) {
      setErroRenomear(tr("O nome não pode ficar vazio."));
      return;
    }
    let falha: string | null = null;
    const ok = await rodar(
      async () => {
        await nucleo.renomearCena(renomear.pasta, nome).catch((e: unknown) => {
          falha = String(e);
          throw e;
        });
        return true;
      },
      { inline: true },
    );
    if (!ok) {
      setErroRenomear(falha);
      return;
    }
    setBiblioteca((b) => (b ?? []).map((x) => (x.pasta === renomear.pasta ? { ...x, nome } : x)));
    if (app.projeto?.pasta === renomear.pasta) definirProjeto({ ...app.projeto, projeto: { ...app.projeto.projeto, name: nome } });
    setRenomear(null);
    avisar.sucesso(tr("Cena renomeada"), nome);
  }

  async function confirmarRemover() {
    if (!remover) return;
    const { pasta, nome } = remover;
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
    avisar.sucesso(tr("Cena removida"), nome);
  }

  async function escolherCapa(pasta: string) {
    const img = await escolherImagem();
    if (!img) return;
    const ok = await rodar(async () => {
      await nucleo.definirCapa(pasta, img);
      return true;
    }, { titulo: tr("Capa não trocada") });
    if (!ok) return;
    await recarregar();
    avisar.sucesso(tr("Capa trocada"));
  }

  async function capaDoVideo(pasta: string) {
    const ok = await rodar(async () => {
      await nucleo.definirCapa(pasta, null);
      return true;
    });
    if (!ok) return;
    await recarregar();
    avisar.info(tr("Capa do vídeo"), tr("A capa voltou a ser o primeiro quadro do vídeo."));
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
    const s = await rodar(
      async () => prepararSozinho(nucleo, await nucleo.iniciarSessao("sozinho", jogadores), p.projeto, jogadores[0]!.id),
      { titulo: tr("A dublagem não começou") },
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

  const cena = biblioteca?.find((b) => b.pasta === escolhida) ?? null;
  const termo = semAcento(busca.trim());
  const filtradas = (biblioteca ?? []).filter((r) => !termo || semAcento(r.nome).includes(termo));
  const prontaParaDublar = !!cena && cena.falas > 0;
  const doMenu = menu ? biblioteca?.find((x) => x.pasta === menu.pasta) : undefined;
  const capaPropria = (r?: ProjetoResumo) => !!r?.capa && !/[\\/]\.miniatura\.jpg$/.test(r.capa);

  return (
    <div className="tela tela--inicio" ref={raiz}>
      {seletor}
      <main className="inicio2">
        <section className="inicio2__topo" data-tauri-drag-region>
          <div className="heroi">
            <div className="marca2 js-entrada" aria-label="DUBSIM">
              <span className="marca2__logo" aria-hidden="true">
                <Icone nome="logo" tamanho={22} />
              </span>
              <span className="marca2__nome">DUBSIM</span>
            </div>
            <h1 className="heroi__titulo" ref={titulo}>
              {tr("Escolha a cena.")}
              <br />
              {tr("Dê a sua voz a ela.")}
            </h1>
          </div>
          <div className="inicio2__acoes">
            <div className="inicio2__perfil-linha">
            <button
              type="button"
              className="perfil perfil--botao perfil--grande js-entrada"
              aria-label={perfil ? tr("Perfil: {nome} (nome, foto e aparência)", { nome: perfil.nome }) : tr("Perfil")}
              title={tr("Perfil e aparência")}
              onClick={() => setPerfilAberto(true)}
              disabled={!perfil}
            >
              <Avatar nome={perfil?.nome ?? "?"} foto={perfil?.avatar} />
              <span className="perfil__textos">
                <span className="perfil__nome">{perfil ? perfil.nome : tr("Carregando perfil…")}</span>
                <span className="perfil__dica">{tr("Perfil e aparência")}</span>
              </span>
              <Icone nome="ajustes" tamanho={16} />
            </button>
            </div>
            <div className="heroi__acoes">
              <button type="button" className="botao botao--contorno" onClick={() => setCriar(true)} disabled={importando}>
                <Icone nome="mais" tamanho={16} /> {tr("Criar novo vídeo")}
              </button>
              <button type="button" className="botao botao--laranja" onClick={() => void importarVideo()} disabled={importando}>
                <Icone nome="pacote" tamanho={16} /> {importando ? tr("Importando…") : tr("Importar vídeo")}
              </button>
            </div>
          </div>
        </section>

        <div className="biblioteca2">
          <section className="biblioteca2__painel painel" aria-labelledby="titulo-biblioteca">
            <div className="biblioteca2__cabeca">
              <h2 className="titulo-secao" id="titulo-biblioteca">
                {tr("Sua biblioteca")}
                {biblioteca && <span className="biblioteca2__conta">{biblioteca.length}</span>}
              </h2>
              <label className="busca-cena">
                <Icone nome="busca" tamanho={16} />
                <input
                  type="search"
                  className="busca-cena__campo"
                  value={busca}
                  onChange={(e) => setBusca(e.target.value)}
                  onKeyDown={(e) => e.key === "Escape" && setBusca("")}
                  placeholder={tr("Buscar cena")}
                  aria-label={tr("Buscar cena na biblioteca")}
                />
              </label>
              <div className="visoes" role="radiogroup" aria-label={tr("Visualização da biblioteca")}>
                {VISOES.map((v) => (
                  <button
                    key={v.id}
                    type="button"
                    role="radio"
                    aria-checked={visao === v.id}
                    aria-label={tr(v.nome)}
                    title={tr(v.nome)}
                    className="visoes__opcao"
                    onClick={() => mudarVisao(v.id)}
                  >
                    <Icone nome={v.icone} tamanho={16} />
                  </button>
                ))}
              </div>
            </div>
            <div className="biblioteca2__rolagem rolagem">
              {biblioteca === null && <p className="texto-suave">{tr("Carregando…")}</p>}
              {biblioteca?.length === 0 && (
                <div className="biblioteca2__vazia">
                  <Icone nome="midia" tamanho={28} />
                  <p className="texto-suave">{tr("Nenhuma cena ainda. Use \"Importar vídeo\" (.dub) ou \"Criar novo vídeo\".")}</p>
                </div>
              )}
              {biblioteca && biblioteca.length > 0 && filtradas.length === 0 && (
                <div className="biblioteca2__vazia" role="status">
                  <Icone nome="busca" tamanho={28} />
                  <p className="texto-suave">{tr("Nenhuma cena com «{busca}».", { busca: busca.trim() })}</p>
                </div>
              )}
              <ul className={`cenas2 cenas2--${visao}`} role="listbox" aria-label={tr("Cenas da biblioteca")}>
                {filtradas.map((r) => {
                  const sel = r.pasta === escolhida;
                  const capa = r.capa ? urlDaImagem(r.capa) : "";
                  return (
                    <li key={r.pasta} className="js-entrada cena2__item" onContextMenu={(e) => abrirMenu(e, r.pasta)}>
                      <button
                        type="button"
                        role="option"
                        aria-selected={sel}
                        className={`cena2${sel ? " cena2--escolhida" : ""}`}
                        onClick={() => setEscolhida(r.pasta)}
                        onDoubleClick={() => r.falas > 0 && void dublarSozinho(r.pasta)}
                      >
                        {visao !== "compacta" && (
                          <span className="cena2__capa" aria-hidden="true">
                            {capa ? <img src={capa} alt="" loading="lazy" draggable={false} /> : <Icone nome="midia" tamanho={22} />}
                            <span className="cena2__duracao mono">{mmss(r.duracao_ms)}</span>
                          </span>
                        )}
                        <span className="cena2__dados">
                          <span className="cena2__nome">{r.nome}</span>
                          <span className="cena2__info">{trn(r.personagens, "1 personagem", "{n} personagens")}</span>
                          <span className="cena2__info">{trn(r.falas, "1 fala", "{n} falas")}</span>
                          {visao === "compacta" && <span className="cena2__info mono">{mmss(r.duracao_ms)}</span>}
                        </span>
                        <span
                          className="cena2__nota"
                          style={{ color: r.classificacao ? corDaClassificacao(r.classificacao) : COR.secundario }}
                          aria-label={r.classificacao ? tr("Nota {nota}", { nota: r.classificacao }) : tr("Sem nota")}
                        >
                          {r.classificacao ?? "—"}
                        </span>
                      </button>
                      <button
                        type="button"
                        className="icone-botao cena2__mais"
                        aria-label={tr("Opções de {nome}", { nome: r.nome })}
                        onClick={(e) => {
                          e.stopPropagation();
                          const ret = (e.currentTarget as HTMLElement).getBoundingClientRect();
                          setEscolhida(r.pasta);
                          setMenu({ pasta: r.pasta, x: ret.left, y: ret.bottom + 4 });
                        }}
                        onPointerDown={(e) => e.stopPropagation()}
                      >
                        <Icone nome="mais_opcoes" tamanho={18} />
                      </button>
                    </li>
                  );
                })}
              </ul>
            </div>
          </section>

          <div className="biblioteca2__coluna">
            <aside className="biblioteca__acao painel js-entrada" aria-label={tr("Cena escolhida")}>
              {cena ? (
                <>
                  <span className="rotulo">{tr("CENA ESCOLHIDA")}</span>
                  <h2 className="biblioteca__titulo">{cena.nome}</h2>
                  <p className="texto-suave texto-pequeno">
                    {mmss(cena.duracao_ms)} · {trn(cena.personagens, "1 personagem", "{n} personagens")} ·{" "}
                    {trn(cena.falas, "1 fala", "{n} falas")}
                  </p>
                  {!prontaParaDublar && (
                    <p className="texto-pequeno aviso-leve" role="note">
                      <Icone nome="alerta" tamanho={14} />{" "}
                      {tr("Esta cena ainda não tem falas marcadas. Abra no editor para marcar as falas.")}
                    </p>
                  )}
                  <button
                    type="button"
                    className="modo modo--sozinho"
                    onClick={() => void dublarSozinho(cena.pasta)}
                    disabled={!prontaParaDublar || ocupado}
                  >
                    <Icone nome="microfone" tamanho={22} />
                    <span className="modo__textos">
                      <span className="modo__nome">{tr("Dublar sozinho")}</span>
                      <span className="modo__texto">{tr("Você grava todas as falas, no seu ritmo.")}</span>
                    </span>
                  </button>
                </>
              ) : (
                <p className="texto-suave">{tr("Escolha uma cena na biblioteca.")}</p>
              )}
              <div className="multijogador">
                <span className="rotulo">{tr("MULTIJOGADOR")}</span>
                <div className="multijogador__botoes">
                  <button
                    type="button"
                    className="modo modo--amigos modo--compacto"
                    onClick={() => cena && void hospedarSala(cena.pasta)}
                    disabled={!prontaParaDublar || ocupado}
                    title={prontaParaDublar ? tr("Abre uma sala com a cena escolhida") : tr("Escolha uma cena com falas")}
                  >
                    <Icone nome="rede" tamanho={20} />
                    <span className="modo__nome">{tr("Hospedar sala")}</span>
                  </button>
                  <button
                    type="button"
                    className="modo modo--entrar modo--compacto"
                    onClick={() => setEntrarAberto(true)}
                    disabled={ocupado}
                    title={tr("Entrar na sala de um amigo (para dublar ou só assistir)")}
                  >
                    <Icone nome="entrar" tamanho={20} />
                    <span className="modo__nome">{tr("Entrar em sala")}</span>
                  </button>
                </div>
              </div>
            </aside>
          </div>
        </div>
      </main>

      {menu && (
        <div
          className="menu-contexto"
          role="menu"
          style={{ left: Math.min(menu.x, window.innerWidth - 240), top: Math.min(menu.y, window.innerHeight - 240) }}
          onPointerDown={(e) => e.stopPropagation()}
        >
          <ItemMenu icone="editar" texto={tr("Editar cena")} foco aoClicar={() => { setMenu(null); void editar(menu.pasta); }} />
          <ItemMenu
            icone="ajustes"
            texto={tr("Renomear")}
            aoClicar={() => {
              setMenu(null);
              if (doMenu) {
                setErroRenomear(null);
                setRenomear({ pasta: doMenu.pasta, nome: doMenu.nome });
              }
            }}
          />
          <ItemMenu icone="imagem" texto={capaPropria(doMenu) ? tr("Trocar capa") : tr("Escolher capa")} aoClicar={() => { setMenu(null); void escolherCapa(menu.pasta); }} />
          {capaPropria(doMenu) && (
            <ItemMenu icone="midia" texto={tr("Usar o primeiro quadro do vídeo")} aoClicar={() => { setMenu(null); void capaDoVideo(menu.pasta); }} />
          )}
          <ItemMenu
            icone="excluir"
            texto={tr("Remover da biblioteca")}
            perigo
            aoClicar={() => {
              setMenu(null);
              if (doMenu) setRemover(doMenu);
            }}
          />
        </div>
      )}

      <Modal titulo={tr("Criar novo vídeo")} aberto={criar} aoFechar={() => setCriar(false)} largura="estreita">
        <p className="texto-suave texto-pequeno">{tr("De onde vem o vídeo? Ele abre no editor para você separar as vozes e marcar as falas.")}</p>
        <button type="button" className="opcao-grande" onClick={() => void criarDe("mp4")} disabled={importando}>
          <Icone nome="enviar" tamanho={22} />
          <span className="modo__textos">
            <span className="modo__nome">{tr("Usar um MP4")}</span>
            <span className="modo__texto">{tr("Um vídeo qualquer, com o áudio original.")}</span>
          </span>
        </button>
        <button type="button" className="opcao-grande" onClick={() => void criarDe("dub")} disabled={importando}>
          <Icone nome="pacote" tamanho={22} />
          <span className="modo__textos">
            <span className="modo__nome">{tr("Usar um pacote .dub")}</span>
            <span className="modo__texto">{tr("Parte de uma cena pronta (sua ou de um amigo) e cria uma cópia para editar.")}</span>
          </span>
        </button>
      </Modal>

      <Modal titulo={tr("Renomear cena")} aberto={renomear !== null} aoFechar={() => setRenomear(null)} largura="estreita">
        <form
          className="form-inline"
          onSubmit={(e) => {
            e.preventDefault();
            void confirmarRenomear();
          }}
        >
          <label className="campo">
            <span className="campo__rotulo">{tr("Nome da cena")}</span>
            <input
              className={`entrada${erroRenomear ? " entrada--erro" : ""}`}
              value={renomear?.nome ?? ""}
              aria-invalid={!!erroRenomear}
              aria-describedby={erroRenomear ? "erro-renomear" : undefined}
              onChange={(e) => {
                if (renomear) setRenomear({ ...renomear, nome: e.target.value });
                setErroRenomear(null);
              }}
              autoFocus
            />
            <ErroNoCampo texto={erroRenomear} id="erro-renomear" />
          </label>
          <div className="linha-botoes">
            <button type="submit" className="botao botao--laranja botao--pequeno" disabled={ocupado}>
              {tr("Salvar nome")}
            </button>
          </div>
        </form>
      </Modal>

      <Modal titulo={tr("Remover da biblioteca")} aberto={remover !== null} aoFechar={() => setRemover(null)} largura="estreita">
        <p>
          {tr("Remover «{nome}»? A pasta da cena é apagada do computador, com o vídeo, as edições e as gravações. Não dá para desfazer.", {
            nome: remover?.nome ?? "",
          })}
        </p>
        <div className="linha-botoes">
          <button type="button" className="botao botao--perigo botao--pequeno" onClick={() => void confirmarRemover()} disabled={ocupado}>
            {tr("Remover")}
          </button>
          <button type="button" className="botao botao--fantasma botao--pequeno" onClick={() => setRemover(null)}>
            {tr("Cancelar")}
          </button>
        </div>
      </Modal>

      <PerfilAparencia aberto={perfilAberto} aoFechar={() => setPerfilAberto(false)} />
      <EntrarEmSala aberto={entrarAberto} aoFechar={() => setEntrarAberto(false)} />
      <VoltarParaSala />
    </div>
  );
}

function ItemMenu({
  icone,
  texto,
  aoClicar,
  perigo,
  foco,
}: {
  icone: NomeIcone;
  texto: string;
  aoClicar: () => void;
  perigo?: boolean;
  foco?: boolean;
}) {
  return (
    <button
      type="button"
      role="menuitem"
      className={`menu-contexto__item${perigo ? " menu-contexto__item--perigo" : ""}`}
      autoFocus={foco}
      onClick={aoClicar}
    >
      <Icone nome={icone} tamanho={16} /> {texto}
    </button>
  );
}
