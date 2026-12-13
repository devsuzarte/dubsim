// Ponte fina entre a interface e o núcleo Rust: só envia comandos e assina eventos.
// Nenhuma regra de negócio fica aqui (ADR-0011 §1, CLAUDE.md regra 2).
// CONTRATO: nomes de comandos e eventos em docs/dev/contratos-mvp.md; devem bater com
// `#[tauri::command]` e com as constantes de evento em src-tauri/src.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { SessionView } from "../tipos/sessao";
import type { Edicao, PastaDasCenas, ProjetoAberto, ProjetoResumo } from "../tipos/projeto";
import type {
  Dispositivos,
  EstadoGravacao,
  InfoSalaLan,
  JogadorLocal,
  ModoSessao,
  NivelEntrada,
  Perfil,
  ProgressoExportacao,
  Relogio,
  ResultadoCena,
  TakeGravado,
} from "../tipos/estudio";

/** Comando de sessão do núcleo (`dubsim_session::Command`), JSON com `type` em snake_case. */
/** Recorte em pixels da imagem já girada. */
export interface Recorte {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type ComandoSessao = { type: string } & Record<string, unknown>;

export type Cancelar = () => void;

/** Tudo o que a interface pode pedir ao núcleo. */
export interface Nucleo {
  // Projeto e editor
  importarMp4(caminhoMp4: string): Promise<ProjetoAberto>;
  abrirProjeto(pasta: string): Promise<ProjetoAberto>;
  salvarProjeto(): Promise<ProjetoAberto>;
  projetosRecentes(): Promise<ProjetoResumo[]>;
  /** Biblioteca local: todos os projetos na pasta do app (importados, editados, salvos). */
  biblioteca(): Promise<ProjetoResumo[]>;
  /** Importa um pacote de cena .dub para a biblioteca e abre o projeto (RF-PRJ-10). */
  importarPacote(caminhoDub: string): Promise<ProjetoAberto>;
  /** Remove a cena da biblioteca (apaga a pasta dela). */
  removerDaBiblioteca(pasta: string): Promise<void>;
  /** Muda o nome da cena na biblioteca. */
  renomearCena(pasta: string, nome: string): Promise<void>;
  /** Capa da cena (imagem até 10 MB); null volta ao primeiro quadro do vídeo. */
  definirCapa(pasta: string, imagem: string | null): Promise<void>;
  /** Faixa de áudio extra (instrumental, música) a partir de um arquivo (RF-EDT-19). */
  importarAudio(caminho: string): Promise<ProjetoAberto>;
  /** Gera o pacote .dub do projeto aberto (RF-PRJ-09); sem gravações por padrão. */
  exportarPacote(destino: string, incluirGravacoes: boolean): Promise<void>;
  aplicarEdicao(edicao: Edicao): Promise<ProjetoAberto>;
  desfazer(): Promise<ProjetoAberto>;
  refazer(): Promise<ProjetoAberto>;
  /** picos normalizados (0 a 1) de uma fonte de áudio, para desenhar a onda */
  formaDeOnda(fonte: string, pontos: number): Promise<number[]>;
  /** URL que o <video> pode carregar para um caminho relativo à pasta do projeto */
  urlDeMidia(pasta: string, arquivoRelativo: string): string;

  // Reprodução (relógio mestre no Rust)
  /** comGravacoes: estreia/nota (padrão). O editor toca a cena sem gravações (false). */
  tocar(deMs: number, ateMs?: number | null, comGravacoes?: boolean): Promise<void>;
  pausar(): Promise<void>;
  posicionar(ms: number): Promise<void>;
  ouvirOriginal(fala: string): Promise<void>;
  /** ensaio só com o instrumental (A1, A2…), sem a voz original */
  ouvirInstrumental(fala: string): Promise<void>;
  ouvirTake(take: string): Promise<void>;

  // Dispositivos
  listarDispositivos(): Promise<Dispositivos>;
  escolherEntrada(participante: string, entradaId: string): Promise<void>;
  /** abre o microfone do jogador sem trocar o que já está em uso; devolve o id em uso */
  abrirEntrada(participante: string): Promise<string | null>;
  escolherSaida(saidaId: string): Promise<void>;
  /** volume de escuta (0 a 2; 1 = normal): só o que sai no fone, não muda takes nem exportação */
  volumeSaida(volume: number): Promise<void>;

  // Sessão (single player, mesmo PC e LAN passam pelo núcleo de sessão)
  iniciarSessao(modo: ModoSessao, jogadores: JogadorLocal[]): Promise<SessionView>;
  /** `espectador`: só assiste (dublagem, estreia e nota), sem dublar. */
  entrarSalaLan(codigoOuEndereco: string, nome: string, espectador?: boolean): Promise<SessionView>;
  infoSalaLan(): Promise<InfoSalaLan | null>;
  /** Sala (participante): pede a cena ao anfitrião; o progresso vem na sessão (scene_status). */
  baixarCena(): Promise<void>;
  /** Sai da sala/sessão (anfitrião fecha a sala; convidado desconecta). */
  sairSala(): Promise<void>;
  /** Sala (participante): indica uma cena da biblioteca deste PC. */
  indicarCena(pasta: string): Promise<SessionView>;
  /** Sala (anfitrião): troca a cena sem fechar a sala. */
  trocarCena(pasta: string): Promise<SessionView>;
  /** Sala (anfitrião): usa uma cena indicada (da biblioteca ou pedida a quem indicou). */
  usarIndicada(cena: string, versao: string): Promise<SessionView>;
  /** Windows: a regra do app no Firewall existe? null fora do Windows. */
  firewallLiberado(): Promise<boolean | null>;
  /** Windows: cria a regra de entrada do app no Firewall (pede confirmação do Windows). */
  liberarFirewall(): Promise<void>;
  comandoSessao(participante: string, comando: ComandoSessao): Promise<SessionView>;

  // Gravação
  /** ouvirOriginal: toca a voz original da fala como guia durante o take (padrão: sim). */
  iniciarGravacao(participante: string, fala: string, ouvirOriginal?: boolean): Promise<void>;
  pararGravacao(participante: string): Promise<TakeGravado>;
  resultadoCena(): Promise<ResultadoCena>;

  // Exportação
  exportarMp4(destino: string): Promise<void>;
  exportarWav(destino: string): Promise<void>;
  cancelarExportacao(): Promise<void>;

  // Perfis
  perfilAtual(): Promise<Perfil>;
  listarPerfis(): Promise<Perfil[]>;
  criarPerfil(nome: string): Promise<Perfil>;
  escolherPerfil(id: string): Promise<Perfil>;
  renomearPerfil(nome: string): Promise<Perfil>;
  /** Foto do perfil, passo 1: copia a imagem (PNG/JPG/WEBP/GIF até 10 MB) e devolve a cópia. */
  prepararFoto(caminho: string): Promise<string>;
  /** Passo 2: gira (quartos de volta) e recorta a cópia; GIF continua animado. */
  definirFotoPerfil(original: string, recorte: Recorte | null, quartos: number): Promise<Perfil>;
  /** Personalização (JSON guardado como está) e imagem de fundo (copiada, até 10 MB). */
  lerAparencia(): Promise<unknown>;
  salvarAparencia(valor: unknown): Promise<void>;
  imagemDeFundo(caminho: string): Promise<string>;
  /** URL para mostrar um arquivo local (foto do perfil) no app. */
  urlDeArquivo(caminho: string): string;

  // Diálogos do sistema
  escolherArquivoMp4(): Promise<string | null>;
  escolherArquivoDub(): Promise<string | null>;
  escolherArquivoAudio(): Promise<string | null>;
  escolherImagem(): Promise<string | null>;
  escolherPastaProjeto(): Promise<string | null>;
  /** escolhe a pasta (qualquer disco) onde as cenas e gravações serão guardadas */
  escolherPastaDasCenas(): Promise<string | null>;
  /** pasta onde as próximas cenas e gravações são guardadas */
  pastaDasCenas(): Promise<PastaDasCenas>;
  /** troca a pasta das cenas; null volta à padrão (Documentos\DUBSIM) */
  definirPastaDasCenas(pasta: string | null): Promise<PastaDasCenas>;
  escolherDestino(nomeSugerido: string, extensao: "mp4" | "wav" | "dub"): Promise<string | null>;

  // Eventos
  aoRelogio(f: (r: Relogio) => void): Promise<Cancelar>;
  aoNivelEntrada(f: (n: NivelEntrada) => void): Promise<Cancelar>;
  aoEstadoGravacao(f: (e: EstadoGravacao) => void): Promise<Cancelar>;
  aoSessao(f: (s: SessionView) => void): Promise<Cancelar>;
  aoProjeto(f: (p: ProjetoAberto) => void): Promise<Cancelar>;
  aoExportacao(f: (p: ProgressoExportacao) => void): Promise<Cancelar>;
  aoDispositivos(f: (d: Dispositivos) => void): Promise<Cancelar>;
  /** aviso do núcleo para mostrar como toast (ex.: a cena não pôde ser guardada) */
  aoAviso(f: (a: AvisoNucleo) => void): Promise<Cancelar>;

  // Sala em andamento (para voltar depois de fechar o app ou cair)
  salaRecente(): Promise<SalaRecente | null>;
  esquecerSalaRecente(): Promise<void>;
  /** fecha o app */
  sairDoApp(): Promise<void>;
  /** janela sem a barra do sistema: minimizar e maximizar/restaurar pelo próprio app */
  minimizarJanela(): Promise<void>;
  alternarMaximizarJanela(): Promise<void>;
  janelaMaximizada(): Promise<boolean>;
  /** avisa quando a janela muda de tamanho (maximizada ou não) */
  aoRedimensionarJanela(f: () => void): Promise<Cancelar>;
}

/** Aviso do núcleo (evento `aviso`). */
export interface AvisoNucleo {
  titulo: string;
  mensagem: string;
  /** "cena": erro ao baixar a cena da sala (a sala mostra num popup) */
  contexto?: string | null;
}

/** Sala da rede em que este PC estava (`SalaRecente` no Rust). */
export interface SalaRecente {
  alvo: string;
  codigo: string;
  nome: string;
  quando_ms: number;
}

/** Nomes dos comandos Tauri. */
export const COMANDOS = {
  importarMp4: "projeto_importar_mp4",
  abrirProjeto: "projeto_abrir",
  salvarProjeto: "projeto_salvar",
  projetosRecentes: "projeto_recentes",
  biblioteca: "biblioteca_listar",
  importarPacote: "pacote_importar",
  exportarPacote: "pacote_exportar",
  removerDaBiblioteca: "biblioteca_remover",
  renomearCena: "biblioteca_renomear",
  definirCapa: "biblioteca_capa",
  importarAudio: "midia_importar_audio",
  firewallLiberado: "lan_firewall_estado",
  baixarCena: "sala_baixar_cena",
  sairSala: "sessao_sair",
  salaRecente: "sala_recente",
  esquecerSalaRecente: "sala_recente_esquecer",
  abrirEntrada: "dispositivo_abrir_entrada",
  indicarCena: "sala_indicar_cena",
  trocarCena: "sala_trocar_cena",
  usarIndicada: "sala_usar_indicada",
  liberarFirewall: "lan_firewall_liberar",
  aplicarEdicao: "editor_aplicar",
  desfazer: "editor_desfazer",
  refazer: "editor_refazer",
  formaDeOnda: "midia_forma_de_onda",
  tocar: "reproducao_tocar",
  pausar: "reproducao_pausar",
  posicionar: "reproducao_posicionar",
  ouvirOriginal: "estudio_ouvir_original",
  ouvirInstrumental: "estudio_ouvir_instrumental",
  pastaDasCenas: "config_pasta_das_cenas",
  definirPastaDasCenas: "config_definir_pasta_das_cenas",
  ouvirTake: "estudio_ouvir_take",
  listarDispositivos: "dispositivos_listar",
  escolherEntrada: "dispositivo_escolher_entrada",
  escolherSaida: "dispositivo_escolher_saida",
  volumeSaida: "dispositivo_volume_saida",
  iniciarSessao: "sessao_iniciar",
  entrarSalaLan: "sessao_lan_entrar",
  infoSalaLan: "sessao_lan_info",
  comandoSessao: "sessao_comando",
  iniciarGravacao: "gravacao_iniciar",
  pararGravacao: "gravacao_parar",
  resultadoCena: "cena_resultado",
  exportarMp4: "exportar_mp4",
  exportarWav: "exportar_wav",
  cancelarExportacao: "exportar_cancelar",
  perfilAtual: "perfil_atual",
  listarPerfis: "perfis_listar",
  criarPerfil: "perfil_criar",
  escolherPerfil: "perfil_escolher",
  renomearPerfil: "perfil_renomear",
  definirFotoPerfil: "perfil_foto",
  prepararFoto: "perfil_foto_preparar",
  lerAparencia: "aparencia_ler",
  salvarAparencia: "aparencia_salvar",
  imagemDeFundo: "aparencia_imagem_fundo",
} as const;

/** Nomes dos eventos Tauri emitidos pelo Rust. */
export const EVENTOS = {
  relogio: "relogio",
  nivelEntrada: "nivel_entrada",
  estadoGravacao: "gravacao_estado",
  sessao: "sessao_atualizada",
  projeto: "projeto_atualizado",
  exportacao: "exportacao_progresso",
  dispositivos: "dispositivos_mudaram",
  aviso: "aviso",
} as const;

function ouvir<T>(evento: string, f: (v: T) => void): Promise<Cancelar> {
  return listen<T>(evento, (e) => f(e.payload)).then((u: UnlistenFn) => u);
}

/** Implementação real, via Tauri. Os argumentos vão em camelCase (o Tauri converte para snake_case). */
export function criarNucleoTauri(
  dialogos: Pick<Nucleo, "escolherArquivoMp4" | "escolherArquivoDub" | "escolherArquivoAudio" | "escolherImagem" | "escolherPastaProjeto" | "escolherPastaDasCenas" | "escolherDestino">,
  converterCaminho: (caminhoAbsoluto: string) => string,
): Nucleo {
  const c = COMANDOS;
  return {
    importarMp4: (caminhoMp4) => invoke(c.importarMp4, { caminhoMp4 }),
    abrirProjeto: (pasta) => invoke(c.abrirProjeto, { pasta }),
    salvarProjeto: () => invoke(c.salvarProjeto),
    projetosRecentes: () => invoke(c.projetosRecentes),
    biblioteca: () => invoke(c.biblioteca),
    importarPacote: (caminhoDub) => invoke(c.importarPacote, { caminhoDub }),
    exportarPacote: (destino, incluirGravacoes) => invoke(c.exportarPacote, { destino, incluirGravacoes }),
    removerDaBiblioteca: (pasta) => invoke(c.removerDaBiblioteca, { pasta }),
    renomearCena: (pasta, nome) => invoke(c.renomearCena, { pasta, nome }),
    definirCapa: (pasta, imagem) => invoke(c.definirCapa, { pasta, imagem }),
    importarAudio: (caminho) => invoke(c.importarAudio, { caminho }),
    firewallLiberado: () => invoke(c.firewallLiberado),
    baixarCena: () => invoke(c.baixarCena),
    sairSala: () => invoke(c.sairSala),
    salaRecente: () => invoke(c.salaRecente),
    esquecerSalaRecente: () => invoke(c.esquecerSalaRecente),
    abrirEntrada: (participante) => invoke(c.abrirEntrada, { participante }),
    sairDoApp: async () => {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().close();
    },
    minimizarJanela: async () => {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().minimize();
    },
    alternarMaximizarJanela: async () => {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().toggleMaximize();
    },
    janelaMaximizada: async () => {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      return getCurrentWindow().isMaximized();
    },
    aoRedimensionarJanela: async (f) => {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      return getCurrentWindow().onResized(() => f());
    },
    indicarCena: (pasta) => invoke(c.indicarCena, { pasta }),
    trocarCena: (pasta) => invoke(c.trocarCena, { pasta }),
    usarIndicada: (cena, versao) => invoke(c.usarIndicada, { cena, versao }),
    liberarFirewall: () => invoke(c.liberarFirewall),
    aplicarEdicao: (edicao) => invoke(c.aplicarEdicao, { edicao }),
    desfazer: () => invoke(c.desfazer),
    refazer: () => invoke(c.refazer),
    formaDeOnda: (fonte, pontos) => invoke(c.formaDeOnda, { fonte, pontos }),
    urlDeMidia: (pasta, arquivo) => converterCaminho(`${pasta}/${arquivo}`),
    tocar: (deMs, ateMs = null, comGravacoes = true) => invoke(c.tocar, { deMs, ateMs, comGravacoes }),
    pausar: () => invoke(c.pausar),
    posicionar: (ms) => invoke(c.posicionar, { ms }),
    ouvirOriginal: (fala) => invoke(c.ouvirOriginal, { fala }),
    ouvirInstrumental: (fala) => invoke(c.ouvirInstrumental, { fala }),
    pastaDasCenas: () => invoke(c.pastaDasCenas),
    definirPastaDasCenas: (pasta) => invoke(c.definirPastaDasCenas, { pasta }),
    ouvirTake: (take) => invoke(c.ouvirTake, { take }),
    listarDispositivos: () => invoke(c.listarDispositivos),
    escolherEntrada: (participante, entradaId) => invoke(c.escolherEntrada, { participante, entradaId }),
    escolherSaida: (saidaId) => invoke(c.escolherSaida, { saidaId }),
    volumeSaida: (volume) => invoke(c.volumeSaida, { volume }),
    iniciarSessao: (modo, jogadores) => invoke(c.iniciarSessao, { modo, jogadores }),
    entrarSalaLan: (codigoOuEndereco, nome, espectador = false) =>
      invoke(c.entrarSalaLan, { codigoOuEndereco, nome, espectador }),
    infoSalaLan: () => invoke(c.infoSalaLan),
    comandoSessao: (participante, comando) => invoke(c.comandoSessao, { participante, comando }),
    iniciarGravacao: (participante, fala, ouvirOriginal = true) =>
      invoke(c.iniciarGravacao, { participante, fala, ouvirOriginal }),
    pararGravacao: (participante) => invoke(c.pararGravacao, { participante }),
    resultadoCena: () => invoke(c.resultadoCena),
    exportarMp4: (destino) => invoke(c.exportarMp4, { destino }),
    exportarWav: (destino) => invoke(c.exportarWav, { destino }),
    cancelarExportacao: () => invoke(c.cancelarExportacao),
    perfilAtual: () => invoke(c.perfilAtual),
    listarPerfis: () => invoke(c.listarPerfis),
    criarPerfil: (nome) => invoke(c.criarPerfil, { nome }),
    escolherPerfil: (id) => invoke(c.escolherPerfil, { id }),
    renomearPerfil: (nome) => invoke(c.renomearPerfil, { nome }),
    definirFotoPerfil: (original, recorte, quartos) => invoke(c.definirFotoPerfil, { original, recorte, quartos }),
    prepararFoto: (caminho) => invoke(c.prepararFoto, { caminho }),
    lerAparencia: () => invoke(c.lerAparencia),
    salvarAparencia: (valor) => invoke(c.salvarAparencia, { valor }),
    imagemDeFundo: (caminho) => invoke(c.imagemDeFundo, { caminho }),
    urlDeArquivo: (caminho) => converterCaminho(caminho),
    ...dialogos,
    aoRelogio: (f) => ouvir(EVENTOS.relogio, f),
    aoNivelEntrada: (f) => ouvir(EVENTOS.nivelEntrada, f),
    aoEstadoGravacao: (f) => ouvir(EVENTOS.estadoGravacao, f),
    aoSessao: (f) => ouvir(EVENTOS.sessao, f),
    aoProjeto: (f) => ouvir(EVENTOS.projeto, f),
    aoExportacao: (f) => ouvir(EVENTOS.exportacao, f),
    aoDispositivos: (f) => ouvir(EVENTOS.dispositivos, f),
    aoAviso: (f) => ouvir(EVENTOS.aviso, f),
  };
}
