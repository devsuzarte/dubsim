// Escolha do microfone de um jogador (lobby e cabeçalho do estúdio). Ao aparecer, abre o
// microfone que o jogador já usa (o escolhido antes fica guardado no PC) sem trocar para o
// "padrão" do Windows; trocar aqui vale para as próximas telas e rodadas.
import { useEffect, useState } from "react";
import { useAcao, useApp, useEventoNucleo } from "../estado/contexto";
import { tr } from "../i18n";
import type { Dispositivos } from "../tipos/estudio";

interface Props {
  participante: string | null;
  /** versão pequena para o cabeçalho */
  compacto?: boolean;
  rotulo?: string;
  desativado?: boolean;
}

export function SeletorMic({ participante, compacto, rotulo, desativado }: Props) {
  const { nucleo } = useApp();
  const { rodar } = useAcao();
  const [dispositivos, setDispositivos] = useState<Dispositivos | null>(null);
  const [atual, setAtual] = useState<string>("");

  useEffect(() => {
    let vivo = true;
    nucleo
      .listarDispositivos()
      .then((d) => vivo && setDispositivos(d))
      .catch(() => vivo && setDispositivos({ entradas: [], saidas: [] }));
    return () => {
      vivo = false;
    };
  }, [nucleo]);
  useEventoNucleo<Dispositivos>((n, f) => n.aoDispositivos(f), setDispositivos);

  // abre (ou só confirma) o microfone em uso; o medidor acende com ele
  useEffect(() => {
    if (!participante) return;
    let vivo = true;
    void nucleo
      .abrirEntrada(participante)
      .then((id) => vivo && setAtual(id ?? ""))
      .catch(() => undefined);
    return () => {
      vivo = false;
    };
  }, [nucleo, participante, dispositivos?.entradas.length]);

  async function trocar(id: string) {
    if (!participante) return;
    const antes = atual;
    setAtual(id);
    const ok = await rodar(async () => {
      await nucleo.escolherEntrada(participante, id);
      return true;
    }, { titulo: tr("Não deu para trocar o microfone") });
    if (!ok) setAtual(antes);
  }

  const entradas = dispositivos?.entradas ?? [];
  return (
    <select
      className={`selecao${compacto ? " selecao--mic-compacta" : ""}`}
      value={atual}
      onChange={(e) => void trocar(e.target.value)}
      aria-label={rotulo ?? tr("Microfone")}
      title={entradas.find((d) => d.id === atual)?.nome}
      disabled={desativado || !participante || entradas.length === 0}
    >
      {entradas.length === 0 && <option value="">{tr("Nenhum microfone encontrado")}</option>}
      {atual === "" && entradas.length > 0 && <option value="">{tr("Escolha o microfone")}</option>}
      {entradas.map((d) => (
        <option key={d.id} value={d.id}>
          {d.nome}
          {d.padrao ? tr(" (padrão)") : ""}
        </option>
      ))}
    </select>
  );
}
