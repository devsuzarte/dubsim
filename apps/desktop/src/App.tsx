// Raiz da interface: núcleo (Tauri ou simulado), estado de apresentação e troca de telas.
import { useMemo } from "react";
import { ProvedorApp, useApp, type Tela } from "./estado/contexto";
import { criarInstancia, type InstanciaNucleo } from "./servicos/instancia";
import type { ProjetoAberto } from "./tipos/projeto";
import { Palco } from "./componentes/Palco";
import { EventosDeJogo } from "./componentes/EventosDeJogo";
import { SeloSimulado } from "./componentes/Basicos";
import { Inicio } from "./telas/Inicio";
import { Editor } from "./telas/Editor";
import { Estudio } from "./telas/Estudio";
import { Sala } from "./telas/Sala";
import { Resultado } from "./telas/Resultado";

function chaveDaTela(t: Tela): string {
  return t.nome === "sala" ? `sala-${t.aba}` : t.nome;
}

function Telas() {
  const { tela, simulado } = useApp();
  return (
    <>
      <Palco chave={chaveDaTela(tela)}>
        {tela.nome === "inicio" && <Inicio />}
        {tela.nome === "editor" && <Editor />}
        {tela.nome === "estudio" && <Estudio falaInicial={tela.fala} />}
        {tela.nome === "sala" && <Sala />}
        {tela.nome === "resultado" && <Resultado />}
      </Palco>
      <EventosDeJogo />
      {simulado && <SeloSimulado />}
    </>
  );
}

interface Props {
  /** Para testes: núcleo e tela inicial fixos. */
  instancia?: InstanciaNucleo;
  telaInicial?: Tela;
  projetoInicial?: ProjetoAberto | null;
}

export function App({ instancia, telaInicial, projetoInicial }: Props) {
  const inst = useMemo(() => instancia ?? criarInstancia(), [instancia]);
  return (
    <ProvedorApp nucleo={inst.nucleo} simulado={inst.simulado} telaInicial={telaInicial} projetoInicial={projetoInicial}>
      <Telas />
    </ProvedorApp>
  );
}
