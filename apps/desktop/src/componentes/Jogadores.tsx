// Jogadores da sala (01/12/2026): foto + nome (+ coroa de quem hospeda), a pilha de fotos
// do cabeçalho do estúdio (quem terminou × quem ainda dubla) e as regras de apresentação
// derivadas da sessão. Quem dubla = quem tem personagem; quem não tem, assiste.
import { useApp } from "../estado/contexto";
import { tr } from "../i18n";
import type { ParticipantView, SessionView } from "../tipos/sessao";
import { Avatar } from "./Avatar";
import { Icone } from "./Icone";

/** Participantes com ao menos um personagem, em ordem de entrada (o host primeiro). */
export function dubladores(s: SessionView): ParticipantView[] {
  const donos = new Set(Object.values(s.assignments));
  return s.participants.filter((p) => donos.has(p.id));
}

/** Quem só assiste: sem personagem (e os espectadores antigos). */
export function espectadoresDa(s: SessionView): ParticipantView[] {
  const donos = new Set(Object.values(s.assignments));
  return [...s.participants.filter((p) => !donos.has(p.id)), ...(s.spectators ?? [])];
}

/** Foto do jogador: a que veio pela sala ou, para quem é deste PC, a do perfil. */
function useFoto(p: ParticipantView): string | null {
  const { perfil, locais } = useApp();
  if (p.avatar) return p.avatar;
  if (perfil?.avatar && locais[0]?.id === p.id) return perfil.avatar;
  return null;
}

export function FotoJogador({ jogador, className = "jogador__foto" }: { jogador: ParticipantView; className?: string }) {
  const foto = useFoto(jogador);
  return <Avatar nome={jogador.name} foto={foto} className={className} />;
}

interface CartaoProps {
  jogador: ParticipantView;
  anfitriao: boolean;
  /** situação discreta (ponto colorido na foto) e o texto dela para leitores de tela */
  situacao?: { tom: "ok" | "andamento" | "falta" | "fora"; texto: string };
  voce?: boolean;
}

/** Cartão do participante: só a foto, o nome à direita e a coroa de quem hospeda. */
export function CartaoJogador({ jogador, anfitriao, situacao, voce }: CartaoProps) {
  return (
    <li className={`jogador${situacao?.tom === "fora" ? " jogador--fora" : ""}`} title={situacao?.texto}>
      <span className="jogador__foto-caixa">
        <FotoJogador jogador={jogador} />
        {situacao && <span className={`jogador__ponto jogador__ponto--${situacao.tom}`} aria-hidden="true" />}
      </span>
      <span className="jogador__nome">
        {jogador.name}
        {voce && <span className="texto-suave texto-mini"> {tr("(você)")}</span>}
        {situacao && <span className="sr-only">, {situacao.texto}</span>}
      </span>
      {anfitriao && (
        <span className="jogador__coroa" title={tr("Quem hospeda a sala")}>
          <Icone nome="coroa" tamanho={16} />
          <span className="sr-only">{tr("anfitrião")}</span>
        </span>
      )}
    </li>
  );
}

/** Pilha de fotos (uma atrás da outra): cor de quem já terminou e de quem ainda dubla. */
export function PilhaDeDubladores({ sessao }: { sessao: SessionView }) {
  const lista = dubladores(sessao);
  if (lista.length === 0) return null;
  const terminaram = lista.filter((p) => sessao.finished.includes(p.id)).length;
  return (
    <div
      className="pilha"
      role="img"
      aria-label={tr("{feitos} de {total} terminaram de dublar", { feitos: terminaram, total: lista.length })}
    >
      {lista.map((p) => {
        const feito = sessao.finished.includes(p.id);
        const fora = sessao.offline?.includes(p.id);
        return (
          <span
            key={p.id}
            className={`pilha__item ${feito ? "pilha__item--feito" : "pilha__item--dublando"}${fora ? " pilha__item--fora" : ""}`}
            title={`${p.name}: ${fora ? tr("caiu da sala") : feito ? tr("terminou") : tr("dublando")}`}
          >
            <FotoJogador jogador={p} className="pilha__foto" />
          </span>
        );
      })}
    </div>
  );
}
