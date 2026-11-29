# Design

## Context

Telas aprovadas em 29/11/2026: <https://claude.ai/artifact/VWU4MwR4hQMuaiiyBM2fm4>. Arquitetura: ADR-0011. Contratos entre frentes: `docs/dev/contratos-mvp.md`.

## Goals / Non-Goals

Goals: ciclo completo importar MP4 → separar camadas → marcar falas → gravar (sozinho, mesmo PC ou LAN) → pontuar → editar → exportar MP4. Non-Goals: tudo o que a proposta deixa fora do escopo.

## Decisions

- D1. Projeto em camadas (`dubsim-project`): vídeo fixo no topo; camadas de áudio com clipes não destrutivos sobre arquivos WAV da pasta do projeto. Separar vozes é mover pedaços do "Áudio original" para camadas de personagem e de fundo.
- D2. Regra de mixagem no projeto, execução no áudio: `Project::mix_plan` decide quem toca e o que fica mudo (gravação, ensaio, editor, exportação); `dubsim-audio` só renderiza o plano. A mesma renderização serve à prévia e à exportação (RNF-FX-11).
- D3. Prévia: a mixagem inteira é renderizada em memória a 48 kHz e tocada pelo cpal, que é o relógio mestre; o `<video>` mudo segue o relógio (ADR-0011 §4). Edição dispara nova renderização em segundo plano. Para cenas longas pode virar renderização por blocos. **[Avaliação]**
- D4. Gravação: pré-roll de 3 s com contagem, pós-roll de 1 s, WAV gravado de forma incremental e durável; o take vira ativo e é pontuado ao terminar.
- D5. FFmpeg como processo separado para inspecionar, extrair áudio e exportar (V4).
- D6. LAN: `dubsim-net` implementa o `Transport` do núcleo sobre TCP, com descoberta UDP por código de sala; o host é autoritativo (ADR-0004).
- D7. Interface: React com GSAP (Flip, SplitText, Draggable, Inertia) só para apresentação; nenhuma regra no TypeScript. Animações desligadas quando o sistema pede movimento reduzido.
- D8. Frentes paralelas com donos de pastas (contratos-mvp §1); a Integração liga tudo em `src-tauri`.

## Risks / Trade-offs

- Validações V1 a V8 ainda sem medição no Windows → o produto pode precisar de ajustes de sincronia e latência; as medições continuam pendentes em `setup-project-foundation`.
- Separação manual de vozes dá trabalho ao jogador → separação automática fica como evolução, fora do MVP.
- Mixagem inteira em memória (cerca de 23 MB por minuto em estéreo a 48 kHz, em f32) → aceitável para cenas curtas. **[Avaliação]**
