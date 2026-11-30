// Vídeo mudo escravizado ao relógio do núcleo (evento `relogio`, contrato §4).
// O áudio sai do motor Rust; aqui o <video> só acompanha:
// - diferença maior que 1 quadro: corrige `currentTime`;
// - diferença pequena tocando: ajusta `playbackRate` em até ±5 % para alcançar sem salto.
import { useRef, useState, type ReactNode } from "react";
import { useEventoNucleo, useNucleo } from "../estado/contexto";
import type { ProjetoAberto } from "../tipos/projeto";
import type { Relogio } from "../tipos/estudio";
import { quadroS } from "../util/formato";

interface Props {
  projeto: ProjetoAberto | null;
  rotuloVazio?: string;
  className?: string;
  children?: ReactNode;
}

export function PreviaVideo({ projeto, rotuloVazio = "Sem vídeo", className, children }: Props) {
  const nucleo = useNucleo();
  const ref = useRef<HTMLVideoElement | null>(null);
  const [falhou, setFalhou] = useState(false);
  const video = projeto?.projeto.video ?? null;
  const url = projeto && video ? nucleo.urlDeMidia(projeto.pasta, video.file) : "";
  const quadro = quadroS(video);

  useEventoNucleo<Relogio>(
    (n, f) => n.aoRelogio(f),
    (r) => {
      const el = ref.current;
      if (!el || !url || falhou) return;
      const alvo = r.posicao_ms / 1000;
      const diferenca = alvo - el.currentTime;
      if (r.tocando) {
        if (el.paused) void el.play?.()?.catch(() => undefined);
        if (Math.abs(diferenca) > quadro) {
          el.currentTime = alvo;
          el.playbackRate = 1;
        } else {
          // diferença menor que 1 quadro: acelera ou freia de leve
          el.playbackRate = Math.max(0.95, Math.min(1.05, 1 + diferenca * 2));
        }
      } else {
        if (!el.paused) el.pause?.();
        el.playbackRate = 1;
        if (Math.abs(diferenca) > quadro / 2) el.currentTime = alvo;
      }
    },
  );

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
          aria-label={`Vídeo da cena ${projeto?.projeto.name ?? ""}`}
        />
      )}
      {semVideo && (
        <div className="video__vazio" aria-hidden="true">
          {falhou ? "Não foi possível carregar o vídeo" : rotuloVazio}
        </div>
      )}
      {children}
    </div>
  );
}
