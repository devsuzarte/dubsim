// "Sair da sala" com confirmação (popup central). Sair desconecta de vez: os personagens
// ficam livres e a sala deixa de ser oferecida ao abrir o app. Para continuar na sala, é só
// cancelar.
import { useState } from "react";
import { useAcao, useApp } from "../estado/contexto";
import { tr } from "../i18n";
import { Icone } from "./Icone";
import { Modal } from "./Modal";

export function useSairDaSala() {
  const { nucleo, definirSessao, definirModo, navegar } = useApp();
  const { rodar, ocupado } = useAcao();
  const [aberto, setAberto] = useState(false);

  async function sair() {
    await rodar(async () => {
      await nucleo.sairSala();
      return true;
    });
    setAberto(false);
    definirSessao(null);
    definirModo(null, []);
    navegar({ nome: "inicio" });
  }

  const popup = (
    <Modal titulo={tr("Sair da sala?")} aberto={aberto} aoFechar={() => setAberto(false)} largura="estreita">
      <p className="texto-suave">
        {tr("Você vai ser desconectado da sala e seus personagens ficam livres. Para voltar, é preciso entrar de novo com o código.")}
      </p>
      <div className="linha-botoes linha-botoes--fim">
        <button type="button" className="botao botao--fantasma" onClick={() => setAberto(false)} autoFocus>
          {tr("Continuar na sala")}
        </button>
        <button type="button" className="botao botao--perigo-sair" onClick={() => void sair()} disabled={ocupado}>
          <Icone nome="sair" tamanho={16} /> {tr("Sair da sala")}
        </button>
      </div>
    </Modal>
  );

  return { pedirSair: () => setAberto(true), popup };
}
