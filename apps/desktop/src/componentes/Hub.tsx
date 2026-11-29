// Hub mínimo da Fase 0 (docs/03-design-interface.md §3; tarefa 5.2).
// Só apresenta: o estado mostrado é sempre o `SessionView` que veio do Rust.
import { useEffect, useState } from "react";
import { criarSessaoSingle, ouvirSessaoAtualizada } from "../servicos/nucleo";
import type { SessionState, SessionView } from "../tipos/sessao";

/** Rótulos de apresentação dos estados (tradução; a regra de transição fica no Rust). */
const ROTULO_ESTADO: Record<SessionState, string> = {
  lobby: "Lobby",
  character_selection: "Seleção de personagens",
  recording: "Gravação",
  consolidation: "Consolidação",
  review: "Revisão",
  results: "Resultados",
  closed: "Encerrada",
};

function mensagemDeErro(erro: unknown): string {
  if (typeof erro === "string") return erro;
  if (erro instanceof Error) return erro.message;
  return "erro desconhecido";
}

export function Hub() {
  const [sessao, setSessao] = useState<SessionView | null>(null);
  const [criando, setCriando] = useState(false);
  const [erro, setErro] = useState<string | null>(null);

  // Assina o evento do núcleo; toda atualização posterior chega por aqui.
  useEffect(() => {
    let cancelar: (() => void) | undefined;
    let ativo = true;
    ouvirSessaoAtualizada((nova) => setSessao(nova))
      .then((fn) => {
        if (ativo) cancelar = fn;
        else fn();
      })
      .catch(() => {
        // Fora do Tauri (por exemplo `npm run dev` no navegador) não há eventos.
      });
    return () => {
      ativo = false;
      cancelar?.();
    };
  }, []);

  async function jogarSozinho() {
    setCriando(true);
    setErro(null);
    try {
      setSessao(await criarSessaoSingle());
    } catch (e) {
      setErro(`Não foi possível criar a sessão: ${mensagemDeErro(e)}`);
    } finally {
      setCriando(false);
    }
  }

  return (
    <main className="hub">
      <header className="hub__topo">
        <h1>Simulador de Dublagem</h1>
        <p className="hub__subtitulo">Escolha como quer dublar.</p>
      </header>

      <section className="hub__acoes" aria-label="Modos de jogo">
        <button
          type="button"
          className="botao botao--principal"
          onClick={jogarSozinho}
          disabled={criando}
        >
          {criando ? "Criando sessão…" : "Jogar sozinho"}
        </button>
      </section>

      {erro && (
        <p role="alert" className="hub__erro">
          {erro}
        </p>
      )}

      {sessao && (
        <section className="sessao" aria-labelledby="titulo-sessao">
          <h2 id="titulo-sessao">Sessão</h2>
          <dl className="sessao__dados">
            <div>
              <dt>Estado</dt>
              <dd data-testid="estado-sessao" data-estado={sessao.state}>
                {ROTULO_ESTADO[sessao.state] ?? sessao.state} <code>({sessao.state})</code>
              </dd>
            </div>
            <div>
              <dt>Cena</dt>
              <dd data-testid="cena-sessao">{sessao.scene}</dd>
            </div>
            <div>
              <dt>Participantes</dt>
              <dd>
                <ul className="sessao__participantes" data-testid="participantes-sessao">
                  {sessao.participants.map((p) => (
                    <li key={p.id}>
                      {p.name}
                      {p.id === sessao.host && <span className="selo">anfitrião</span>}
                    </li>
                  ))}
                </ul>
              </dd>
            </div>
            <div>
              <dt>Código da sessão</dt>
              <dd>
                <code>{sessao.session_id}</code>
              </dd>
            </div>
            <div>
              <dt>Versão do protocolo</dt>
              <dd>{sessao.protocol_version}</dd>
            </div>
          </dl>
        </section>
      )}
    </main>
  );
}
