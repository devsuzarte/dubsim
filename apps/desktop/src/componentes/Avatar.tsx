// Foto do perfil (imagem ou GIF) ou, sem foto, as iniciais do nome.
import { useState } from "react";
import { useApp } from "../estado/contexto";
import { sigla } from "../util/formato";

interface Props {
  nome: string;
  foto?: string | null;
  className?: string;
}

export function Avatar({ nome, foto, className = "perfil__avatar" }: Props) {
  const { nucleo } = useApp();
  const [falhou, setFalhou] = useState<string | null>(null);
  // foto de amigo na sala chega como data URL; a do perfil deste PC é um arquivo
  const url = foto && falhou !== foto ? (foto.startsWith("data:") ? foto : nucleo.urlDeArquivo(foto)) : "";
  return (
    <span className={className} aria-hidden="true">
      {url ? <img src={url} alt="" className="avatar__img" onError={() => setFalhou(foto ?? null)} /> : sigla(nome)}
    </span>
  );
}
