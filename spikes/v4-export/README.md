# V4 — Exportação MP4 com FFmpeg LGPL

## Objetivo

Provar o caminho de exportação do ADR-0011 §6: o Rust mixa o M&E com os takes num WAV e chama o FFmpeg **LGPL** como processo externo (no app, *sidecar* do Tauri) para gerar um MP4 que **copia o vídeo da cena sem recodificar** (`-c:v copy`) e codifica só o áudio em AAC. Tarefa 6.4; RF-PRJ-06.

## Critério (ADR-0006, C5)

- MP4 toca no aplicativo de mídia padrão do Windows 10 e do Windows 11 (manual).
- Duração igual à da cena com diferença ≤ 1 quadro; 1 faixa de vídeo (o mesmo codec da fonte) e 1 de áudio AAC (automático, via ffprobe).
- Origem e licença do build do FFmpeg documentadas (o protótipo lê `ffmpeg -version` e acusa `--enable-gpl` / `--enable-nonfree`).

## Como funciona

1. Lê `scene.json`, `me.wav` e `takes.json` (`arquivo`, `inicio_ms`, `ganho_db`). Mixa em float, com duração exatamente igual a `duration_ms`, e conta amostras limitadas.
2. Roda: `ffmpeg -i video.mp4 -i mix.wav -map 0:v:0 -map 1:a:0 -c:v copy -c:a aac -b:a 192k -movflags +faststart -progress pipe:1 ...` e mostra o progresso.
3. Escreve primeiro em `<destino>.parcial` e só renomeia no fim; `--cancelar-apos-ms N` simula o botão Cancelar e confere que nada fica no destino (cenário "Cancelar exportação" de RF-PRJ-06).
4. Confere com `ffprobe` as faixas e as durações (arquivo, vídeo, áudio) e compara o MD5 dos pacotes de vídeo da fonte e da saída (igual = copiado sem recodificar).

## FFmpeg LGPL para Windows (origem)

- **Fonte recomendada:** BtbN/FFmpeg-Builds, release "latest" (auto-build de 26/10/2026). Arquivos LGPL para Windows x64: `ffmpeg-master-latest-win64-lgpl.zip`, `ffmpeg-n9.0-latest-win64-lgpl-9.0.zip`, `ffmpeg-n8.1-latest-win64-lgpl-8.1.zip` e as variantes `-lgpl-shared` (com DLLs). O README do projeto define a variante `lgpl` como "Lacking libraries that are GPL-only. Most prominently libx264 and libx265" e diz que os builds Windows miram Windows 7 ou superior com UCRT.
- Para a validação use uma versão fixa (por exemplo `ffmpeg-n8.1-latest-win64-lgpl-8.1.zip`) e anote o nome exato do zip.
- **AAC nativo no LGPL:** o codificador `aac` é o "default AAC encoder, natively implemented into FFmpeg" (documentação de codecs). Ele não aparece na lista de partes GPL do `LICENSE.md` do FFmpeg, enquanto o `libfdk_aac` é o que exige `--enable-nonfree` (não redistribuível). A marcação "experimental" do codificador nativo foi removida em dezembro de 2015. Conclusão: o AAC nativo está disponível num build LGPL; o protótipo confirma no seu build (linha "Codificador AAC nativo presente").
- **Obrigações da LGPL ao distribuir** (resumo do checklist do FFmpeg): compilar sem `--enable-gpl` e sem `--enable-nonfree`, distribuir o código-fonte correspondente, documentar como foi compilado, dar crédito ao FFmpeg e não proibir engenharia reversa na EULA. O checklist fala em ligação dinâmica (DLLs); usar o FFmpeg como executável separado (sidecar) é outro modo de uso — a aplicação exata dessas obrigações ao sidecar **[A verificar com revisão jurídica]**. Patentes de H.264/AAC para distribuição comercial seguem **[A verificar]** (ADR-0011 §6).

## Sidecar no Tauri (para o produto)

- Arquivo em `apps/desktop/src-tauri/binaries/ffmpeg-x86_64-pc-windows-msvc.exe` e, em `tauri.conf.json`, `"bundle": { "externalBin": ["binaries/ffmpeg"] }`. O nome é o do `externalBin` + `-` + target triple (`rustc --print host-tuple`); a documentação do Tauri mostra exemplos Linux/macOS e um script que acrescenta `.exe` no Windows, por isso o `.exe` final segue o mesmo padrão **[A verificar no primeiro build Windows]**.
- No Rust: `app.shell().sidecar("ffmpeg")` do `tauri_plugin_shell`, com a permissão `shell:allow-spawn` (ou `shell:allow-execute`) e `"sidecar": true` em `capabilities`.
- O `ffprobe` só é usado aqui para conferir; no produto a conferência pode ser dispensada ou feita pelo próprio ffmpeg, o que reduz o instalador (C10) **[Avaliação]**.

## Pré-requisitos no Windows

- Rust e C++ Build Tools (README da raiz).
- Cena de teste gerada (`spikes\assets`).
- FFmpeg LGPL do BtbN descompactado, por exemplo em `C:\ffmpeg-lgpl` (com `bin\ffmpeg.exe` e `bin\ffprobe.exe`).

## Passos (PowerShell, em `C:\dev\dubsim\spikes\v4-export`)

1. `C:\ffmpeg-lgpl\bin\ffmpeg.exe -hide_banner -version` — confira que a linha `configuration:` não tem `--enable-gpl` nem `--enable-nonfree`.
2. `cargo run --release -- --ffmpeg C:\ffmpeg-lgpl\bin\ffmpeg.exe`
   (o ffprobe é procurado ao lado do ffmpeg; a cena padrão é `..\assets\out\cena-teste`).
3. Confira no fim: `Licença do build: LGPL ...` e `Conferência automática (RF-PRJ-06): APROVADO`.
4. Teste de cancelamento: `cargo run --release -- --ffmpeg C:\ffmpeg-lgpl\bin\ffmpeg.exe --saida cancelada.mp4 --cancelar-apos-ms 1000` → `Cancelamento ...: APROVADO`.
5. Abra `out\exportacao.mp4` com dois cliques (o app de mídia padrão do Windows; anote o nome do app que abriu). Confira imagem, som do M&E com os cliques a cada 10 s e as "vozes" em 12 s e 16 s, e a barra de tempo terminando em 3:00.
6. Repita o passo 5 no outro Windows (10 ou 11), copiando o MP4.

## Resultados

- `out\v4-relatorio.txt` — relatório acumulado (build, licença, conferências).
- `out\exportacao.mp4` e `out\mix.wav` — saídas (pode apagar depois).

## O que colar de volta na conversa

O conteúdo de `out\v4-relatorio.txt`, o nome exato do zip do FFmpeg baixado, a primeira linha de `ffmpeg -version` e, para Windows 10 e 11, qual app abriu o MP4 e se tocou imagem e som até o fim.

## Verificado no Linux (container do assistente)

- `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo build` ok.
- `cargo test`: 8 testes de unidade (mixagem na posição e no ganho, duração exata, corte e limitador, reamostragem, WAV ida e volta, leitura de licença do build, regra de 1 quadro) e 1 teste ponta a ponta (gera cena de 6 s, exporta, confere faixas, durações e MD5 do vídeo, testa cancelamento).
- Cena real de 3 min com o FFmpeg 6.1.1 do Ubuntu (build **GPL**, só para teste local): exportado em ~10 s, h264 1920x1080 com 5400 quadros, AAC 48 kHz estéreo, durações do arquivo, do vídeo e do áudio = 180,0000 s (diferença 0,0 ms), MD5 do vídeo igual ao da fonte → APROVADO; cancelamento após 300 ms sem arquivo no destino → APROVADO. O protótipo classificou corretamente esse build como GPL.

## Fontes

- BtbN/FFmpeg-Builds — README (variantes, Windows): https://github.com/BtbN/FFmpeg-Builds
- BtbN/FFmpeg-Builds — release latest (nomes dos zips): https://github.com/BtbN/FFmpeg-Builds/releases/tag/latest
- FFmpeg — Codecs (encoder `aac` nativo; `libfdk_aac` com `--enable-nonfree`): https://ffmpeg.org/ffmpeg-codecs.html
- FFmpeg — LICENSE.md (partes GPL e bibliotecas non-free): https://github.com/FFmpeg/FFmpeg/blob/master/LICENSE.md
- FFmpeg — Legal (LGPL por padrão e checklist): https://ffmpeg.org/legal.html
- FFmpeg cvslog — "aacenc: remove the experimental flag" (dez/2015): https://ffmpeg.org/pipermail/ffmpeg-cvslog/2015-December/096056.html
- Tauri v2 — Embedding External Binaries: https://v2.tauri.app/develop/sidecar/
