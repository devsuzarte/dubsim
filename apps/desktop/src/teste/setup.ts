// Configuração comum dos testes Vitest: matchers do jest-dom e limpeza do DOM.
import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

afterEach(() => {
  cleanup();
});

// O jsdom não tem matchMedia: por padrão, sem preferência de movimento reduzido.
if (typeof window !== "undefined" && typeof window.matchMedia !== "function") {
  window.matchMedia = ((q: string) => ({
    matches: q.includes("no-preference"),
    media: q,
    onchange: null,
    addListener: () => undefined,
    removeListener: () => undefined,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
    dispatchEvent: () => false,
  })) as typeof window.matchMedia;
}
