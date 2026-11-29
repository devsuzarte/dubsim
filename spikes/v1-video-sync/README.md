# V1 — Vídeo no WebView2 escravizado ao relógio de áudio

## Objetivo

Confirmar que um `<video>` **mudo** no WebView2 toca H.264 1080p30 com seek preciso e fica sincronizado ao **relógio mestre de áudio do Rust** (fluxo de saída do cpal), como decidido no ADR-0011 §3 e §4. Tarefa 6.1 da change `setup-project-foundation`.

## Critério (ADR-0006, C2; RNF-WIN-13)

| Medida | Limite | Como o protótipo mede |
|---|---|---|
| Erro de seek | ≤ 1 quadro em todos os 50 seeks | quadro exibido (pelo `mediaTime` do `requestVideoFrameCallback`) − quadro que contém o instante pedido |
| Dessincronia na reprodução | ≤ 1 quadro (33,3 ms) | p99 de \|áudio audível − centro do quadro exibido\|, a cada quadro, depois de 2 s de acomodação **[Avaliação: confirmar se o limite vale para o p99 ou para o máximo; os dois são registrados]** |
| Deriva | ≤ 1 quadro ao longo dos 3 min | tendência linear da dessincronia × duração |
| Quadros descartados | ≤ 1% | `getVideoPlaybackQuality()` (diferença entre o início e o fim do teste) |
| Áudio de retorno | sem falhas de buffer | vigia no callback do cpal (intervalo > 2× a duração do buffer) |

## Como funciona

- **Rust** (`src-tauri/`): abre a saída padrão com o cpal, toca `me.wav` e calcula a posição **audível** da cena: a cada callback grava a âncora "a amostra *n* soa no instante *t*", com *t* = agora + (`playback` − `callback`) dos carimbos de tempo do cpal (no WASAPI o cpal 0.18 inclui a latência do pipeline nesses carimbos — CHANGELOG do cpal 0.18.0). Emite o evento `relogio` a cada 33 ms. Comandos: `abrir_cena`, `tocar`, `pausar`, `buscar`, `agora`, `gravacao`, `salvar_resultado`.
- **Interface** (`src/`, HTML + TypeScript): o vídeo é carregado pelo protocolo de assets do Tauri (`convertFileSrc`; o tauri 2.13.0 responde requisições `Range` com 206, o que o seek precisa). Os relógios Rust e JS são alinhados no estilo NTP (menor ida e volta de 20 chamadas `agora`). A cada quadro apresentado, o `requestVideoFrameCallback` informa `mediaTime` e `expectedDisplayTime`; a interface compara com a posição do áudio naquele instante e corrige:
  - **híbrida** (padrão): `playbackRate` entre 0,95 e 1,05 quando a diferença passa de meio quadro; seek quando passa de 4 quadros;
  - **só seek**: reposiciona sempre que passar de meio quadro (texto literal do ADR-0011 §4);
  - **só taxa**: nunca faz seek.
- Se o WebView2 não tiver `requestVideoFrameCallback`, o protótipo usa `currentTime` e registra isso no resultado.

Fatos sobre a API (fontes no fim): o `requestVideoFrameCallback` existe no Chrome/Edge desde a versão 83; `mediaTime` é o tempo de apresentação do quadro exibido e é o recomendado para identificar quadros; `presentedFrames` permite detectar quadros perdidos entre chamadas. O próprio artigo avisa que o `<video>` **não garante seek com precisão de quadro** e que tudo na API é "best effort" — por isso a medição.

## Pré-requisitos no Windows

- Pré-requisitos do Tauri: Microsoft C++ Build Tools ("Desktop development with C++"), WebView2 (já vem no Windows 11 e no Windows 10 atualizado), Rust e Node.js LTS.
- Cena de teste gerada (`spikes/assets`, veja o README de lá).
- Fone ou caixa de som ligados na saída padrão do Windows. Para o teste com gravação, um microfone na entrada padrão.
- Feche navegadores e programas pesados durante as medições.

## Passos

1. Gere a cena de teste (`spikes\assets\README.md`).
2. Abra o PowerShell em `C:\dev\dubsim\spikes\v1-video-sync`.
3. `npm install`
4. `npm run tauri build` (compila em modo release; o pacote/instalador está desligado). Na primeira vez leva alguns minutos.
5. Rode `.\src-tauri\target\release\v1-video-sync.exe`.
6. Clique **Abrir cena** (a pasta padrão já aponta para `spikes\assets\out\cena-teste`).
7. Conferência rápida: **Tocar**, deixe passar um clique (a cada 10 s, começando em 5 s). O som do clique deve coincidir com a caixa branca no canto do vídeo. **Pausar**.
8. Com a correção **híbrida**, clique **Teste de 50 seeks** e espere (~2 min). Não mexa na janela.
9. Clique **Teste de reprodução completa (3 min)** e espere até o fim.
10. Marque **simular gravação** e repita o passo 9 (RNF-WIN-13: reprodução com gravação ativa).
11. Opcional: repita os passos 8 e 9 com a correção **só seek** e **só taxa**.

## Resultados

- `spikes\v1-video-sync\out\v1-resumo.txt` — resumo de cada teste com APROVADO/REPROVADO e o ambiente (versão do WebView2 no agente `Edg/...`, tela, dispositivo de áudio).
- `out\v1-seeks-<data>.csv` e `out\v1-reproducao-<data>.csv` — dados por seek e por quadro.
- `out\v1-gravacao-teste.wav` — a gravação simulada (pode apagar).

## O que colar de volta na conversa

O conteúdo inteiro de `out\v1-resumo.txt`, mais a versão do Windows (`winver`) e se o clique do passo 7 pareceu sincronizado.

## Verificado no Linux (container do assistente)

- `npx tsc --noEmit` sem erros; `npx vitest run`: 9 testes da lógica de correção, relógios e estatística passaram; `vite build` ok.
- `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test` (4 testes do relógio) e `cargo build` em `src-tauri` ok.
- O app abre sob Xvfb sem travar por 12 s. Áudio e vídeo **não** foram exercitados no Linux (sem dispositivo de áudio; o WebKitGTK não é o WebView2).

## Riscos e pendências

- `requestVideoFrameCallback` depois de um seek com o vídeo **pausado**: não encontrei documentação de que ele dispare nesse caso **[A verificar]**. Se não disparar em 1,5 s, o protótipo usa `currentTime` e conta quantas vezes isso aconteceu ("Medidos por currentTime").
- O artigo do web.dev diz que no Chromium o `currentTime` usa o relógio de áudio do elemento; com o vídeo mudo e sem trilha de áudio, qual relógio o WebView2 usa **[A verificar]** — é exatamente o que a deriva medida mostra.
- Se o seek ou a sincronia reprovarem: contorno previsto no `design.md` (decodificar os quadros no Rust e desenhar no WebView); se inviável, reavaliar o plano B antes da Fase 1.
- Se a correção híbrida fizer seeks demais durante a reprodução, o modo "só taxa" mostra se o ajuste de `playbackRate` sozinho segura a sincronia.

## Fontes

- web.dev — Perform efficient per-video-frame operations (requestVideoFrameCallback): https://web.dev/articles/requestvideoframecallback-rvfc
- MDN — HTMLVideoElement.requestVideoFrameCallback(): https://developer.mozilla.org/en-US/docs/Web/API/HTMLVideoElement/requestVideoFrameCallback
- MDN — HTMLVideoElement.getVideoPlaybackQuality(): https://developer.mozilla.org/en-US/docs/Web/API/HTMLVideoElement/getVideoPlaybackQuality
- Tauri v2 — `convertFileSrc` e `assetProtocol`: https://v2.tauri.app/reference/javascript/api/namespacecore/
- Código-fonte do tauri 2.13.0, `src/protocol/asset.rs` (respostas 206 para `Range`), lido do registro do crates.io
- cpal 0.18.2 — CHANGELOG (carimbos do WASAPI com latência do pipeline; `play()` explícito): https://docs.rs/crate/cpal/0.18.2/source/CHANGELOG.md
