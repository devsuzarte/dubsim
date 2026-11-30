// Sequências de comandos de sessão enviadas ao núcleo (dubsim-session valida tudo).
// Formato JSON dos comandos: crates/dubsim-session/src/command.rs (`type` em snake_case).
// Aqui só se escolhe QUAL comando enviar a partir do estado recebido; quem aceita ou recusa
// é o host no Rust, e a recusa volta como texto em PT-BR.
import type { ComandoSessao, Nucleo } from "../servicos/nucleo";
import type { JogadorLocal, ModoSessao, Perfil } from "../tipos/estudio";
import type { Projeto } from "../tipos/projeto";
import type { SessionView } from "../tipos/sessao";

export const cmd = {
  iniciarSelecao: (): ComandoSessao => ({ type: "start_character_selection" }),
  pegar: (character: string): ComandoSessao => ({ type: "claim_character", character }),
  liberar: (character: string): ComandoSessao => ({ type: "release_character", character }),
  excluir: (character: string): ComandoSessao => ({ type: "exclude_character", character }),
  incluir: (character: string): ComandoSessao => ({ type: "include_character", character }),
  iniciarGravacao: (): ComandoSessao => ({ type: "start_recording" }),
  terminei: (): ComandoSessao => ({ type: "finish_recording" }),
  encerrarGravacao: (): ComandoSessao => ({ type: "end_recording" }),
  concluirRevisao: (): ComandoSessao => ({ type: "conclude_review" }),
};

const excluidos = new Map<string, Set<string>>();
/** Personagens que esta interface marcou como fora da sessão (por id de sessão). */
export function excluidosDaSessao(sessionId: string): Set<string> {
  let s = excluidos.get(sessionId);
  if (!s) {
    s = new Set();
    excluidos.set(sessionId, s);
  }
  return s;
}

/** Jogadores deste PC para cada modo. J1 usa o perfil atual; J2 entra como convidado. */
export function jogadoresDoModo(modo: ModoSessao, perfil: Perfil | null): JogadorLocal[] {
  const j1: JogadorLocal = { id: perfil?.id ?? "jogador-1", nome: perfil?.nome ?? "Jogador 1" };
  if (modo === "mesmo_pc") return [j1, { id: "jogador-2", nome: "Jogador 2" }];
  return [j1];
}

/** Abre a seleção de personagens quando a sessão ainda está no lobby (comando do host). */
export async function abrirSelecao(nucleo: Nucleo, s: SessionView): Promise<SessionView> {
  if (s.state !== "lobby") return s;
  return nucleo.comandoSessao(s.host, cmd.iniciarSelecao());
}

/**
 * Começa a gravação (host). Personagem sem dono fica com a voz original (design da Sala):
 * para isso o host o marca como fora da sessão antes de `start_recording`.
 * `excluidosPorMim` guarda os que esta tela marcou, para poder incluí-los de volta.
 */
export async function comecarGravacao(
  nucleo: Nucleo,
  s: SessionView,
  projeto: Projeto,
  excluidosPorMim: Set<string>,
): Promise<SessionView> {
  let atual = await abrirSelecao(nucleo, s);
  if (atual.state !== "character_selection") return atual;
  for (const c of projeto.characters) {
    if (atual.assignments[c.id] || excluidosPorMim.has(c.id)) continue;
    atual = await nucleo.comandoSessao(atual.host, cmd.excluir(c.id));
    excluidosPorMim.add(c.id);
  }
  return nucleo.comandoSessao(atual.host, cmd.iniciarGravacao());
}

/** Pega um personagem para `participante`, incluindo-o de volta se esta tela o excluiu. */
/**
 * Dublar sozinho: o jogador fica com todos os personagens (o mesmo microfone grava tudo)
 * e a gravação já começa — não há escolha de personagem nem sala.
 */
export async function prepararSozinho(nucleo: Nucleo, s: SessionView, projeto: Projeto, jogador: string): Promise<SessionView> {
  let atual = await abrirSelecao(nucleo, s);
  if (atual.state !== "character_selection") return atual;
  for (const c of projeto.characters) {
    if (atual.assignments[c.id] === jogador) continue;
    atual = await nucleo.comandoSessao(jogador, cmd.pegar(c.id));
  }
  if (projeto.characters.length === 0) return atual;
  return nucleo.comandoSessao(atual.host, cmd.iniciarGravacao());
}

export async function pegarPersonagem(
  nucleo: Nucleo,
  s: SessionView,
  participante: string,
  personagem: string,
  excluidosPorMim: Set<string>,
): Promise<SessionView> {
  let atual = await abrirSelecao(nucleo, s);
  if (excluidosPorMim.has(personagem)) {
    atual = await nucleo.comandoSessao(atual.host, cmd.incluir(personagem));
    excluidosPorMim.delete(personagem);
  }
  const dono = atual.assignments[personagem];
  if (dono && dono !== participante) atual = await nucleo.comandoSessao(dono, cmd.liberar(personagem));
  return nucleo.comandoSessao(participante, cmd.pegar(personagem));
}

/**
 * Conclui a cena: o host encerra a gravação e conclui a revisão; um convidado da LAN só avisa
 * que terminou. Devolve a sessão como ficou.
 */
export async function concluirCena(nucleo: Nucleo, s: SessionView, locais: JogadorLocal[]): Promise<SessionView> {
  const souHost = locais.some((j) => j.id === s.host);
  let atual = s;
  if (!souHost) {
    if (atual.state === "recording") atual = await nucleo.comandoSessao(locais[0]!.id, cmd.terminei());
    return atual;
  }
  if (atual.state === "recording") atual = await nucleo.comandoSessao(atual.host, cmd.encerrarGravacao());
  if (atual.state === "review") atual = await nucleo.comandoSessao(atual.host, cmd.concluirRevisao());
  return atual;
}

/** Identifica este PC entre os participantes após entrar numa sala LAN. */
export function participanteLocalLan(s: SessionView, perfil: Perfil | null, nome: string): JogadorLocal | null {
  const porId = perfil ? s.participants.find((p) => p.id === perfil.id) : undefined;
  const p = porId ?? [...s.participants].reverse().find((x) => x.name === nome);
  return p ? { id: p.id, nome: p.name } : null;
}
