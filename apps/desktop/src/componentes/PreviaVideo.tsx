// Vídeo mudo que acompanha o relógio do núcleo (o áudio sai do motor Rust).
// Prioridade do vídeo (RNF-EXP-08): enquanto toca, o <video> anda sozinho e só é corrigido
// de leve — `playbackRate` até ±4 % para diferenças pequenas e salto (`currentTime`) apenas
// acima de 250 ms. Saltar a cada diferença de um quadro, como antes, travava a imagem.
import { useRef, useState, type ReactNode } from "react";
import { useNucleo } from "../estado/contexto";
import { useQuadroDoRelogio } from "../estado/relogio";
import type { ProjetoAberto } from "../tipos/projeto";
import { tr } from "../i18n";

interface Props {
  projeto: ProjetoAberto | null;
  rotuloVazio?: string;
  className?: string;
  children?: ReactNode;
}

const SALTO_S = 0.25;
const CORRECAO_A_CADA_MS = 200;

export function PreviaVideo({ projeto, rotuloVazio = "Sem vídeo", className, children }: Props) {
  const nucleo = useNucleo();
  const ref = useRef<HTMLVideoElement | null>(null);
  const ultimaCorrecao = useRef(0);
  const [falhou, setFalhou] = useState(false);
  const video = projeto?.projeto.video ?? null;
  const url = projeto && video ? nucleo.urlDeMidia(projeto.pasta, video.file) : "";

  useQuadroDoRelogio(nucleo, (posicaoMs, tocando) => {
    const el = ref.current;
    if (!el || !url || falhou || el.readyState < 1) return;
    const alvo = posicaoMs / 1000;
    const diferenca = alvo - el.currentTime;
    if (tocando) {
      if (el.paused) {
        el.currentTime = alvo;
        void el.play?.()?.catch(() => undefined);
        return;
      }
      const agora = performance.now();
      if (agora - ultimaCorrecao.current < CORRECAO_A_CADA_MS) return;
      ultimaCorrecao.current = agora;
      if (Math.abs(diferenca) > SALTO_S) {
        el.currentTime = alvo;
        el.playbackRate = 1;
      } else {
        el.playbackRate = Math.max(0.96, Math.min(1.04, 1 + diferenca * 0.5));
      }
    } else {
      if (!el.paused) el.pause?.();
      el.playbackRate = 1;
      if (Math.abs(diferenca) > 0.02) el.currentTime = alvo;
    }
  });

  const semVideo = !url || falhou;
  return (
    <div className={`video ${className ?? ""}`}>
      {!semVideo && (
        <video
          ref={ref}
          className="video__elemento"
          src={url}
          muted
          playsInline
          preload="auto"
          disablePictureInPicture
          onError={() => setFalhou(true)}
          aria-label={tr("Vídeo da cena {nome}", { nome: projeto?.projeto.name ?? "" })}
        />
      )}
      {semVideo && (
        <div className="video__vazio" aria-hidden="true">
          {falhou ? tr("Não foi possível carregar o vídeo") : rotuloVazio}
        </div>
      )}
      {children}
    </div>
  );
}
