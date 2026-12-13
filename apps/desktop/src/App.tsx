// Raiz da interface: núcleo (Tauri ou simulado), estado de apresentação e troca de telas.
import { useEffect, useMemo, useState } from "react";
import { Toaster } from "sonner";
import { ProvedorAparencia } from "./estado/aparencia";
import { Icone } from "./componentes/Icone";
import { aoMudarIdioma, idiomaAtual } from "./i18n";
import { ProvedorApp, useApp, useEventoNucleo, type Tela } from "./estado/contexto";
import { avisar } from "./util/notificar";
import type { AvisoNucleo } from "./servicos/nucleo";
import { criarInstancia, type InstanciaNucleo } from "./servicos/instancia";
import type { ProjetoAberto } from "./tipos/projeto";
import { Palco } from "./componentes/Palco";
import { EventosDeJogo } from "./componentes/EventosDeJogo";
import { ControlesJanela } from "./componentes/ControlesJanela";
import { SeloSimulado } from "./componentes/Basicos";
import { Inicio } from "./telas/Inicio";
import { Editor } from "./telas/Editor";
import { Estudio } from "./telas/Estudio";
import { Sala } from "./telas/Sala";
import { Resultado } from "./telas/Resultado";
import { SalaDeEspera } from "./telas/SalaDeEspera";

function chaveDaTela(t: Tela): string {
  return t.nome === "sala" ? `sala-${t.aba}` : t.nome;
}

/** Remonta as telas quando o idioma muda (os textos vêm de `t()`). */
function useIdioma() {
  const [i, setI] = useState(idiomaAtual);
  useEffect(() => aoMudarIdioma(setI), []);
  return i;
}

function ComAparencia() {
  const { nucleo, perfil } = useApp();
  const idioma = useIdioma();
  return (
    <ProvedorAparencia nucleo={nucleo} perfilId={perfil?.id}>
      <Telas key={idioma} />
      <Toaster
        position="top-right"
        offset={20}
        visibleToasts={4}
        closeButton
        toastOptions={{
          unstyled: true,
          classNames: {
            toast: "toast",
            title: "toast__titulo",
            description: "toast__descricao",
            icon: "toast__icone",
            closeButton: "toast__fechar",
            success: "toast--sucesso",
            warning: "toast--aviso",
            error: "toast--erro",
            info: "toast--info",
          },
        }}
        icons={{
          success: <Icone nome="feito" tamanho={20} />,
          warning: <Icone nome="alerta" tamanho={20} />,
          error: <Icone nome="erro" tamanho={20} />,
          info: <Icone nome="info" tamanho={20} />,
        }}
      />
    </ProvedorAparencia>
  );
}

function Telas() {
  const { tela, simulado } = useApp();
  // avisos do núcleo (ex.: a cena da sala não pôde ser guardada) viram toast
  useEventoNucleo<AvisoNucleo>((n, f) => n.aoAviso(f), (a) => {
    // erros da cena da sala aparecem em popup na própria sala
    if (a.contexto !== "cena") avisar.falha(a.mensagem, a.titulo);
  });
  return (
    <>
      {/* janela sem a barra do sistema: barra própria (arrastar, minimizar, maximizar) */}
      {!simulado && <ControlesJanela />}
      <Palco chave={chaveDaTela(tela)}>
        {tela.nome === "inicio" && <Inicio />}
        {tela.nome === "editor" && <Editor />}
        {tela.nome === "estudio" && <Estudio falaInicial={tela.fala} />}
        {tela.nome === "sala" && <Sala />}
        {tela.nome === "espera" && <SalaDeEspera />}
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
      <ComAparencia />
    </ProvedorApp>
  );
}
