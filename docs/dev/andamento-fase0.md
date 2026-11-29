# Andamento da Fase 0 — `setup-project-foundation`

Atualizado em 29/11/2026. Fonte das tarefas: `openspec/changes/setup-project-foundation/tasks.md`.

Legenda: **Feito** = escrito e verificado no ambiente Linux do assistente; **Windows** = falta a
parte que só pode ser feita no seu PC Windows; **Aberto** = depende de decisão sua.

## Resumo

| Grupo | Situação |
|---|---|
| 1. Repositório e ambiente | 1.1 Aberto (pasta fora do OneDrive), 1.2 Feito (Git local, branch main, sem remoto), 1.3 Windows |
| 2. Núcleo de sessão (`dubsim-session`) | Feito |
| 3. Transporte (`dubsim-transport`) | Feito |
| 4. Suíte de contrato (`dubsim-contract-tests`) | Feito (12 testes) |
| 5. App desktop (`apps/desktop`) | 5.1 e 5.2 Feito; 5.3 Windows |
| 6. Validações V1–V8 (`spikes/`) | Código escrito; medições oficiais no Windows |
| 7. CI e instalador | Workflow escrito; 7.1 depende de repositório remoto; 7.2 Windows |
| 8. Documentação | Parcial; fecha depois das medições no Windows |

## Verificação no Linux (referência)

- `cargo fmt --check`: OK. `cargo clippy --workspace --all-targets -- -D warnings`: sem avisos.
- `cargo test --workspace`: 121 testes passando, 0 falhando (domínio, sessão, transporte,
  contrato e `src-tauri`).
- `cargo doc --no-deps`: 0 avisos.
- `apps/desktop`: `tsc --noEmit` OK e Vitest passando.
- V1: 4 testes Rust, 9 Vitest, `tsc` e `vite build` OK; o app abre sob Xvfb, mas áudio e vídeo
  não foram exercitados (sem placa de som nem WebView2 no Linux).
- V2: 9 testes (detecção do chirp exata de 0 a 11.999 amostras de atraso, robusta a eco e polaridade).
- V3: 4 testes; os dois modos rodam contra o dispositivo nulo do ALSA.
- V4: 9 testes; a cena de 3 min exportou com durações iguais (diferença 0,0 ms) e o MD5 do vídeo
  igual ao da fonte, usando o FFmpeg GPL do Ubuntu só para teste local.
- V5: 15 testes; carga ~30x tempo real com 4 faixas x 3 efeitos (bloco 256/512 sem estouro).
- V7: teste em loopback com 20 de 20 takes íntegros.
- Cena de teste (`spikes/assets`): vídeo H.264 1080p30 de 180 s com número de quadro e caixa
  branca nos cliques, mais `me.wav` com clique a cada 10 s.

## Riscos abertos dos protótipos

- WebView2: não está documentado se o `requestVideoFrameCallback` dispara após seek com vídeo
  pausado. **[A verificar]** Há alternativa por `currentTime`; se a V1 reprovar, o contorno é
  decodificar quadros no Rust.
- Critério da V1: aprovação da dessincronia pelo percentil 99 ≤ 1 quadro (o máximo também é
  registrado). **[Avaliação]** Confirme se aceita esse critério.
- Builds LGPL do FFmpeg (BtbN) não têm libx264; a presença de `h264_mf` e `drawtext` é **[A verificar]**.
- Obrigações da LGPL e patentes de H.264/AAC com o FFmpeg como processo separado: **[A verificar]**
  por revisão jurídica.
- Nome do sidecar `ffmpeg-x86_64-pc-windows-msvc.exe`: **[A verificar]** no primeiro build Windows.
- RF-AUD-04: o produto deve abrir o microfone escolhido pelo id, porque o cpal 0.18 redireciona
  fluxos abertos pelo "dispositivo padrão" quando o padrão muda. **[Verificado]** no código do cpal.

Esses números não substituem as medições do ADR-0006, que precisam ser feitas no Windows.

## O que você precisa rodar no Windows

1. `scripts\instalar-prerequisitos.ps1` (Rust, C++ Build Tools, Node, WebView2) → tarefa 1.3.
2. `scripts\verificar.ps1` → fmt, clippy, testes e o instalador NSIS.
3. Roteiro do `apps/desktop/README.md` → tarefa 5.3 (abrir o app e criar a sessão single player).
4. Roteiros em `spikes/*/README.md`, na ordem V1 a V8, e anotar os resultados na tabela do ADR-0006.

## Pendências de decisão

- Pasta definitiva fora do OneDrive (a sincronização do OneDrive atrapalha `target/` e `node_modules/`). **[Proposta]**
- Repositório remoto (hoje: só Git local, conforme "Sem repositório").
- Idioma português do instalador NSIS. **[A verificar]**
- Origem do conteúdo de cenas (pergunta Q2 do planejamento).
