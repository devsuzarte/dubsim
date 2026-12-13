import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { verificarAtualizacao } from "./servicos/atualizacao";
import "@fontsource/space-grotesk/500.css";
import "@fontsource/space-grotesk/700.css";
import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/jetbrains-mono/500.css";
import "./estilos.css";

const raiz = document.getElementById("raiz");
if (!raiz) throw new Error("Elemento #raiz não encontrado em index.html");

createRoot(raiz).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

// procura versão nova nas releases do GitHub (só no app instalado)
void verificarAtualizacao();
