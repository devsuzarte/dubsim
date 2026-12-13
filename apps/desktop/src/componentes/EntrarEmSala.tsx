// Popup "Entrar em sala" (tela inicial): código da sala ou endereço do anfitrião. Todo mundo
// entra assistindo e dubla ao pegar um personagem. Quem caiu entra de novo com o mesmo código e
// volta de onde parou. Erro do código aparece embaixo do campo.
import { useEffect, useRef, useState } from "react";
import type { SalaRecente } from "../servicos/nucleo";
import type { SessionView } from "../tipos/sessao";
import { useAcao, useApp } from "../estado/contexto";
import { participanteLocalLan } from "../estado/sessao";
import { tr } from "../i18n";
import { mensagemDeErro } from "../util/formato";
import { avisar } from "../util/notificar";
import { ErroNoCampo } from "./Basicos";
import { Icone } from "./Icone";
import { Modal } from "./Modal";

export function EntrarEmSala({ aberto, aoFechar }: { aberto: boolean; aoFechar: () => void }) {
  const { nucleo, perfil } = useApp();
  const { rodar, ocupado } = useAcao();
  const [alvo, setAlvo] = useState("");
  const [erro, setErro] = useState<string | null>(null);

  useEffect(() => {
    if (aberto) setErro(null);
  }, [aberto]);

  const aoEntrar = useAoEntrarNaSala();

  async function entrar() {
    if (!alvo.trim()) {
      setErro(tr("Digite o código da sala (6 letras) ou o endereço do anfitrião."));
      return;
    }
    const nome = perfil?.nome ?? tr("Convidado");
    setErro(null);
    let falha: string | null = null;
    const s = await rodar(
      () =>
        nucleo.entrarSalaLan(alvo.trim(), nome).catch((e: unknown) => {
          falha = mensagemDeErro(e);
          throw e;
        }),
      { inline: true },
    );
    if (!s) {
      setErro(falha);
      return;
    }
    aoFechar();
    await aoEntrar(s, nome);
  }

  return (
    <Modal titulo={tr("Entrar em sala")} aberto={aberto} aoFechar={aoFechar} largura="estreita">
      <form
        className="form-inline"
        onSubmit={(e) => {
          e.preventDefault();
          void entrar();
        }}
      >
        <p className="texto-suave texto-pequeno">
          {tr("Peça o código da sala (ou o endereço) a quem está hospedando. Você entra assistindo e dubla ao pegar um personagem.")}
        </p>
        <div className="campo">
          <label className="campo__rotulo" htmlFor="entrar-codigo">
            {tr("Código da sala ou endereço do anfitrião")}
          </label>
          <input
            id="entrar-codigo"
            className={`entrada mono${erro ? " entrada--erro" : ""}`}
            value={alvo}
            placeholder={tr("ABC234 ou 192.168.0.10:47800")}
            onChange={(e) => {
              setAlvo(e.target.value);
              setErro(null);
            }}
            autoComplete="off"
            autoFocus
            aria-invalid={!!erro}
            aria-describedby={erro ? "erro-entrar" : undefined}
          />
          <ErroNoCampo texto={erro} id="erro-entrar" />
        </div>
        <div className="linha-botoes linha-botoes--fim">
          <button type="button" className="botao botao--fantasma" onClick={aoFechar}>
            {tr("Cancelar")}
          </button>
          <button type="submit" className="botao botao--ciano" disabled={ocupado}>
            <Icone nome="entrar" tamanho={16} /> {ocupado ? tr("Procurando…") : tr("Entrar")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

/** Depois de entrar (ou voltar) numa sala: identifica este PC e vai para a sala. */
function useAoEntrarNaSala() {
  const { nucleo, definirSessao, definirModo, navegar } = useApp();
  return async (s: SessionView, nome: string) => {
    const info = await nucleo.infoSalaLan().catch(() => null);
    const eu = participanteLocalLan(s, info?.eu, nome);
    definirSessao(s);
    definirModo("lan_host", eu ? [eu] : []);
    if (s.state === "lobby" || s.state === "character_selection")
      avisar.sucesso(tr("Você entrou na sala"), tr("Pegue um personagem para dublar ou só assista."));
    else avisar.sucesso(tr("Você voltou para a sala"), tr("Continue de onde parou."));
    // a sala leva cada um para onde a rodada está (estúdio, sala de espera ou estreia)
    navegar({ nome: "sala", aba: "entrar" });
  };
}

let perguntouNestaAbertura = false;

/**
 * Ao abrir o app: se este PC estava numa sala em andamento (fechou o app ou caiu), pergunta
 * se quer voltar para ela ou ficar na tela inicial.
 */
export function VoltarParaSala() {
  const { nucleo, sessao, perfil } = useApp();
  const { rodar, ocupado } = useAcao();
  const [sala, setSala] = useState<SalaRecente | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const aoEntrar = useAoEntrarNaSala();
  const sessaoRef = useRef(sessao);
  sessaoRef.current = sessao;

  useEffect(() => {
    if (perguntouNestaAbertura) return;
    perguntouNestaAbertura = true;
    void nucleo
      .salaRecente()
      .then((s) => {
        if (s && !sessaoRef.current) setSala(s);
      })
      .catch(() => undefined);
  }, [nucleo]);

  async function ficar() {
    setSala(null);
    await nucleo.esquecerSalaRecente().catch(() => undefined);
  }

  async function voltar() {
    if (!sala) return;
    setErro(null);
    let falha: string | null = null;
    const nome = sala.nome || perfil?.nome || tr("Convidado");
    const s = await rodar(
      () =>
        nucleo.entrarSalaLan(sala.alvo, nome).catch((e: unknown) => {
          falha = mensagemDeErro(e);
          throw e;
        }),
      { inline: true },
    );
    if (!s) {
      setErro(falha ?? tr("A sala não respondeu. Ela pode ter sido fechada."));
      return;
    }
    setSala(null);
    await aoEntrar(s, nome);
  }

  return (
    <Modal titulo={tr("Voltar para a sala?")} aberto={sala !== null} aoFechar={() => void ficar()} largura="estreita">
      <p className="texto-suave">
        {tr("Você saiu da sala {codigo} com a dublagem em andamento. Quer voltar de onde parou?", { codigo: sala?.codigo ?? "" })}
      </p>
      <ErroNoCampo texto={erro} id="erro-voltar-sala" />
      <div className="linha-botoes linha-botoes--fim">
        <button type="button" className="botao botao--fantasma" onClick={() => void ficar()} disabled={ocupado}>
          {tr("Ficar na tela inicial")}
        </button>
        <button type="button" className="botao botao--laranja" onClick={() => void voltar()} disabled={ocupado}>
          <Icone nome="entrar" tamanho={16} /> {ocupado ? tr("Conectando…") : tr("Voltar para a sala")}
        </button>
      </div>
    </Modal>
  );
}
