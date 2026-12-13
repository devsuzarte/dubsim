// Barra própria da janela (a janela não tem a barra do sistema): arrasta a janela e leva
// minimizar, maximizar/restaurar e fechar (X) no canto direito. Fica acima das telas e as
// empurra para baixo (nada fica por baixo dos botões).
import { useEffect, useState } from "react";
import { useApp } from "../estado/contexto";
import { tr } from "../i18n";
import { Icone } from "./Icone";

export function ControlesJanela() {
  const { nucleo } = useApp();
  const [maximizada, setMaximizada] = useState(false);

  useEffect(() => {
    document.body.classList.add("com-barra-janela");
    return () => document.body.classList.remove("com-barra-janela");
  }, []);

  useEffect(() => {
    let vivo = true;
    let cancelar: (() => void) | null = null;
    const atualizar = () =>
      void nucleo
        .janelaMaximizada()
        .then((m) => vivo && setMaximizada(m))
        .catch(() => undefined);
    atualizar();
    void nucleo
      .aoRedimensionarJanela(atualizar)
      .then((c) => (vivo ? (cancelar = c) : c()))
      .catch(() => undefined);
    return () => {
      vivo = false;
      cancelar?.();
    };
  }, [nucleo]);

  return (
    <div className="barra-janela" data-tauri-drag-region>
      <div className="controles-janela" role="group" aria-label={tr("Janela")}>
        <button
          type="button"
          className="controles-janela__botao"
          onClick={() => void nucleo.minimizarJanela()}
          aria-label={tr("Minimizar")}
          title={tr("Minimizar")}
        >
          <Icone nome="janela-minimizar" tamanho={15} />
        </button>
        <button
          type="button"
          className="controles-janela__botao"
          onClick={() => void nucleo.alternarMaximizarJanela().then(() => nucleo.janelaMaximizada().then(setMaximizada))}
          aria-label={maximizada ? tr("Restaurar") : tr("Maximizar")}
          title={maximizada ? tr("Restaurar") : tr("Maximizar")}
        >
          <Icone nome={maximizada ? "janela-restaurar" : "janela-maximizar"} tamanho={13} />
        </button>
        <button
          type="button"
          className="controles-janela__botao controles-janela__botao--fechar"
          onClick={() => void nucleo.sairDoApp()}
          aria-label={tr("Fechar")}
          title={tr("Fechar")}
        >
          <Icone nome="fechar" tamanho={15} />
        </button>
      </div>
    </div>
  );
}
