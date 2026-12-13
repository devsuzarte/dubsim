// Fluxos das 5 telas sobre o núcleo simulado: a interface envia os comandos certos ao núcleo
// (contrato servicos/nucleo.ts) e mostra o que ele devolve.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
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

  it("busca_de_cena_filtra_a_biblioteca_sem_acento", async () => {
    montar();
    const lista = await screen.findByRole("listbox", { name: "Cenas da biblioteca" });
    await waitFor(() => expect(within(lista).getAllByRole("listitem").length).toBe(2));
    const busca = screen.getByRole("searchbox", { name: "Buscar cena na biblioteca" });
    fireEvent.change(busca, { target: { value: "TRAILER" } });
    expect(within(lista).getAllByRole("listitem")).toHaveLength(1);
    expect(within(lista).getByText("trailer-espacial")).toBeInTheDocument();
    fireEvent.change(busca, { target: { value: "nada disso" } });
    expect(within(lista).queryAllByRole("listitem")).toHaveLength(0);
    expect(screen.getByText("Nenhuma cena com «nada disso».")).toBeInTheDocument();
    fireEvent.keyDown(busca, { key: "Escape" });
    expect(within(lista).getAllByRole("listitem")).toHaveLength(2);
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
    // A0 (original), F1/F2 (falas de cada personagem) e A1 (fundo); sem faixa de takes
    expect(await screen.findByRole("button", { name: /Camada A0, Áudio original/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Falas F1, Capitã/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Camada A1, Fundo/ })).toBeInTheDocument();
    expect(screen.queryByText("Takes ativos")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Personagens" }));
    fireEvent.click(await screen.findByRole("button", { name: "Renomear Piloto" }));
    fireEvent.change(screen.getByLabelText("Novo nome de Piloto"), { target: { value: "Copiloto" } });
    fireEvent.click(screen.getByRole("button", { name: "Confirmar nome" }));
    await waitFor(() => expect(aplicar).toHaveBeenCalledWith({ type: "rename_character", character: "piloto", name: "Copiloto" }));
    fireEvent.click(await screen.findByRole("button", { name: "Excluir Copiloto" }));
    fireEvent.click(await screen.findByRole("button", { name: "Excluir" }));
    await waitFor(() => expect(aplicar).toHaveBeenCalledWith({ type: "delete_character", character: "piloto" }));
    await waitFor(() => expect(screen.queryByRole("button", { name: /Falas F2/ })).not.toBeInTheDocument());
  });

  it("rf_edt_19_adicionar_faixa_de_audio", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    const importar = vi.spyOn(nucleo, "importarAudio");
    montar({ nome: "editor" }, nucleo, demo);
    fireEvent.click(await screen.findByRole("button", { name: "Adicionar faixa de áudio" }));
    await waitFor(() => expect(importar).toHaveBeenCalledWith("/simulado/Músicas/instrumental.mp3"));
    expect(await screen.findByRole("button", { name: /Camada A2, instrumental/ })).toBeInTheDocument();
  });

  it("ferramentas_agem_no_clique_sem_abrir_popup", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    const aplicar = vi.spyOn(nucleo, "aplicarEdicao");
    montar({ nome: "editor" }, nucleo, demo);
    const fala1 = await screen.findByRole("button", { name: /^Fala 1, Capitã/ });
    // Selecionar: clicar só seleciona, nenhum popup abre
    fireEvent.click(fala1);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    // Tesoura sobre a fala: divide a fala
    fireEvent.click(screen.getByRole("button", { name: /^Cortar no clique/ }));
    fireEvent.click(fala1);
    await waitFor(() => expect(aplicar.mock.calls.some(([e]) => e.type === "split_line")).toBe(true));
    // Editar: abre o popup da fala
    fireEvent.click(screen.getByRole("button", { name: /^Editar o que clicar/ }));
    fireEvent.click(await screen.findByRole("button", { name: /^Fala 1, Capitã/ }));
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    // Lixeira: exclui a fala clicada
    fireEvent.click(screen.getByRole("button", { name: /^Excluir o que clicar/ }));
    fireEvent.click(await screen.findByRole("button", { name: /^Fala 2, Capitã/ }));
    await waitFor(() => expect(aplicar.mock.calls.some(([e]) => e.type === "delete_line")).toBe(true));
  });

  it("titulo_do_projeto_editavel", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    const aplicar = vi.spyOn(nucleo, "aplicarEdicao");
    montar({ nome: "editor" }, nucleo, demo);
    fireEvent.click(await screen.findByRole("button", { name: /^Nome do projeto: demo-ponte/ }));
    const campo = screen.getByLabelText("Nome do projeto");
    fireEvent.change(campo, { target: { value: "Ponte final" } });
    fireEvent.keyDown(campo, { key: "Enter" });
    await waitFor(() => expect(aplicar).toHaveBeenCalledWith({ type: "rename_project", name: "Ponte final" }));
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

/** Início → popup "Entrar em sala" → código → Entrar. */
async function entrarPeloPopup(codigo: string) {
  fireEvent.click(await screen.findByRole("button", { name: /^Entrar em sala$/ }));
  const dialogo = await screen.findByRole("dialog", { name: "Entrar em sala" });
  fireEvent.change(within(dialogo).getByPlaceholderText(/ABC234/), { target: { value: codigo } });
  fireEvent.click(within(dialogo).getByRole("button", { name: /^Entrar$/ }));
  return dialogo;
}

describe("Sala · cena da sala (RF-LAN-14..16)", () => {
  it("rf_lan_14_convidado_baixa_a_cena_e_ve_o_status", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const baixar = vi.spyOn(nucleo, "baixarCena");
    montar(undefined, nucleo);
    await entrarPeloPopup("ABC234");
    // entrou como convidado (não como anfitrião), mesmo com o mesmo id de perfil
    expect(await screen.findByRole("button", { name: /Baixar a cena/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Começar dublagem/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Adicionar jogador neste PC/ })).not.toBeInTheDocument();
    const botao = screen.getByRole("button", { name: /Baixar a cena/ });
    fireEvent.click(botao);
    expect(baixar).toHaveBeenCalledTimes(1);
    // resposta na hora, no próprio botão, que não aceita outro clique
    const baixando = await screen.findByRole("button", { name: /Baixando… \d+%/ });
    expect(baixando).toBeDisabled();
    fireEvent.click(baixando);
    expect(baixar).toHaveBeenCalledTimes(1);
    expect(await screen.findByText("Cena pronta neste PC", {}, { timeout: 4000 })).toBeInTheDocument();
  });

  it("rf_lan_16_anfitriao_troca_a_cena_sem_fechar_a_sala", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    await nucleo.importarPacote("/simulado/Downloads/cena-dos-amigos.dub"); // uma segunda cena
    await abrirDemo(nucleo);
    const trocar = vi.spyOn(nucleo, "trocarCena");
    montar({ nome: "inicio" }, nucleo);
    fireEvent.click(await screen.findByRole("button", { name: /Hospedar sala/ }));
    fireEvent.click(await screen.findByRole("button", { name: /Trocar cena/ }));
    const dialogo = await screen.findByRole("dialog", { name: "Trocar a cena da sala" });
    const opcoes = Array.from(dialogo.querySelectorAll<HTMLButtonElement>(".opcao-grande:not(:disabled)"));
    expect(opcoes.length).toBeGreaterThan(0);
    fireEvent.click(opcoes[0]!);
    await waitFor(() => expect(trocar).toHaveBeenCalled());
    expect(await screen.findByText("CÓDIGO DA SALA")).toBeInTheDocument(); // a sala continua aberta
  });
});

describe("Perfil", () => {
  it("perfil_sem_nivel_e_com_nome_editavel", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const renomear = vi.spyOn(nucleo, "renomearPerfil");
    montar(undefined, nucleo);
    const chip = await screen.findByRole("button", { name: /^Perfil: Dublador/ });
    expect(screen.queryByText(/Nível/)).not.toBeInTheDocument();
    fireEvent.click(chip);
    const nome = await screen.findByRole("textbox", { name: "Nome" });
    fireEvent.change(nome, { target: { value: "Benjamin" } });
    fireEvent.click(screen.getByRole("button", { name: "Salvar" }));
    await waitFor(() => expect(renomear).toHaveBeenCalledWith("Benjamin"));
    expect(await screen.findByRole("button", { name: /^Perfil: Benjamin/ })).toBeInTheDocument();
  });
});

describe("Rodada 5 · espectador, toasts, biblioteca, perfil e idioma", () => {
  it("rf_lan_14_erro_ao_baixar_a_cena_aparece_em_popup", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    vi.spyOn(nucleo, "baixarCena").mockRejectedValue("Sem conexão com o anfitrião.");
    montar(undefined, nucleo);
    await entrarPeloPopup("ABC234");
    fireEvent.click(await screen.findByRole("button", { name: /Baixar a cena/ }));
    const popup = await screen.findByRole("dialog", { name: "Não foi possível baixar a cena" });
    expect(within(popup).getByText("Sem conexão com o anfitrião.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Baixar a cena/ })).toBeEnabled();
  });

  it("rf_ses_16_todo_mundo_entra_assistindo_e_dubla_ao_pegar_personagem", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const entrar = vi.spyOn(nucleo, "entrarSalaLan");
    const comando = vi.spyOn(nucleo, "comandoSessao");
    montar(undefined, nucleo);
    await entrarPeloPopup("ABC234");
    await waitFor(() => expect(entrar).toHaveBeenCalledWith("ABC234", expect.any(String)));
    const espectadores = await screen.findByRole("region", { name: /^ESPECTADORES/ });
    expect(await within(espectadores).findByText(/Dublador 0427/)).toBeInTheDocument();
    // o anfitrião tem a coroa
    expect(within(espectadores).getByText("anfitrião")).toBeInTheDocument();
    fireEvent.click((await screen.findAllByRole("button", { name: /^Pegar$/ }))[0]!);
    await waitFor(() => expect(comando.mock.calls.some(([, c]) => c.type === "claim_character")).toBe(true));
    const participantes = screen.getByRole("region", { name: /^PARTICIPANTES/ });
    expect(await within(participantes).findByText(/Dublador 0427/)).toBeInTheDocument();
    // o anfitrião (simulado) começa a dublagem: o convidado vai junto para o estúdio
    expect(await screen.findByRole("toolbar", { name: "Ações da gravação" }, { timeout: 4000 })).toBeInTheDocument();
  });

  it("erro_do_campo_fica_no_componente_e_aviso_vira_toast", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    montar(undefined, nucleo);
    const dialogo = await entrarPeloPopup("AB");
    // código curto: o erro aparece embaixo do campo, não num toast
    const erro = await within(dialogo).findByRole("alert");
    expect(erro).toHaveTextContent(/código da sala/);
    expect(within(dialogo).getByPlaceholderText(/ABC234/)).toHaveAttribute("aria-invalid", "true");
  });

  it("rf_dub_04_trecho_original_toca_ao_chegar_na_fala", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const ouvir = vi.spyOn(nucleo, "ouvirOriginal");
    const demo = await abrirDemo(nucleo);
    montar(undefined, nucleo);
    fireEvent.click(await screen.findByRole("button", { name: /Dublar sozinho/ }));
    await waitFor(() => expect(ouvir).toHaveBeenCalledWith(demo.projeto.lines[0]!.id));
    fireEvent.click(screen.getByRole("button", { name: "Próxima fala" }));
    await waitFor(() => expect(ouvir).toHaveBeenCalledWith(demo.projeto.lines[1]!.id));
  });

  it("toast_no_canto_com_titulo_e_descricao", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    montar({ nome: "editor" }, nucleo, demo);
    fireEvent.keyDown(window, { key: "s" });
    expect(await screen.findByText("Nada selecionado")).toBeInTheDocument();
    expect(screen.getByText(/para dividir no cursor/)).toBeInTheDocument();
  });

  it("biblioteca_visoes_e_capa", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const capa = vi.spyOn(nucleo, "definirCapa");
    vi.spyOn(nucleo, "escolherImagem").mockResolvedValue("data:image/png;base64,AAAA");
    montar(undefined, nucleo);
    const lista = await screen.findByRole("listbox", { name: "Cenas da biblioteca" });
    expect(lista).toHaveClass("cenas2--grade");
    // personagens e falas em linhas separadas
    expect(screen.getAllByText("2 personagens").length).toBeGreaterThan(0);
    expect(screen.getAllByText("4 falas").length).toBeGreaterThan(0);
    fireEvent.click(screen.getByRole("radio", { name: "Lista" }));
    expect(lista).toHaveClass("cenas2--lista");
    fireEvent.click(screen.getByRole("radio", { name: "Compacta" }));
    expect(lista).toHaveClass("cenas2--compacta");
    fireEvent.click(screen.getAllByRole("button", { name: /^Opções de / })[0]!);
    fireEvent.click(await screen.findByRole("menuitem", { name: /Escolher capa/ }));
    await waitFor(() => expect(capa).toHaveBeenCalledWith(expect.any(String), "data:image/png;base64,AAAA"));
    expect(await screen.findByText("Capa trocada")).toBeInTheDocument();
  });

  it("foto_com_recorte_sem_tirar_foto", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const foto = vi.spyOn(nucleo, "definirFotoPerfil");
    vi.spyOn(nucleo, "escolherImagem").mockResolvedValue("data:image/gif;base64,R0lGOD");
    montar(undefined, nucleo);
    fireEvent.click(await screen.findByRole("button", { name: /^Perfil: / }));
    expect(screen.queryByRole("button", { name: /Tirar foto/ })).not.toBeInTheDocument();
    fireEvent.click(await screen.findByRole("button", { name: /Escolher foto/ }));
    expect(await screen.findByRole("dialog", { name: "Ajustar foto" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Girar para a direita" }));
    fireEvent.click(screen.getByRole("button", { name: /Usar esta foto/ }));
    await waitFor(() => expect(foto).toHaveBeenCalledWith("data:image/gif;base64,R0lGOD", expect.anything(), 1));
  });

  it("aparencia_do_sistema_e_idioma_ingles", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const salvar = vi.spyOn(nucleo, "salvarAparencia");
    montar(undefined, nucleo);
    fireEvent.click(await screen.findByRole("button", { name: /^Perfil: / }));
    fireEvent.click(await screen.findByRole("tab", { name: /Sistema/ }));
    fireEvent.click(screen.getByRole("radio", { name: /Neon/ }));
    // prévia ao vivo: o tema já muda antes de salvar
    expect(document.documentElement.style.getPropertyValue("--laranja")).toBe("#ff3fa4");
    fireEvent.click(screen.getByRole("radio", { name: "English (US)" }));
    fireEvent.click(screen.getByRole("button", { name: "Salvar" }));
    await waitFor(() => expect(salvar).toHaveBeenCalled());
    expect((salvar.mock.calls[0]![0] as { sistema: { idioma: string } }).sistema.idioma).toBe("en-US");
    expect(await screen.findByRole("heading", { name: /Pick the scene\./ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Host room/ })).toBeInTheDocument();
    // volta ao português para os outros testes
    const { definirIdioma } = await import("../i18n");
    act(() => definirIdioma("pt-BR"));
  });
});

describe("Resultado", () => {
  it("rf_lan_16_voltar_ao_lobby_e_sair_da_sala", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo2 = await abrirDemo(nucleo);
    vi.spyOn(nucleo, "resultadoCena").mockResolvedValue({
      nota: 70,
      classificacao: "B",
      componentes: { sync: 70, coverage: 70, technical: 70 },
      falas: [],
      xp_ganho: 0,
      desafios: [],
      regras_versao: 1,
    });
    const comando = vi.spyOn(nucleo, "comandoSessao");
    const sair = vi.spyOn(nucleo, "sairSala");
    montar({ nome: "inicio" }, nucleo);
    // sala hospedada → pega um personagem → dubla → estreia → nota
    fireEvent.click(await screen.findByRole("button", { name: /Hospedar sala/ }));
    fireEvent.click((await screen.findAllByRole("button", { name: /^Pegar$/ }))[0]!);
    const comecar = await screen.findByRole("button", { name: "Começar dublagem" });
    await waitFor(() => expect(comecar).toBeEnabled());
    fireEvent.click(comecar);
    fireEvent.click(await screen.findByRole("button", { name: /Concluir/ }));
    // confirmação: "Você tem certeza que deseja finalizar todas as gravações?"
    fireEvent.click(await screen.findByRole("button", { name: /Finalizar gravações/ }));
    // sala de espera: o vídeo final chega, todos dão pronto e o anfitrião dá o play
    fireEvent.click(await screen.findByRole("button", { name: /^Pronto$/ }));
    const assistir = await screen.findByRole("button", { name: /Assistir vídeo final/ });
    await screen.findByText(/2 de 2 prontos para assistir/, {}, { timeout: 4000 });
    await waitFor(() => expect(assistir).toBeEnabled(), { timeout: 4000 });
    fireEvent.click(assistir);
    await waitFor(() => expect(comando.mock.calls.some(([, c]) => c.type === "play_premiere")).toBe(true));
    await act(async () => {
      await nucleo.pausar();
    });
    const ver = await screen.findByRole("button", { name: "Ver resultado" });
    await waitFor(() => expect(ver).toBeEnabled());
    fireEvent.click(ver);
    expect(await screen.findByLabelText("Classificação B")).toBeInTheDocument();
    // multijogador: sem "Dublar de novo" e sem XP
    expect(screen.queryByRole("button", { name: "Dublar de novo" })).not.toBeInTheDocument();
    expect(screen.queryByText(/XP/)).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Voltar ao lobby" }));
    await waitFor(() => expect(comando.mock.calls.some(([, c]) => c.type === "new_round")).toBe(true));
    expect(await screen.findByText("CÓDIGO DA SALA")).toBeInTheDocument(); // de volta à sala, mesma sala
    // personagens livres de novo: outros podem dublar ou assistir
    await waitFor(() => expect(screen.queryAllByRole("button", { name: /^Trocar$/ })).toHaveLength(0));
    expect(screen.getAllByRole("button", { name: /^Pegar$/ }).length).toBe(demo2.projeto.characters.length);
    // sair da sala pede confirmação; "Continuar na sala" não desconecta
    fireEvent.click(screen.getByRole("button", { name: "Sair da sala" }));
    const popup = await screen.findByRole("dialog", { name: "Sair da sala?" });
    fireEvent.click(within(popup).getByRole("button", { name: "Continuar na sala" }));
    expect(sair).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Sair da sala" }));
    fireEvent.click(within(await screen.findByRole("dialog", { name: "Sair da sala?" })).getByRole("button", { name: /Sair da sala/ }));
    await waitFor(() => expect(sair).toHaveBeenCalled());
    expect(await screen.findByText("Sua biblioteca")).toBeInTheDocument();
  });

  it("rf_exp_09_fala_por_fala_sem_refazer", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    await nucleo.iniciarSessao("sozinho", [{ id: "j1", nome: "Jogador 1" }]);
    vi.spyOn(nucleo, "resultadoCena").mockResolvedValue({
      nota: 60,
      classificacao: "C",
      componentes: { sync: 60, coverage: 60, technical: 60 },
      falas: [{ fala: demo.projeto.lines[0]!.id, personagem: demo.projeto.characters[0]!.id, participante: "j1", take: null, nota: null }],
      xp_ganho: 0,
      desafios: [],
      regras_versao: 1,
    });
    montar({ nome: "resultado" }, nucleo, demo);
    expect(await screen.findByText("FALA POR FALA")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /refazer|regravar/i })).not.toBeInTheDocument();
  });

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
    // confirmação: "Você tem certeza que deseja finalizar todas as gravações?"
    fireEvent.click(await screen.findByRole("button", { name: /Finalizar gravações/ }));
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

describe("Rodada de 13/12/2026 · falas, efeitos, escuta, janela e pasta", () => {
  it("rf_edt_23_editar_personagem_e_texto_da_fala_depois_de_criada", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    const aplicar = vi.spyOn(nucleo, "aplicarEdicao");
    montar({ nome: "editor" }, nucleo, demo);
    // Selecionar: o 2º clique na fala já selecionada abre a edição
    const fala1 = await screen.findByRole("button", { name: /^Fala 1, Capitã/ });
    fireEvent.click(fala1);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    fireEvent.click(fala1);
    const dialogo = await screen.findByRole("dialog", { name: "Editar fala" });
    const piloto = demo.projeto.characters.find((c) => c.name === "Piloto")!;
    fireEvent.change(within(dialogo).getByLabelText("Personagem (muda a faixa F)"), { target: { value: piloto.id } });
    fireEvent.change(within(dialogo).getByLabelText("Texto da fala"), { target: { value: "Motores ligados!" } });
    fireEvent.click(within(dialogo).getByRole("button", { name: "Salvar alterações" }));
    await waitFor(() =>
      expect(aplicar).toHaveBeenCalledWith(
        expect.objectContaining({ type: "update_line", line: demo.projeto.lines[0]!.id, character: piloto.id, text: "Motores ligados!" }),
      ),
    );
  });

  it("rf_edt_23_fala_passa_para_um_personagem_novo", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    const aplicar = vi.spyOn(nucleo, "aplicarEdicao");
    montar({ nome: "editor" }, nucleo, demo);
    fireEvent.click(await screen.findByRole("button", { name: /^Editar o que clicar/ }));
    fireEvent.click(await screen.findByRole("button", { name: /^Fala 1, Capitã/ }));
    const dialogo = await screen.findByRole("dialog", { name: "Editar fala" });
    fireEvent.change(within(dialogo).getByLabelText("Personagem (muda a faixa F)"), { target: { value: "__novo__" } });
    const salvar = within(dialogo).getByRole("button", { name: "Salvar alterações" });
    expect(salvar).toBeDisabled();
    fireEvent.change(within(dialogo).getByLabelText("Nome do novo personagem"), { target: { value: "Ogro" } });
    fireEvent.click(salvar);
    await waitFor(() => expect(aplicar).toHaveBeenCalledWith({ type: "add_character", name: "Ogro" }));
    await waitFor(() => expect(aplicar.mock.calls.some(([e]) => e.type === "update_line")).toBe(true));
  });

  it("rf_edt_24_efeitos_numa_fala_valem_so_para_ela", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    const aplicar = vi.spyOn(nucleo, "aplicarEdicao");
    montar({ nome: "editor" }, nucleo, demo);
    fireEvent.click(await screen.findByRole("button", { name: /^Efeitos do que clicar/ }));
    fireEvent.click(await screen.findByRole("button", { name: /^Fala 2, Capitã/ }));
    const dialogo = await screen.findByRole("dialog", { name: "Efeitos desta fala" });
    // só os efeitos: nada de trocar personagem ou texto aqui
    expect(within(dialogo).queryByLabelText("Texto da fala")).not.toBeInTheDocument();
    expect(within(dialogo).getByText("EFEITOS SÓ DESTA FALA")).toBeInTheDocument();
    fireEvent.click(within(dialogo).getByRole("checkbox", { name: /^Reverb/ }));
    await waitFor(() =>
      expect(aplicar).toHaveBeenCalledWith(expect.objectContaining({ type: "set_line_effects", line: demo.projeto.lines[1]!.id })),
    );
    expect(aplicar.mock.calls.some(([e]) => e.type === "set_character_effects")).toBe(false);
  });

  it("rf_edt_23_altura_da_faixa_de_falas_ajustavel", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const demo = await abrirDemo(nucleo);
    localStorage.removeItem("dubsim.editor.alturas-faixas");
    montar({ nome: "editor" }, nucleo, demo);
    const alca = await screen.findByRole("separator", { name: /^Altura da faixa F1/ });
    const trilha = document.querySelector<HTMLElement>(`[data-personagem="${demo.projeto.characters[0]!.id}"]`)!;
    expect(trilha.style.getPropertyValue("--lt-linha")).toBe("");
    fireEvent.keyDown(alca, { key: "ArrowDown" });
    fireEvent.keyDown(alca, { key: "ArrowDown" });
    expect(trilha.style.getPropertyValue("--lt-linha")).toMatch(/px$/);
    expect(localStorage.getItem("dubsim.editor.alturas-faixas")).toContain(demo.projeto.characters[0]!.id);
    fireEvent.doubleClick(alca);
    expect(trilha.style.getPropertyValue("--lt-linha")).toBe("");
  });

  it("rf_dub_14_ouvir_o_instrumental_ou_o_original", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const original = vi.spyOn(nucleo, "ouvirOriginal");
    const instrumental = vi.spyOn(nucleo, "ouvirInstrumental");
    const gravar = vi.spyOn(nucleo, "iniciarGravacao");
    localStorage.removeItem("dubsim.estudio.escuta");
    await abrirDemo(nucleo);
    montar(undefined, nucleo);
    fireEvent.click(await screen.findByRole("button", { name: /Dublar sozinho/ }));
    const escolha = await screen.findByRole("radiogroup", { name: "O que ouvir no trecho e na gravação" });
    expect(within(escolha).getByRole("radio", { name: /Original/ })).toHaveAttribute("aria-checked", "true");
    fireEvent.click(within(escolha).getByRole("radio", { name: /Instrumental/ }));
    expect(localStorage.getItem("dubsim.estudio.escuta")).toBe("instrumental");
    await waitFor(() => expect(original).toHaveBeenCalled()); // ao chegar na fala
    await act(async () => {
      await nucleo.pausar();
    });
    original.mockClear();
    fireEvent.click(screen.getByRole("button", { name: /Ouvir trecho/ }));
    await waitFor(() => expect(instrumental).toHaveBeenCalled());
    expect(original).not.toHaveBeenCalled();
    await waitFor(() => expect(screen.getByRole("button", { name: /^Gravar$/ })).not.toBeDisabled());
    await act(async () => {
      await nucleo.pausar();
    });
    fireEvent.click(screen.getByRole("button", { name: /^Gravar$/ }));
    await waitFor(() => expect(gravar).toHaveBeenCalled());
    expect(gravar.mock.calls[0]![2]).toBe(false);
    localStorage.removeItem("dubsim.estudio.escuta");
  });

  it("pasta_das_cenas_em_outro_disco_nas_configuracoes", async () => {
    const nucleo = criarNucleoSimulado({ escalaTempo: 0.01 });
    const definir = vi.spyOn(nucleo, "definirPastaDasCenas");
    montar(undefined, nucleo);
    // sem o botão de sair ao lado do perfil (fechar fica no X da janela)
    expect(screen.queryByRole("button", { name: "Sair do DUBSIM" })).not.toBeInTheDocument();
    fireEvent.click(await screen.findByRole("button", { name: /^Perfil: / }));
    fireEvent.click(await screen.findByRole("tab", { name: /Sistema/ }));
    expect(await screen.findByTestId("pasta-cenas-atual")).toHaveTextContent("/simulado/Documentos/DUBSIM");
    fireEvent.click(screen.getByRole("button", { name: /Escolher outra pasta ou disco/ }));
    await waitFor(() => expect(definir).toHaveBeenCalledWith("D:/Dublagens"));
    expect(await screen.findByTestId("pasta-cenas-atual")).toHaveTextContent("D:/Dublagens");
    fireEvent.click(screen.getByRole("button", { name: "Voltar à pasta padrão" }));
    await waitFor(() => expect(definir).toHaveBeenLastCalledWith(null));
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
