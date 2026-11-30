// Peças pequenas reutilizadas pelas telas.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Icone } from "./Icone";
import { db as formatarDb } from "../util/formato";

/** Botão quadrado de voltar do topo das telas (design: 40 px visuais, alvo de 44 px). */
export function BotaoVoltar({ rotulo, aoClicar }: { rotulo: string; aoClicar: () => void }) {
  return (
    <button type="button" className="botao-icone botao-icone--voltar" aria-label={rotulo} onClick={aoClicar}>
      <Icone nome="voltar" />
    </button>
  );
}

/** Mensagem de erro do núcleo (texto em PT-BR) com botão de fechar. */
export function Aviso({ texto, aoFechar }: { texto: string | null; aoFechar?: () => void }) {
  if (!texto) return null;
  return (
    <div role="alert" className="aviso">
      <span>{texto}</span>
      {aoFechar && (
        <button type="button" className="aviso__fechar" aria-label="Fechar aviso" onClick={aoFechar}>
          ×
        </button>
      )}
    </div>
  );
}

/** Rótulo pequeno em maiúsculas das seções laterais. */
export function Rotulo({ children, id }: { children: ReactNode; id?: string }) {
  return (
    <h2 className="rotulo" id={id}>
      {children}
    </h2>
  );
}

interface PropsSlider {
  rotulo: string;
  valor: number;
  min: number;
  max: number;
  passo?: number;
  formatar?: (v: number) => string;
  /** chamado ao soltar (ponteiro ou tecla): cada ajuste vira UM passo de desfazer */
  aoConfirmar: (v: number) => void;
  desabilitado?: boolean;
  id?: string;
}

/** Controle deslizante que só envia a edição quando o usuário termina o ajuste. */
export function Deslizante({
  rotulo,
  valor,
  min,
  max,
  passo = 1,
  formatar = formatarDb,
  aoConfirmar,
  desabilitado,
  id,
}: PropsSlider) {
  const [local, setLocal] = useState(valor);
  const arrastando = useRef(false);
  useEffect(() => {
    if (!arrastando.current) setLocal(valor);
  }, [valor]);
  const confirmar = () => {
    arrastando.current = false;
    if (local !== valor) aoConfirmar(local);
  };
  return (
    <label className="campo">
      <span className="campo__rotulo">
        {rotulo} · <span className="mono">{formatar(local)}</span>
      </span>
      <input
        id={id}
        type="range"
        min={min}
        max={max}
        step={passo}
        value={local}
        disabled={desabilitado}
        onPointerDown={() => (arrastando.current = true)}
        onChange={(e) => setLocal(Number(e.target.value))}
        onPointerUp={confirmar}
        onKeyUp={confirmar}
        onBlur={confirmar}
      />
    </label>
  );
}

/** Selo fixo avisando que os dados são de demonstração (fora do Tauri). */
export function SeloSimulado() {
  return (
    <div className="selo-simulado" role="note">
      Modo simulado · sem o núcleo Rust, dados de demonstração
    </div>
  );
}
