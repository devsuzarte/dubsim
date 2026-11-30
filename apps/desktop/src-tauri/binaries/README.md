# Binários externos (sidecar)

O app chama o FFmpeg como processo separado (ADR-0011 §6). Os executáveis não vão para o Git.

No Windows, rode na raiz do repositório:

```powershell
scripts\baixar-ffmpeg.ps1
```

O script baixa o build **LGPL** win64 mais recente de <https://github.com/BtbN/FFmpeg-Builds> e
cria aqui `ffmpeg-x86_64-pc-windows-msvc.exe` e `ffprobe-x86_64-pc-windows-msvc.exe` (nome com o
"target triple", exigido pelo `externalBin` do Tauri). No instalador eles viram `ffmpeg.exe` e
`ffprobe.exe` ao lado do executável do app.

Obrigações da LGPL ao distribuir o FFmpeg: **[A verificar]** (revisão jurídica, ver `spikes/v4-export/README.md`).
