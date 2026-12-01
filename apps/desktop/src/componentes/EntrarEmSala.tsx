// Popup "Entrar em sala" (tela inicial): código da sala ou endereço do anfitrião. Quem entra
// escolhe no lobby se vai dublar ou só assistir. Erro do código aparece embaixo do campo.
import { useEffect, useState } from "react";
import { useAcao, useApp } from "../estado/contexto";
import { participanteLocalLan } from "../estado/sessao";
import { tr } from "../i18n";
import { mensagemDeErro } from "../util/formato";
import { avisar } from "../util/notificar";
import { ErroNoCampo } from "./Basicos";
import { Icone } from "./Icone";
import { Modal } from "./Modal";

export function EntrarEmSala({ aberto, aoFechar }: { aberto: boolean; aoFechar: () => void }) {
  const { nucleo, perfil, definirSessao, definirModo, navegar } = useApp();
  const { rodar, ocupado } = useAcao();
  const [alvo, setAlvo] = useState("");
  const [erro, setErro] = useState<string | null>(null);

  useEffect(() => {
    if (aberto) setErro(null);
  }, [aberto]);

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
    const eu = participanteLocalLan(s, perfil, nome);
    definirSessao(s);
    definirModo("lan_host", eu ? [eu] : []);
    avisar.sucesso(tr("Você entrou na sala"), tr("No lobby, escolha se vai dublar ou só assistir."));
    aoFechar();
    navegar({ nome: "sala", aba: "entrar" });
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
          {tr("Peça o código da sala (ou o endereço) a quem está hospedando. No lobby você escolhe se vai dublar ou só assistir.")}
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
