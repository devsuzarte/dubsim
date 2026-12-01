// Escolher uma imagem (PNG, JPG, WEBP ou GIF, até 10 MB): pelo diálogo do sistema no app;
// no modo de demonstração (navegador), por um <input type=file> que devolve uma URL de dados.
import { useCallback, useRef, type ChangeEvent } from "react";
import { useApp } from "../estado/contexto";
import { tr } from "../i18n";
import { avisar } from "../util/notificar";

export const MAX_IMAGEM = 10 * 1024 * 1024;

export function useEscolherImagem() {
  const { nucleo, simulado } = useApp();
  const entrada = useRef<HTMLInputElement | null>(null);
  const pendente = useRef<((v: string | null) => void) | null>(null);

  const escolher = useCallback(async (): Promise<string | null> => {
    const caminho = await nucleo.escolherImagem().catch(() => null);
    if (caminho || !simulado) return caminho;
    return new Promise((resolver) => {
      pendente.current = resolver;
      entrada.current?.click();
    });
  }, [nucleo, simulado]);

  function aoEscolher(e: ChangeEvent<HTMLInputElement>) {
    const f = e.target.files?.[0];
    e.target.value = "";
    const fim = pendente.current;
    pendente.current = null;
    if (!f) return fim?.(null);
    if (f.size > MAX_IMAGEM) {
      avisar.erro(
        tr("Imagem grande demais"),
        tr("A imagem tem {mb} MB; o limite é 10 MB.", { mb: (f.size / 1_048_576).toFixed(1) }),
      );
      return fim?.(null);
    }
    const leitor = new FileReader();
    leitor.onload = () => fim?.(String(leitor.result));
    leitor.onerror = () => fim?.(null);
    leitor.readAsDataURL(f);
  }

  const seletor = (
    <input
      ref={entrada}
      type="file"
      accept="image/png,image/jpeg,image/webp,image/gif"
      hidden
      onChange={aoEscolher}
      data-testid="seletor-imagem"
    />
  );
  return { escolher, seletor };
}
