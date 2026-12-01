// Fluxos das 5 telas sobre o núcleo simulado: a interface envia os comandos certos ao núcleo
// (contrato servicos/nucleo.ts) e mostra o que ele devolve.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "../App";
import { criarNucleoSimulado } from "../servicos/nucleoSimulado";
import type { Nucleo } from "../servicos/nucleo";
import type { Tela } from "../estado/contexto";
import type { ProjetoAberto } from "../tipos/projeto";
import { animarNumero } from "../animacao/ganchos";
import { movimentoReduzido } from "../animacao/gsap";

function montar(
  telaInicial?: Tela,
  nucleo: Nucleo = criarNucleoSimulado({ escalaTempo: 0.01 }),
  projetoInicial: ProjetoAberto | null = null,
) {
  const r = render(
    <App instancia={{ nucleo, simulado: true }} telaInicial={telaInicial} projetoInicial={projetoInicial} />,
  );
  return { nucleo, ...r };
}

async function abrirDemo(nucleo: Nucleo) {
  const lista = await nucleo.biblioteca();
  const demo = lista.find((p) => p.nome === "demo-ponte") ?? lista[0]!;
  return nucleo.abrirProjeto(demo.pasta);
}

describe("Início", () => {
  it("rf_prj_11_lista_a_biblioteca_local", async () => {
    const { nucleo } = montar();
    const espiar = vi.spyOn(nucleo, "biblioteca");
    expect(await screen.findByText("Sua biblioteca")).toBeInTheDocument();
    expect((await screen.findAllByText("demo-ponte")).length).toBeGreaterThan(0);
    expect(espiar).not.toHaveBeenCalled(); // já chamado na montagem, antes do espião
  });

  it("rf_prj_10_importar_video_dub_entra_na_biblioteca", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const importar = vi.spyOn(nucleo, "importarPacote");
    montar(undefined, nucleo);
    fireEvent.click(await screen.findByRole("button", { name: /^Importar vídeo$/ }));
    await waitFor(() => expect(importar).toHaveBeenCalledWith("/simulado/Downloads/cena-dos-amigos.dub"));
    // a cena entra na biblioteca já escolhida; dá para dublar sozinho a partir dela
    fireEvent.click(await screen.findByRole("button", { name: /Dublar sozinho/ }));
    expect(await screen.findByRole("toolbar", { name: "Ações da gravação" })).toBeInTheDocument(); // estúdio
    expect(screen.queryByRole("toolbar", { name: "Ferramentas" })).not.toBeInTheDocument(); // sem edição
  });

  it("rf_edt_10_importar_mp4_abre_o_editor", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const importar = vi.spyOn(nucleo, "importarMp4");
    montar(undefined, nucleo);
    // "Criar novo vídeo" pergunta a origem (MP4 ou .dub) e abre o editor
    fireEvent.click(await screen.findByRole("button", { name: /Criar novo vídeo/ }));
    fireEvent.click(await screen.findByRole("button", { name: /Usar um MP4/ }));
    await waitFor(() => expect(importar).toHaveBeenCalled());
    expect(await screen.findByRole("toolbar", { name: "Ferramentas" })).toBeInTheDocument();
  });

  it("biblioteca_botao_direito_renomeia_e_remove", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const renomear = vi.spyOn(nucleo, "renomearCena");
    const remover = vi.spyOn(nucleo, "removerDaBiblioteca");
    montar(undefined, nucleo);
    const cena = await screen.findByRole("option", { name: /trailer-espacial/ });
    fireEvent.contextMenu(cena);
    fireEvent.click(await screen.findByRole("menuitem", { name: /Renomear/ }));
    const campo = await screen.findByLabelText("Nome da cena");
    fireEvent.change(campo, { target: { value: "Trailer novo" } });
    fireEvent.click(screen.getByRole("button", { name: "Salvar nome" }));
    await waitFor(() => expect(renomear).toHaveBeenCalledWith(expect.stringContaining("trailer-espacial"), "Trailer novo"));
    fireEvent.contextMenu(await screen.findByRole("option", { name: /Trailer novo/ }));
    fireEvent.click(await screen.findByRole("menuitem", { name: /Remover/ }));
    fireEvent.click(await screen.findByRole("button", { name: "Remover" }));
    await waitFor(() => expect(remover).toHaveBeenCalled());
    await waitFor(() => expect(screen.queryByRole("option", { name: /Trailer novo/ })).not.toBeInTheDocument());
  });
});

describe("Editor", () => {
  it("rf_edt_11_dividir_no_cursor_e_desfazer", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    const aplicar = vi.spyOn(nucleo, "aplicarEdicao");
    const desfazer = vi.spyOn(nucleo, "desfazer");
    montar({ nome: "editor" }, nucleo, demo);
    await screen.findByRole("toolbar", { name: "Ferramentas" });
    // seleciona o primeiro clipe de áudio e posiciona o cursor dentro dele
    const clipe = document.querySelector<HTMLElement>("[data-clipe]")!;
    fireEvent.click(clipe);
    await act(async () => {
      // o primeiro clipe agora é a fala 1 (F1 · Capitã, 27,0 s a 31,5 s)
      await nucleo.posicionar(28_000);
    });
    fireEvent.click(screen.getByRole("button", { name: /Dividir no cursor/ }));
    await waitFor(() => expect(aplicar).toHaveBeenCalled());
    const edicao = aplicar.mock.calls.at(-1)![0];
    expect(edicao.type).toBe("split_clip");
    fireEvent.keyDown(window, { key: "z", ctrlKey: true });
    await waitFor(() => expect(desfazer).toHaveBeenCalled());
  });

  it("rf_prj_09_exportar_pacote_respeita_incluir_gravacoes", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    const exportar = vi.spyOn(nucleo, "exportarPacote");
    montar({ nome: "editor" }, nucleo, demo);
    // a exportação fica escondida num ícone do topo, que abre um popup
    fireEvent.click(await screen.findByRole("button", { name: /^Exportar$/ }));
    fireEvent.click(await screen.findByRole("button", { name: "Exportar pacote .dub" }));
    await waitFor(() => expect(exportar).toHaveBeenCalledWith(expect.stringMatching(/\.dub$/), false));
    if (!screen.queryByRole("checkbox", { name: "Incluir minhas gravações" }))
      fireEvent.click(screen.getByRole("button", { name: /^Exportar$/ }));
    fireEvent.click(await screen.findByRole("checkbox", { name: "Incluir minhas gravações" }));
    fireEvent.click(screen.getByRole("button", { name: "Exportar pacote .dub" }));
    await waitFor(() => expect(exportar).toHaveBeenLastCalledWith(expect.stringMatching(/\.dub$/), true));
  });
});

describe("Editor · falas e personagens", () => {
  it("rf_edt_18_personagens_renomeia_exclui_e_camadas_f", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    const aplicar = vi.spyOn(nucleo, "aplicarEdicao");
    montar({ nome: "editor" }, nucleo, demo);
    // camadas F dos personagens em cima, A embaixo; sem faixa de takes
    expect(await screen.findByRole("button", { name: /Selecionar camada F1, Capitã/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Selecionar camada A1, Áudio original/ })).toBeInTheDocument();
    expect(screen.queryByText("Takes ativos")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Personagens" }));
    fireEvent.click(await screen.findByRole("button", { name: "Renomear Piloto" }));
    fireEvent.change(screen.getByLabelText("Novo nome de Piloto"), { target: { value: "Copiloto" } });
    fireEvent.click(screen.getByRole("button", { name: "Confirmar nome" }));
    await waitFor(() => expect(aplicar).toHaveBeenCalledWith({ type: "rename_character", character: "piloto", name: "Copiloto" }));
    fireEvent.click(await screen.findByRole("button", { name: "Excluir Copiloto" }));
    fireEvent.click(await screen.findByRole("button", { name: "Excluir" }));
    await waitFor(() => expect(aplicar).toHaveBeenCalledWith({ type: "delete_character", character: "piloto" }));
    await waitFor(() => expect(screen.queryByRole("button", { name: /Selecionar camada F2/ })).not.toBeInTheDocument());
  });

  it("rf_edt_19_adicionar_faixa_de_audio", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    const importar = vi.spyOn(nucleo, "importarAudio");
    montar({ nome: "editor" }, nucleo, demo);
    fireEvent.click(await screen.findByRole("button", { name: "Adicionar faixa de áudio" }));
    await waitFor(() => expect(importar).toHaveBeenCalledWith("/simulado/Músicas/instrumental.mp3"));
    expect(await screen.findByRole("button", { name: /Selecionar camada A3, instrumental/ })).toBeInTheDocument();
  });
});

describe("Sala", () => {
  it("rf_loc_02_pegar_personagem_envia_claim_character", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    await abrirDemo(nucleo);
    const comando = vi.spyOn(nucleo, "comandoSessao");
    montar({ nome: "inicio" }, nucleo);
    fireEvent.click(await screen.findByRole("button", { name: /Hospedar sala/ }));
    const pegar = await screen.findAllByRole("button", { name: /^(Pegar|Trocar)$/ });
    fireEvent.click(pegar[0]!);
    await waitFor(() =>
      expect(comando.mock.calls.some(([, c]) => c.type === "claim_character" || c.type === "release_character")).toBe(true),
    );
  });
});

describe("Resultado", () => {
  it("rf_prj_06_salvar_video_usa_o_destino_escolhido", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    await nucleo.iniciarSessao("sozinho", [{ id: "j1", nome: "Jogador 1" }]);
    const exportar = vi.spyOn(nucleo, "exportarMp4");
    vi.spyOn(nucleo, "resultadoCena").mockResolvedValue({
      nota: 82,
      classificacao: "A",
      componentes: { sync: 90, coverage: 80, technical: 70 },
      falas: [],
      xp_ganho: 120,
      desafios: [{ id: "d1", nome: "Elenco completo", concluido: true }],
      regras_versao: 1,
    });
    montar({ nome: "resultado" }, nucleo, demo);
    expect(await screen.findByLabelText("Classificação A")).toBeInTheDocument();
    // a nota não oferece pacote .dub nem voltar ao editor
    expect(screen.queryByRole("button", { name: /\.dub/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /editor/i })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Salvar vídeo" }));
    await waitFor(() => expect(exportar).toHaveBeenCalledWith(expect.stringMatching(/\.mp4$/)));
  });

  it("rf_exp_08_estreia_antes_da_nota", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const tocar = vi.spyOn(nucleo, "tocar");
    const resultado = vi.spyOn(nucleo, "resultadoCena");
    const comando = vi.spyOn(nucleo, "comandoSessao");
    montar(undefined, nucleo);
    // sozinho: escolhe a cena, dubla e conclui
    fireEvent.click(await screen.findByRole("button", { name: /Dublar sozinho/ }));
    fireEvent.click(await screen.findByRole("button", { name: /Concluir/ }));
    // a estreia toca sozinha; a nota ainda não aparece
    expect(await screen.findByRole("button", { name: "Maximizar vídeo" })).toBeInTheDocument();
    await waitFor(() => expect(tocar).toHaveBeenCalledWith(0, null));
    expect(resultado).not.toHaveBeenCalled();
    // depois que a cena para, "Ver resultado" libera e leva à nota
    await act(async () => {
      await nucleo.pausar();
    });
    const ver = await screen.findByRole("button", { name: "Ver resultado" });
    await waitFor(() => expect(ver).toBeEnabled());
    fireEvent.click(ver);
    await waitFor(() => expect(comando.mock.calls.some(([, c]) => c.type === "ready_for_results")).toBe(true));
    await waitFor(() => expect(resultado).toHaveBeenCalled());
  });
});

describe("Movimento reduzido (RNF-EXP-07)", () => {
  it("rnf_exp_07_sem_animacao_quando_o_sistema_pede", () => {
    const original = window.matchMedia;
    window.matchMedia = ((q: string) => ({
      matches: q.includes("reduce"),
      media: q,
      onchange: null,
      addListener: () => undefined,
      removeListener: () => undefined,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
      dispatchEvent: () => false,
    })) as typeof window.matchMedia;
    try {
      expect(movimentoReduzido()).toBe(true);
      const el = document.createElement("span");
      const tween = animarNumero(el, 0, 87);
      expect(tween).toBeNull();
      expect(el.textContent).toBe("87");
    } finally {
      window.matchMedia = original;
    }
  });
});
