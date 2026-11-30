// Ícones em SVG do design aprovado. Sempre decorativos (aria-hidden): o botão que os
// contém leva o texto ou o aria-label.
import type { SVGProps } from "react";

type Nome =
  | "voltar"
  | "tocar"
  | "pausar"
  | "anterior"
  | "proxima"
  | "enviar"
  | "microfone"
  | "dupla"
  | "rede"
  | "logo";

interface Props extends SVGProps<SVGSVGElement> {
  nome: Nome;
  tamanho?: number;
}

export function Icone({ nome, tamanho = 18, ...resto }: Props) {
  const comum = { width: tamanho, height: tamanho, "aria-hidden": true, focusable: false, ...resto } as const;
  switch (nome) {
    case "voltar":
      return (
        <svg {...comum} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
          <path d="M15 6l-6 6 6 6" />
        </svg>
      );
    case "tocar":
      return (
        <svg {...comum} viewBox="0 0 24 24" fill="currentColor">
          <path d="M7 4l13 8-13 8z" />
        </svg>
      );
    case "pausar":
      return (
        <svg {...comum} viewBox="0 0 24 24" fill="currentColor">
          <rect x="6" y="4" width="4.5" height="16" rx="1.2" />
          <rect x="13.5" y="4" width="4.5" height="16" rx="1.2" />
        </svg>
      );
    case "anterior":
      return (
        <svg {...comum} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
          <path d="M6 5v14M18 6l-9 6 9 6z" />
        </svg>
      );
    case "proxima":
      return (
        <svg {...comum} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
          <path d="M18 5v14M6 6l9 6-9 6z" />
        </svg>
      );
    case "enviar":
      return (
        <svg {...comum} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round">
          <path d="M12 16V4M6 10l6-6 6 6M4 20h16" />
        </svg>
      );
    case "microfone":
      return (
        <svg {...comum} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
          <rect x="9" y="3" width="6" height="11" rx="3" />
          <path d="M5 11a7 7 0 0 0 14 0M12 18v3" />
        </svg>
      );
    case "dupla":
      return (
        <svg {...comum} viewBox="0 0 40 40" fill="none">
          <circle cx="14" cy="16" r="6" stroke="currentColor" strokeWidth="2" />
          <circle cx="27" cy="16" r="6" stroke="currentColor" strokeWidth="2" />
          <path d="M4 34c1-6 5-9 10-9s9 3 10 9M17 34c1-6 5-9 10-9s9 3 10 9" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
        </svg>
      );
    case "rede":
      return (
        <svg {...comum} viewBox="0 0 40 40" fill="none">
          <rect x="4" y="8" width="14" height="10" rx="2" stroke="currentColor" strokeWidth="2" />
          <rect x="22" y="22" width="14" height="10" rx="2" stroke="currentColor" strokeWidth="2" />
          <path d="M11 18v8h11M29 22v-8H18" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
        </svg>
      );
    case "logo":
      return (
        <svg {...comum} viewBox="0 0 32 32">
          <rect x="1" y="1" width="30" height="30" rx="9" fill="#FF6A2B" />
          <path className="logo__ondas" d="M9 16h2M13 11v10M17 8v16M21 12v8M25 15v2" stroke="#0B0C10" strokeWidth="2.4" strokeLinecap="round" />
        </svg>
      );
  }
}

/** Ícone de microfone grande do cartão "Sozinho". */
export function IconeSozinho() {
  return (
    <svg width="40" height="40" viewBox="0 0 40 40" fill="none" aria-hidden="true" focusable="false">
      <circle cx="20" cy="20" r="19" stroke="#FF6A2B" strokeWidth="2" />
      <rect x="16" y="10" width="8" height="14" rx="4" fill="#FF6A2B" />
      <path d="M12 20a8 8 0 0 0 16 0M20 28v4" stroke="#FF6A2B" strokeWidth="2" strokeLinecap="round" />
    </svg>
  );
}
