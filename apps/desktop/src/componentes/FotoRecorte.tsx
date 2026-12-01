// Recorte da foto do perfil: arrastar para posicionar, zoom (barra ou roda do mouse),
// girar de 90 em 90 graus e recortar no círculo. GIF continua animado (o núcleo recorta
// com o FFmpeg). Confirmar envia o recorte em pixels da imagem já girada.
import { useCallback, useEffect, useState } from "react";
import Cropper, { type Area } from "react-easy-crop";
import { useAcao, useApp } from "../estado/contexto";
import { tr } from "../i18n";
import { avisar } from "../util/notificar";
import { Icone } from "./Icone";
import { Modal } from "./Modal";

interface Props {
  /** imagem original (caminho preparado pelo núcleo ou URL de dados) */
  original: string | null;
  aoFechar: () => void;
  aoSalvar: () => void;
}

export function FotoRecorte({ original, aoFechar, aoSalvar }: Props) {
  const { nucleo } = useApp();
  const { rodar, ocupado } = useAcao();
  const [posicao, setPosicao] = useState({ x: 0, y: 0 });
  const [zoom, setZoom] = useState(1);
  const [quartos, setQuartos] = useState(0);
  const [area, setArea] = useState<Area | null>(null);
  // a imagem preenche a altura (ou a largura) do quadro, mesmo se for pequena
  const [ajuste, setAjuste] = useState<"horizontal-cover" | "vertical-cover">("vertical-cover");
  const aoCompletar = useCallback((_: Area, pixels: Area) => setArea(pixels), []);

  // o recorte mede a área ao montar; a janela entra animada (escala), então mede de novo
  // depois da animação para a imagem ocupar o quadro certo
  useEffect(() => {
    if (!original) return;
    setPosicao({ x: 0, y: 0 });
    setZoom(1);
    setQuartos(0);
    const t = [150, 400].map((ms) => setTimeout(() => window.dispatchEvent(new Event("resize")), ms));
    return () => t.forEach(clearTimeout);
  }, [original]);

  const url = !original ? "" : /^(data:|blob:|https?:)/.test(original) ? original : nucleo.urlDeArquivo(original);

  async function salvar() {
    if (!original) return;
    const recorte = area
      ? { x: Math.round(area.x), y: Math.round(area.y), w: Math.round(area.width), h: Math.round(area.height) }
      : null;
    const p = await rodar(() => nucleo.definirFotoPerfil(original, recorte, quartos), { titulo: tr("Foto não salva") });
    if (!p) return;
    avisar.sucesso(tr("Foto atualizada"), tr("A nova foto já aparece no seu perfil."));
    aoSalvar();
  }

  return (
    <Modal titulo={tr("Ajustar foto")} aberto={!!original} aoFechar={aoFechar} largura="media">
      <div className="recorte">
        <div className="recorte__area">
          {url && (
            <Cropper
              image={url}
              crop={posicao}
              zoom={zoom}
              rotation={quartos * 90}
              aspect={1}
              cropShape="round"
              showGrid={false}
              minZoom={1}
              maxZoom={6}
              zoomSpeed={0.15}
              onCropChange={setPosicao}
              onZoomChange={setZoom}
              onCropComplete={aoCompletar}
              objectFit={ajuste}
              onMediaLoaded={(m) => {
                const quadro = 502 / 320;
                setAjuste(m.naturalWidth / m.naturalHeight >= quadro ? "vertical-cover" : "horizontal-cover");
              }}
            />
          )}
        </div>
        <div className="recorte__controles">
          <button
            type="button"
            className="icone-botao"
            aria-label={tr("Girar para a esquerda")}
            title={tr("Girar para a esquerda")}
            onClick={() => setQuartos((q) => (q + 3) % 4)}
          >
            <Icone nome="girar_esq" />
          </button>
          <label className="recorte__zoom">
            <Icone nome="zoom-menos" tamanho={16} />
            <input
              type="range"
              min={1}
              max={6}
              step={0.01}
              value={zoom}
              aria-label={tr("Zoom da foto")}
              onChange={(e) => setZoom(Number(e.target.value))}
            />
            <Icone nome="zoom-mais" tamanho={16} />
          </label>
          <button
            type="button"
            className="icone-botao"
            aria-label={tr("Girar para a direita")}
            title={tr("Girar para a direita")}
            onClick={() => setQuartos((q) => (q + 1) % 4)}
          >
            <Icone nome="girar_dir" />
          </button>
        </div>
        <p className="texto-suave texto-mini">
          {tr("Arraste para posicionar, use a roda do mouse ou a barra para o zoom. GIFs continuam animados.")}
        </p>
        <div className="linha-botoes linha-botoes--fim">
          <button type="button" className="botao botao--fantasma" onClick={aoFechar}>
            {tr("Cancelar")}
          </button>
          <button type="button" className="botao botao--laranja" onClick={() => void salvar()} disabled={ocupado || !original}>
            <Icone nome="recortar" tamanho={16} /> {ocupado ? tr("Salvando…") : tr("Usar esta foto")}
          </button>
        </div>
      </div>
    </Modal>
  );
}
