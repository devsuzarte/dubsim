# ADR-0009 — Formato de projeto em pasta e exportação MP4/WAV

- Status: Aceito (28/11/2026, no "pode começar" da implementação)
- Data: 28/11/2026
- Origem: proposta técnica para "salvamento e exportação" (Fase 3) e "exportação de vídeos" (ADR-0002)

## Contexto
O projeto precisa sobreviver a quedas, ser copiável entre computadores e migrar entre versões. A exportação precisa tocar no Windows sem codecs extras.

## Decisão proposta
- Projeto como pasta `<nome>.dubproj/` com `manifest.json` versionado e `takes/*.wav` (PCM mono).
- Manifesto gravado em arquivo temporário e trocado de forma atômica; snapshots em `autosave/`.
- Migrações de formato encadeadas; versões antigas recusam formato novo sem alterar o arquivo.
- Exportação de vídeo em MP4; codificador e licença definidos no ADR-0006. Exportação de áudio em WAV (mix e stems por personagem).

## Consequências
- Requisitos RF-PRJ-01 a 08.
- O codificador de vídeo é dependência técnica com risco de licença (T4 em `docs/02-arquitetura.md`).

## Alternativas consideradas
- Arquivo único compactado: mais fácil de enviar, mas a gravação parcial é mais arriscada e takes grandes deixam o salvamento lento.
- Banco de dados embutido: desnecessário para o volume de dados do MVP.
