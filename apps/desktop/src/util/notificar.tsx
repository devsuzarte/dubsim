// Toasts (sonner) no canto superior direito: sucesso (verde), aviso (amarelo), erro
// (vermelho) e informação (ciano), com ícone, título e descrição curta.
import { toast } from "sonner";
import { tr } from "../i18n";

export type Tom = "sucesso" | "aviso" | "erro" | "info";

export interface Notificacao {
  tom: Tom;
  titulo: string;
  descricao?: string;
  /** mesma chave substitui o toast anterior (ex.: progresso) */
  id?: string;
  duracao?: number;
}

export function notificar({ tom, titulo, descricao, id, duracao }: Notificacao) {
  const opcoes = { description: descricao, id, duration: duracao ?? (tom === "erro" ? 6000 : 3500) };
  switch (tom) {
    case "sucesso":
      return toast.success(titulo, opcoes);
    case "aviso":
      return toast.warning(titulo, opcoes);
    case "erro":
      return toast.error(titulo, opcoes);
    default:
      return toast.info(titulo, opcoes);
  }
}

export const avisar = {
  sucesso: (titulo: string, descricao?: string) => notificar({ tom: "sucesso", titulo, descricao }),
  aviso: (titulo: string, descricao?: string) => notificar({ tom: "aviso", titulo, descricao }),
  erro: (titulo: string, descricao?: string) => notificar({ tom: "erro", titulo, descricao }),
  info: (titulo: string, descricao?: string) => notificar({ tom: "info", titulo, descricao }),
  /** erro devolvido pelo núcleo: título genérico + a mensagem em PT-BR do núcleo */
  falha: (mensagem: string, titulo?: string) =>
    notificar({ tom: "erro", titulo: titulo ?? tr("Não deu certo"), descricao: mensagem }),
};
