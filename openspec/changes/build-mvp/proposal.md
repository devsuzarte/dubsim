# Proposal

## Why

O responsável do produto aprovou em 29/11/2026 as telas do MVP (Início, Editor, Estúdio, Sala e Resultado) e pediu para começar a implementação do MVP inteiro. Nas telas aprovadas, a cena nasce de um MP4 que o próprio jogador importa: no editor ele separa o áudio em camadas (uma por personagem e o fundo), marca as falas e depois grava por cima. O planejamento anterior supunha pacotes de cena prontos e proibia cortar áudio e criar faixas no editor; isso precisa mudar antes do código.

## What Changes

- Cena criada a partir de MP4 importado, além do pacote de cena (RF-DUB-01 modificado, RF-DUB-11 novo).
- Editor em camadas: vídeo na camada de cima e camadas de áudio com cortar, dividir, excluir clipe e camada, volume por clipe e por camada, efeitos e personagem por camada (RF-EDT-01 e RF-EDT-09 modificados; RF-EDT-10 a RF-EDT-14 novos). O vídeo continua sem corte.
- Pacote de cena `.dub` (arquivo único com vídeo, camadas, personagens e falas) para levar cenas entre computadores, e biblioteca local de projetos; tudo local, sem site nem servidor (RF-PRJ-09 a 11, pedido de 30/11/2026).
- Interface animada com respeito à preferência de movimento reduzido (RNF-EXP-07 novo).
- Implementação das Fases 1 a 6 do roadmap numa change só, em frentes paralelas, com as fases mantidas como marcos M1 a M4 (`docs/04-mvp-e-roadmap.md`). **[Proposta]**

Fora do escopo: separação automática de voz e fundo por IA, corte de vídeo, efeitos de vídeo, plugins de terceiros (VST3/CLAP), serviços online e comunidade (Fase 7), builds para Linux e macOS.

## Capabilities

### New Capabilities
- Nenhuma.

### Modified Capabilities
- `dubbing-engine`: cena a partir de MP4 importado.
- `timeline-editor`: editor em camadas com ferramentas de áudio.
- `hybrid-experience`: animações com movimento reduzido.
- `project-persistence`: pacote `.dub` e biblioteca local.

## Impact

- Fases afetadas: 1 a 6 (marcos M1 a M4).
- Código novo: `crates/dubsim-project`, `dubsim-effects` (V5 promovida), `dubsim-audio`, `dubsim-media`, `dubsim-scoring`, `dubsim-net`; telas em `apps/desktop/src`; comandos em `apps/desktop/src-tauri`.
- Dependências novas: cpal, hound, GSAP (licença padrão "No Charge", uso comercial permitido), plugin de diálogos do Tauri. FFmpeg continua como processo separado.
- Contratos entre frentes: `docs/dev/contratos-mvp.md`.
