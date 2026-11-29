# V2 — Latência ida e volta e calibração

## Objetivo

Medir, com cpal/WASAPI, a latência entre tocar um som pela saída e captá-lo pela entrada, calibrar por **par de dispositivos** (RF-AUD-05) e verificar que, depois da calibração, um take ficaria a no máximo 20 ms do instante certo (RNF-AUD-06). Tarefa 6.2.

## Critério (ADR-0006, C3)

Desvio ≤ 20 ms no teste de impulso após calibração. O protótipo aprova o par quando **todas** as medições da validação ficam a no máximo 20 ms da latência calibrada (resíduo = medição − calibração) e nenhuma repetição falha.

## Como funciona

1. Cada repetição abre a entrada e depois a saída (como um take novo), toca um *chirp* de 20 ms (1 a 8 kHz) 600 ms após o início da saída e grava 1,8 s.
2. O início do impulso na gravação é achado por correlação cruzada com o chirp, pegando a **primeira chegada** (ignora ecos mais fortes). Confiança = pico da correlação ÷ RMS; abaixo de 8 a repetição falha.
3. Latência pelo método **cpal** (principal): instante previsto de reprodução do impulso (`playback`) até o instante de captura da amostra (`capture`). No WASAPI os dois carimbos vêm do mesmo relógio (QueryPerformanceCounter) e o cpal 0.18 já inclui a latência do pipeline informada pelo driver (código-fonte e CHANGELOG do cpal). Método **sistema** (comparação): relógio do sistema no instante dos callbacks.
4. `calibrar` salva a média em `out\calibracao.json`, por par "saída -> entrada". `medir` reabre tudo, mede de novo e compara.

A latência calibrada inclui o trajeto acústico (alto-falante → ar → microfone). É isso que o produto precisa compensar.

## Pré-requisitos no Windows

- Rust e C++ Build Tools (README da raiz).
- **3 pares** de dispositivos (tarefa 6.2), por exemplo:
  1. alto-falante do notebook → microfone embutido;
  2. fone USB/headset → microfone do headset (encoste o fone no microfone);
  3. saída P2 → microfone USB (ou um cabo de retorno saída→entrada, se tiver).
- Volume do Windows em ~50%. Ambiente silencioso.

## Passos (PowerShell, em `C:\dev\dubsim\spikes\v2-latency`)

1. `cargo run --release -- listar` — anote os índices `[n]` da saída e da entrada do par.
2. `cargo run --release -- calibrar --saida S --entrada E` (10 repetições, ~25 s).
3. `cargo run --release -- medir --saida S --entrada E` (20 repetições, ~50 s). No fim aparece `APROVADO` ou `REPROVADO`.
4. Repita os passos 2 e 3 para os outros dois pares.
5. Opcional, mais realista: feche o terminal, abra de novo e rode só o passo 3 (a calibração salva vale para sessões futuras, como no perfil do jogador).

Se aparecer "impulso não detectado": aumente o volume (`--volume 0.8`), aproxime o microfone ou use `--gravar-wav` para salvar as capturas em `out\` e ver o que o microfone ouviu.

## Resultados

- `out\v2-resumo.txt` — resumo de cada calibração e medição (acumulativo).
- `out\v2-calibracao-<data>.csv`, `out\v2-medicao-<data>.csv` — uma linha por repetição.
- `out\calibracao.json` — calibração por par.

## O que colar de volta na conversa

O conteúdo de `out\v2-resumo.txt` com os 3 pares e a descrição física de cada par (qual fone, qual microfone, distância).

## Verificado no Linux (container do assistente)

- `cargo fmt`, `cargo clippy -- -D warnings`, `cargo build` ok.
- `cargo test`: 9 testes passaram, entre eles detecção com ruído e atrasos conhecidos (0 a 11 999 amostras, exato), erro < 1 ms com relação sinal-ruído baixa, ausência de impulso não detectada, eco mais forte que o som direto, polaridade invertida, calibração salva por par e regra de aprovação de 20 ms.
- Executado contra o dispositivo nulo do ALSA (sem áudio real): fluxos abrem e fecham, a detecção recusa a captura vazia como esperado. Medições reais só no Windows.

## Riscos

- Alguns microfones de headset têm filtros (redução de ruído/AGC) que deformam o chirp; a confiança baixa aparece no CSV.
- Se o Windows mudar a taxa do dispositivo entre a calibração e a medição, o resíduo muda; o CSV registra as taxas.
- O teste mede a latência ida e volta. A divisão entre latência de entrada e de saída não é necessária para posicionar o take (RF-AUD-05 compensa o par) **[Avaliação]**.

## Fontes

- cpal 0.18.2 — CHANGELOG ("WASAPI: Timestamps now include hardware pipeline latency"; `play()` explícito): https://docs.rs/crate/cpal/0.18.2/source/CHANGELOG.md
- cpal 0.18.2 — código do host WASAPI (`src/host/wasapi/stream.rs`, carimbos via `IAudioClock::GetPosition` e QPC), lido do registro do crates.io
