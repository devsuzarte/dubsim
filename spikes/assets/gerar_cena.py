#!/usr/bin/env python3
"""Gera a cena de teste própria das validações da Fase 0 (V1, V2, V4, V8).

Saída em spikes/assets/out/cena-teste/ (ignorado pelo git):
  video.mp4   H.264 1920x1080, 30 quadros/s, 180 s, sem áudio, com o número do
              quadro e o tempo desenhados e um quadro branco nos instantes de clique
  me.wav      PCM 16 bits, 48 kHz, estéreo: tom de 220 Hz + ruído suave + cliques
  scene.json  roteiro no formato de `dubsim-domain::Script` (ADR-0011 §5) com campos
              extras de teste (`video`, `audio`, `sincronia`)
  takes/      dois takes mono de teste e `takes.json` (entrada da V4)

Só usa a biblioteca padrão do Python e o ffmpeg. Equivalente para Windows:
gerar_cena.ps1 (mesmos parâmetros e mesmos filtros).

Uso:  python3 gerar_cena.py [--ffmpeg CAMINHO] [--encoder auto|libx264|h264_mf|...]
                            [--duracao 180] [--saida DIR]
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

FPS = 30
LARGURA, ALTURA = 1920, 1080
TAXA = 48_000
# Cliques de sincronia: a cada 10 s a partir de 5 s (sempre em início de quadro).
PRIMEIRO_CLIQUE_S = 5
INTERVALO_CLIQUE_S = 10
CLIQUE_DURACAO_S = 0.010
GOP = 60  # 2 s entre quadros-chave

FONTES_CANDIDATAS = [
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
    "/Library/Fonts/Courier New.ttf",
    "C:/Windows/Fonts/consola.ttf",
    "C:/Windows/Fonts/arial.ttf",
]


def cliques_s(duracao: int) -> list[int]:
    return list(range(PRIMEIRO_CLIQUE_S, duracao, INTERVALO_CLIQUE_S))


def executar(cmd: list[str], cwd: Path | None = None) -> str:
    print("$ " + " ".join(cmd), flush=True)
    r = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True)
    if r.returncode != 0:
        sys.stderr.write(r.stderr[-4000:])
        raise SystemExit(f"ffmpeg falhou (código {r.returncode})")
    return r.stdout


def escolher_encoder(ffmpeg: str, pedido: str) -> str:
    saida = executar([ffmpeg, "-hide_banner", "-encoders"])
    disponiveis = {ln.split()[1] for ln in saida.splitlines() if ln.startswith(" V")}
    if pedido != "auto":
        if pedido not in disponiveis:
            raise SystemExit(f"Encoder {pedido} não existe neste ffmpeg.")
        return pedido
    for e in ("libx264", "h264_mf", "h264_nvenc", "h264_qsv", "h264_amf"):
        if e in disponiveis:
            return e
    raise SystemExit(
        "Nenhum encoder H.264 encontrado. No Windows, um build LGPL não tem libx264: "
        "use h264_mf (Media Foundation) ou um build GPL só para gerar a cena de teste."
    )


def args_encoder(enc: str) -> list[str]:
    comum = ["-g", str(GOP), "-r", str(FPS)]
    if enc == "libx264":
        return ["-c:v", "libx264", "-preset", "veryfast", "-crf", "20",
                "-profile:v", "high", "-pix_fmt", "yuv420p", *comum]
    if enc == "h264_mf":
        # Documentação FFmpeg §9.26: nv12 é a escolha mais segura; taxa por -b:v.
        return ["-c:v", "h264_mf", "-pix_fmt", "nv12", "-b:v", "8M", *comum]
    return ["-c:v", enc, "-pix_fmt", "yuv420p", "-b:v", "8M", *comum]


def tem_filtro(ffmpeg: str, nome: str) -> bool:
    saida = executar([ffmpeg, "-hide_banner", "-filters"])
    return any(len(ln.split()) > 1 and ln.split()[1] == nome for ln in saida.splitlines())


def filtro_video(duracao: int, com_texto: bool) -> str:
    quadros_clique = "+".join(f"eq(n\\,{s * FPS})" for s in cliques_s(duracao))
    partes = [f"testsrc2=size={LARGURA}x{ALTURA}:rate={FPS}:duration={duracao}"]
    if com_texto:
        # A fonte é copiada para a pasta de trabalho como fonte.ttf: evita escapar
        # o "C:" de caminhos do Windows dentro do filtro.
        partes.append(
            "drawbox=x=0:y=0:w=iw:h=300:color=black@0.85:t=fill,"
            "drawtext=fontfile=fonte.ttf:fontsize=150:fontcolor=white:x=40:y=20:"
            "text='Q %{eif\\:n\\:d\\:6}',"
            "drawtext=fontfile=fonte.ttf:fontsize=90:fontcolor=yellow:x=40:y=190:"
            "text='T %{eif\\:n*1000/30\\:d\\:7} ms'"
        )
    partes.append(f"drawbox=x=1400:y=0:w=520:h=300:color=white:t=fill:enable='{quadros_clique}'")
    return ",".join(partes)


def expr_audio(duracao: int) -> str:
    cliques = "+".join(
        f"between(t\\,{s}\\,{s + CLIQUE_DURACAO_S})" for s in cliques_s(duracao)
    )
    # Tom 220 Hz (-28 dBFS) + ruído branco suave (-40 dBFS) + clique de 1 kHz (-6 dBFS).
    return (
        f"0.04*sin(2*PI*220*t)+0.01*(2*random(0)-1)"
        f"+0.5*sin(2*PI*1000*t)*({cliques})"
    )


def gerar_take(ffmpeg: str, destino: Path, freq: int, dur: float) -> None:
    # "Voz" sintética: tom com vibrato e envelope, mono 48 kHz PCM 16 bits.
    expr = (
        f"0.3*sin(2*PI*{freq}*t+3*sin(2*PI*5*t))*min(1\\,t*10)*min(1\\,({dur}-t)*10)"
    )
    executar([ffmpeg, "-hide_banner", "-y", "-f", "lavfi",
              "-i", f"aevalsrc={expr}:s={TAXA}:d={dur}:c=mono",
              "-c:a", "pcm_s16le", str(destino)])


def main() -> None:
    raiz = Path(__file__).resolve().parent
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--ffmpeg", default=shutil.which("ffmpeg") or "ffmpeg")
    ap.add_argument("--encoder", default="auto")
    ap.add_argument("--duracao", type=int, default=180, help="segundos (padrão 180)")
    ap.add_argument("--saida", default=str(raiz / "out" / "cena-teste"))
    a = ap.parse_args()

    saida = Path(a.saida)
    (saida / "takes").mkdir(parents=True, exist_ok=True)
    enc = escolher_encoder(a.ffmpeg, a.encoder)
    print(f"Encoder H.264: {enc}")

    com_texto = tem_filtro(a.ffmpeg, "drawtext")
    if com_texto:
        fonte = next((f for f in FONTES_CANDIDATAS if Path(f).exists()), None)
        if fonte is None:
            com_texto = False
        else:
            shutil.copyfile(fonte, saida / "fonte.ttf")
    if not com_texto:
        print("AVISO: sem drawtext ou sem fonte; o vídeo sai sem número do quadro.")

    executar([a.ffmpeg, "-hide_banner", "-y", "-f", "lavfi",
              "-i", filtro_video(a.duracao, com_texto),
              "-frames:v", str(a.duracao * FPS), "-an", *args_encoder(enc),
              "-movflags", "+faststart", "video.mp4"], cwd=saida)
    (saida / "fonte.ttf").unlink(missing_ok=True)

    expr = expr_audio(a.duracao)
    executar([a.ffmpeg, "-hide_banner", "-y", "-f", "lavfi",
              "-i", f"aevalsrc={expr}|{expr}:s={TAXA}:d={a.duracao}",
              "-c:a", "pcm_s16le", "me.wav"], cwd=saida)

    falas = [
        ("f1", "capita", 12_000, 14_500, "Não temos tempo. Liguem os motores!"),
        ("f2", "piloto", 16_000, 17_500, "Sim, senhora."),
        ("f3", "capita", 40_000, 43_000, "Rumo ao norte, velocidade máxima."),
        ("f4", "piloto", 90_000, 92_000, "Segurem-se!"),
        ("f5", "capita", 150_000, 153_000, "Chegamos. Desliguem tudo."),
    ]
    falas = [f for f in falas if f[3] <= a.duracao * 1000]
    cena = {
        "scene": "cena-teste-fase0",
        "version": "1",
        "duration_ms": a.duracao * 1000,
        "characters": [{"id": "capita", "name": "Capitã"}, {"id": "piloto", "name": "Piloto"}],
        "lines": [
            {"id": i, "character": c, "start_ms": s, "end_ms": e, "text": t}
            for (i, c, s, e, t) in falas
        ],
        # Campos extras só da cena de teste (ignorados por dubsim-domain::Script).
        "video": {"arquivo": "video.mp4", "codec": "h264", "encoder": enc,
                  "largura": LARGURA, "altura": ALTURA, "fps": FPS,
                  "quadros": a.duracao * FPS, "gop": GOP},
        "audio": {"me": "me.wav", "taxa_hz": TAXA, "canais": 2, "formato": "pcm_s16le"},
        "sincronia": {
            "descricao": "clique de 1 kHz de 10 ms no me.wav e quadro com caixa branca no vídeo",
            "cliques_ms": [s * 1000 for s in cliques_s(a.duracao)],
            "quadros": [s * FPS for s in cliques_s(a.duracao)],
        },
    }
    (saida / "scene.json").write_text(json.dumps(cena, ensure_ascii=False, indent=2), encoding="utf-8")

    takes = []
    for n, (fid, _c, s, e, _t) in enumerate(falas[:2], start=1):
        nome = f"take-{n:02d}.wav"
        gerar_take(a.ffmpeg, saida / "takes" / nome, 300 + 120 * n, (e - s) / 1000)
        takes.append({"arquivo": nome, "fala": fid, "inicio_ms": s, "ganho_db": 0.0})
    (saida / "takes" / "takes.json").write_text(
        json.dumps({"takes": takes}, ensure_ascii=False, indent=2), encoding="utf-8")

    print(f"\nCena de teste gerada em {saida}")


if __name__ == "__main__":
    main()
