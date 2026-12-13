// Escolhe a implementação do núcleo: Tauri (app desktop) ou simulada (navegador e testes).
import { convertFileSrc } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { criarNucleoTauri, type Nucleo } from "./nucleo";
import { criarNucleoSimulado } from "./nucleoSimulado";

export interface InstanciaNucleo {
  nucleo: Nucleo;
  /** true fora do Tauri: os dados são de demonstração, não vêm do núcleo Rust */
  simulado: boolean;
}

/** Roda dentro da janela do Tauri? */
export function dentroDoTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function caminhoUnico(r: string | string[] | null): string | null {
  if (r === null) return null;
  return Array.isArray(r) ? (r[0] ?? null) : r;
}

/** Diálogos do sistema via @tauri-apps/plugin-dialog. */
const dialogosTauri: Pick<Nucleo, "escolherArquivoMp4" | "escolherArquivoDub" | "escolherArquivoAudio" | "escolherImagem" | "escolherPastaProjeto" | "escolherPastaDasCenas" | "escolherDestino"> = {
  async escolherArquivoMp4() {
    const r = await open({
      title: "Escolha o vídeo MP4",
      multiple: false,
      directory: false,
      filters: [{ name: "Vídeo MP4", extensions: ["mp4"] }],
    });
    return caminhoUnico(r);
  },
  async escolherArquivoDub() {
    const r = await open({
      title: "Abrir pacote de dublagem",
      multiple: false,
      directory: false,
      filters: [{ name: "Pacote de dublagem", extensions: ["dub"] }],
    });
    return caminhoUnico(r);
  },
  async escolherArquivoAudio() {
    const r = await open({
      title: "Escolha o áudio (instrumental, música, efeito)",
      multiple: false,
      directory: false,
      filters: [
        { name: "Áudio", extensions: ["mp3", "wav", "ogg", "flac", "m4a", "aac", "opus", "wma", "mp4", "mkv", "webm"] },
      ],
    });
    return caminhoUnico(r);
  },
  async escolherImagem() {
    const r = await open({
      title: "Escolha a foto do perfil (até 4 MB)",
      multiple: false,
      directory: false,
      filters: [{ name: "Imagem ou GIF", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }],
    });
    return caminhoUnico(r);
  },
  async escolherPastaProjeto() {
    const r = await open({ title: "Escolha a pasta do projeto", multiple: false, directory: true });
    return caminhoUnico(r);
  },
  async escolherPastaDasCenas() {
    const r = await open({ title: "Onde guardar as cenas e gravações", multiple: false, directory: true });
    return caminhoUnico(r);
  },
  async escolherDestino(nomeSugerido, extensao) {
    const nome = extensao === "mp4" ? "Vídeo MP4" : extensao === "dub" ? "Pacote de dublagem" : "Áudio WAV";
    return save({
      title: "Salvar como",
      defaultPath: `${nomeSugerido}.${extensao}`,
      filters: [{ name: nome, extensions: [extensao] }],
    });
  },
};

export function criarInstancia(): InstanciaNucleo {
  if (dentroDoTauri()) {
    return { nucleo: criarNucleoTauri(dialogosTauri, (c) => convertFileSrc(c)), simulado: false };
  }
  return { nucleo: criarNucleoSimulado(), simulado: true };
}
