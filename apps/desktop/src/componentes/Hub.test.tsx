// Teste do Hub mínimo (tarefa 5.2) com o `invoke` e o `listen` do Tauri simulados.
// Os dados simulados reproduzem o JSON que o núcleo Rust devolve (SessionView em snake_case).
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SessionView } from "../tipos/sessao";
import { Hub } from "./Hub";

const { invokeMock, listenMock, ouvintes } = vi.hoisted(() => {
  const ouvintes = new Map<string, (evento: { payload: unknown }) => void>();
  return {
    ouvintes,
    invokeMock: vi.fn(),
    listenMock: vi.fn(async (nome: string, cb: (evento: { payload: unknown }) => void) => {
      ouvintes.set(nome, cb);
      return () => ouvintes.delete(nome);
    }),
  };
});

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));
vi.mock("@tauri-apps/api/event", () => ({ listen: listenMock }));

const sessaoLobby: SessionView = {
  session_id: "single-1",
  protocol_version: 1,
  scene: "demo-ponte",
  state: "lobby",
  host: "jogador-1",
  participants: [{ id: "jogador-1", name: "Jogador 1" }],
  assignments: {},
};

beforeEach(() => {
  invokeMock.mockReset();
  listenMock.mockClear();
  ouvintes.clear();
});

describe("Hub", () => {
  it("rf_exp_01_hub_mostra_jogar_sozinho_sem_sessao", () => {
    render(<Hub />);
    expect(screen.getByRole("heading", { name: "Simulador de Dublagem" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Jogar sozinho" })).toBeEnabled();
    expect(screen.queryByTestId("estado-sessao")).not.toBeInTheDocument();
    expect(invokeMock).not.toHaveBeenCalled();
  });

  it("rf_ses_02_jogar_sozinho_mostra_lobby_vindo_do_nucleo", async () => {
    invokeMock.mockResolvedValueOnce(sessaoLobby);
    render(<Hub />);

    await userEvent.click(screen.getByRole("button", { name: "Jogar sozinho" }));

    expect(invokeMock).toHaveBeenCalledTimes(1);
    expect(invokeMock).toHaveBeenCalledWith("criar_sessao_single");
    const estado = await screen.findByTestId("estado-sessao");
    expect(estado).toHaveAttribute("data-estado", "lobby");
    expect(estado).toHaveTextContent("Lobby");
    expect(screen.getByTestId("cena-sessao")).toHaveTextContent("demo-ponte");
    expect(screen.getByTestId("participantes-sessao")).toHaveTextContent("Jogador 1");
    expect(screen.getByTestId("participantes-sessao")).toHaveTextContent("anfitrião");
  });

  it("rf_ses_04_hub_reflete_evento_sessao_atualizada", async () => {
    render(<Hub />);
    await vi.waitFor(() => expect(ouvintes.has("sessao_atualizada")).toBe(true));

    act(() => {
      ouvintes.get("sessao_atualizada")?.({
        payload: { ...sessaoLobby, state: "character_selection" },
      });
    });

    const estado = await screen.findByTestId("estado-sessao");
    expect(estado).toHaveAttribute("data-estado", "character_selection");
    expect(estado).toHaveTextContent("Seleção de personagens");
  });

  it("rf_exp_01_hub_mostra_erro_do_nucleo_em_pt_br", async () => {
    invokeMock.mockRejectedValueOnce("estado interno indisponível");
    render(<Hub />);

    await userEvent.click(screen.getByRole("button", { name: "Jogar sozinho" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Não foi possível criar a sessão: estado interno indisponível",
    );
    expect(screen.getByRole("button", { name: "Jogar sozinho" })).toBeEnabled();
  });
});
