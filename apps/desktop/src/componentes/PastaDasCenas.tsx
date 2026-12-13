// Configuração "Onde guardar as cenas" (pedido de 13/12/2026): o usuário escolhe outra
// pasta ou outro disco para as próximas cenas e gravações. Vale na hora (não espera o
// "Salvar"); as cenas já criadas ficam onde estão e continuam na biblioteca. A regra
// (pasta válida e gravável, lista das pastas antigas) fica no núcleo.
import { useEffect, useState } from "react";
import { useAcao, useApp } from "../estado/contexto";
import { tr } from "../i18n";
import type { PastaDasCenas as Pasta } from "../tipos/projeto";
import { avisar } from "../util/notificar";
import { Icone } from "./Icone";

export function PastaDasCenas() {
  const { nucleo } = useApp();
  const { rodar, ocupado } = useAcao();
  const [pasta, setPasta] = useState<Pasta | null>(null);

  useEffect(() => {
    let vivo = true;
    void nucleo
      .pastaDasCenas()
      .then((p) => vivo && setPasta(p))
      .catch(() => undefined);
    return () => {
      vivo = false;
    };
  }, [nucleo]);

  async function trocar() {
    const escolhida = await rodar(() => nucleo.escolherPastaDasCenas());
    if (!escolhida) return;
    const nova = await rodar(() => nucleo.definirPastaDasCenas(escolhida));
    if (nova) {
      setPasta(nova);
      avisar.sucesso(tr("Pasta trocada"), tr("As próximas cenas e gravações vão para {pasta}.", { pasta: nova.atual }));
    }
  }

  async function voltarAoPadrao() {
    const nova = await rodar(() => nucleo.definirPastaDasCenas(null));
    if (nova) {
      setPasta(nova);
      avisar.sucesso(tr("Pasta padrão"), tr("As próximas cenas e gravações vão para {pasta}.", { pasta: nova.atual }));
    }
  }

  return (
    <section className="aparencia__bloco pasta-cenas" aria-labelledby="pasta-cenas-titulo">
      <h3 className="rotulo" id="pasta-cenas-titulo">
        <Icone nome="pasta" tamanho={14} /> {tr("ONDE GUARDAR AS CENAS E GRAVAÇÕES")}
      </h3>
      <p className="pasta-cenas__caminho mono" data-testid="pasta-cenas-atual" title={pasta?.atual}>
        {pasta?.atual ?? tr("Carregando…")}
      </p>
      <div className="perfil-edicao__linha">
        <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => void trocar()} disabled={ocupado || !pasta}>
          <Icone nome="pasta" tamanho={16} /> {tr("Escolher outra pasta ou disco")}
        </button>
        {pasta && pasta.atual !== pasta.padrao && (
          <button type="button" className="botao botao--fantasma botao--pequeno" onClick={() => void voltarAoPadrao()} disabled={ocupado}>
            {tr("Voltar à pasta padrão")}
          </button>
        )}
      </div>
      <span className="texto-suave texto-mini">
        {tr("Vale na hora para as próximas cenas e takes. As cenas que já existem ficam onde estão e continuam na biblioteca.")}
      </span>
    </section>
  );
}
