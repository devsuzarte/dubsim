# Cena de teste das validações (assets)

Gera uma cena própria, sem material de terceiros, usada pela V1, V4 e V8 (e o clique de sincronia serve de referência visual para a V2).

## O que é gerado (em `spikes/assets/out/cena-teste/`, ignorado pelo git)

| Arquivo | Conteúdo |
|---|---|
| `video.mp4` | H.264 1920x1080, 30 quadros/s, 180 s (5400 quadros), sem áudio, GOP de 60 quadros, `+faststart`. Mostra no alto o número do quadro (`Q 000150`) e o tempo (`T 0005000 ms`). Nos quadros de clique aparece uma caixa branca no canto superior direito. |
| `me.wav` | PCM 16 bits, 48 kHz, estéreo, 180 s: tom de 220 Hz (−28 dBFS), ruído suave (−40 dBFS) e clique de 1 kHz de 10 ms (−6 dBFS). |
| `scene.json` | Roteiro no formato de `dubsim-domain::Script` (`scene`, `version`, `duration_ms`, `characters`, `lines`), pacote do ADR-0011 §5, com campos extras de teste: `video`, `audio` e `sincronia`. |
| `takes/take-01.wav`, `take-02.wav`, `takes.json` | "Vozes" sintéticas mono de 48 kHz nas falas f1 e f2, entrada da V4. |

Cliques de sincronia: a cada 10 s a partir de 5 s (5 000, 15 000, …, 175 000 ms), sempre no início de um quadro (quadros 150, 450, …, 5250). A lista está em `scene.json` → `sincronia`.

## Pré-requisitos no Windows

- Um `ffmpeg.exe` com **algum** codificador H.264. O script escolhe sozinho, nesta ordem: `libx264`, `h264_mf`, `h264_nvenc`, `h264_qsv`, `h264_amf`.
- Atenção: o build **LGPL** do FFmpeg (o mesmo da V4) **não tem `libx264`** (o README do BtbN/FFmpeg-Builds diz que a variante lgpl não tem as bibliotecas só-GPL, "most prominently libx264 and libx265"). Alternativa válida: `h264_mf`, o codificador H.264 do Media Foundation do Windows (documentação do FFmpeg, seção 9.26 "MediaFoundation"; aceita `nv12` ou `yuv420p`, `nv12` é a escolha mais segura).
- Se o seu build LGPL não listar `h264_mf` **[A verificar]**, use para gerar a cena um build GPL do mesmo site (`ffmpeg-master-latest-win64-gpl.zip`): a cena de teste não é distribuída, então a licença GPL não importa aqui. No produto continua valendo só o LGPL (V4).
- O número do quadro depende do filtro `drawtext` (FreeType). Se o build não tiver, o script avisa e gera o vídeo sem texto; as medições da V1 continuam válidas (usam `mediaTime`), só a conferência visual fica sem número. Presença do `drawtext` no build LGPL do BtbN: **[A verificar]**.

## Passos (Windows, PowerShell)

1. Baixe e descompacte o FFmpeg (veja o README da V4, por exemplo em `C:\ffmpeg`).
2. Confira o codificador: `C:\ffmpeg\bin\ffmpeg.exe -hide_banner -encoders | findstr /i "264"`
3. Na pasta do repositório: `cd C:\dev\dubsim\spikes\assets`
4. Rode: `powershell -ExecutionPolicy Bypass -File .\gerar_cena.ps1 -Ffmpeg C:\ffmpeg\bin\ffmpeg.exe`
   (opcional: `-Encoder h264_mf` para forçar o codificador)
5. Leva de 1 a 5 minutos. No fim aparece `Cena de teste gerada em ...\out\cena-teste`.

No Linux/macOS (ou Windows com Python 3): `python3 gerar_cena.py [--ffmpeg CAMINHO] [--encoder libx264]`.

## O que colar de volta na conversa

- A linha `Encoder H.264: ...` e o fim da saída do script.
- A saída de `C:\ffmpeg\bin\ffprobe.exe -v error -show_entries stream=codec_name,profile,width,height,r_frame_rate,nb_frames,duration -of compact out\cena-teste\video.mp4`

## Verificado no Linux (container do assistente)

`python3 gerar_cena.py` com o FFmpeg 6.1.1 do Ubuntu (build GPL, `libx264`): `video.mp4` h264 High 1920x1080, 30/1, 5400 quadros, 180,000000 s (≈176 MB); `me.wav` 48 kHz estéreo 180,000 s; quadro 150 conferido visualmente (número e caixa branca). Tempo: ~1 min.

O `gerar_cena.ps1` **não foi executado** no container (sem PowerShell disponível) **[A verificar no primeiro uso]**: ele usa os mesmos filtros do `.py` e grava o JSON em UTF-8 sem BOM.

## Fontes

- BtbN/FFmpeg-Builds (variantes gpl/lgpl): https://github.com/BtbN/FFmpeg-Builds
- FFmpeg — Codecs, seção MediaFoundation (`h264_mf`): https://ffmpeg.org/ffmpeg-codecs.html
