// Tipos de reprodução, dispositivos, gravação, resultado, perfis e exportação trocados com o
// núcleo Rust (src-tauri). CONTRATO: docs/dev/contratos-mvp.md. Campos em snake_case.
import type { Ms, NotaTake, Take } from "./projeto";

export interface Relogio {
  posicao_ms: Ms;
  tocando: boolean;
}

export interface Dispositivo {
  id: string;
  nome: string;
  padrao: boolean;
}

export interface Dispositivos {
  entradas: Dispositivo[];
  saidas: Dispositivo[];
}

export interface NivelEntrada {
  participante: string;
  /** nível RMS recente em dBFS (-90 a 0) */
  rms_db: number;
  pico_db: number;
}

/** "cancelada": parada no pré-roll, antes de o microfone começar a gravar. */
export type FaseGravacao = "contagem" | "gravando" | "concluida" | "cancelada" | "erro";

export interface EstadoGravacao {
  participante: string;
  fala: string;
  fase: FaseGravacao;
  /** segundos restantes na contagem (3, 2, 1) */
  contagem: number | null;
  mensagem: string | null;
}

export interface TakeGravado {
  take: Take;
  nota: NotaTake;
}

export type ModoSessao = "sozinho" | "mesmo_pc" | "lan_host";

export interface JogadorLocal {
  id: string;
  nome: string;
}

export interface InfoSalaLan {
  codigo: string;
  /** endereço mais provável deste PC na rede */
  endereco: string;
  /** todos os endereços que os amigos podem tentar */
  enderecos: string[];
  porta: number;
  /** id deste PC na sala (os perfis são locais: dois PCs podem ter o mesmo id de perfil) */
  eu?: string | null;
}

export interface ResultadoFala {
  fala: string;
  personagem: string;
  participante: string | null;
  take: string | null;
  nota: NotaTake | null;
}

export interface Desafio {
  id: string;
  nome: string;
  concluido: boolean;
}

export interface ResultadoCena {
  /** 0 a 100 (RF-SCO-03) */
  nota: number;
  /** "S", "A", "B", "C" ou "D" */
  classificacao: string;
  /** média de cada componente nos takes ativos */
  componentes: Record<string, number>;
  falas: ResultadoFala[];
  xp_ganho: number;
  desafios: Desafio[];
  regras_versao: number;
}

export interface ResultadoResumo {
  projeto: string;
  nota: number;
  classificacao: string;
  em_ms: number;
}

export interface Perfil {
  id: string;
  nome: string;
  /** Foto (imagem ou GIF até 4 MB), caminho absoluto no PC; null = iniciais. */
  avatar: string | null;
  /** imagem original da foto (para ajustar o recorte de novo) */
  avatar_original: string | null;
  nivel: number;
  xp: number;
  xp_nivel_atual: number;
  xp_proximo_nivel: number;
  medalhas: string[];
  historico: ResultadoResumo[];
}

export type FaseExportacao = "mixando" | "codificando" | "concluida" | "cancelada" | "erro";

export interface ProgressoExportacao {
  fase: FaseExportacao;
  /** 0 a 1 */
  fracao: number;
  destino: string;
  mensagem: string | null;
}
