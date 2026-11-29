# V3 — Dispositivos conectados e removidos a quente

## Objetivo

Medir quanto tempo um microfone USB conectado leva para aparecer na lista do cpal sem reiniciar o programa, e ver o que acontece com um fluxo de entrada aberto quando o dispositivo é removido (RF-AUD-04). Tarefa 6.3.

## Critério (ADR-0006, C4)

Dispositivo novo listado em ≤ 5 s sem reiniciar. Para a remoção (RF-AUD-04, informativo nesta fase): o programa recebe um erro ou percebe que o fluxo parou, o áudio já capturado fica salvo e dá para escolher outra entrada sem reiniciar.

## Modos

- `monitorar`: lista entradas e saídas a cada 500 ms e imprime, com horário, cada `CONECTADO`/`REMOVIDO`. Quando você aperta **Enter** no instante em que conecta ou remove, ele mede o tempo até a mudança aparecer.
- `fluxo`: grava a entrada em WAV, mostra o nível a cada segundo e, ao remover o dispositivo, mostra o erro do cpal (`DeviceNotAvailable`, `StreamInvalidated`…), salva o take incompleto e pede outra entrada.

## Pré-requisitos no Windows

- Rust e C++ Build Tools (README da raiz).
- Um microfone USB ou headset USB.

## Passos (PowerShell, em `C:\dev\dubsim\spikes\v3-hotplug`)

Conexão (C4):

1. Deixe o microfone USB **desconectado**.
2. `cargo run --release -- monitorar`
3. Aperte **Enter** e, no mesmo instante, conecte o microfone. Espere a linha `CONECTADO entrada: ...` com o tempo.
4. Aperte **Enter** e desconecte. Espere `REMOVIDO`.
5. Repita os passos 3 e 4 mais 4 vezes (5 conexões no total), usando portas USB diferentes se puder.
6. Digite `q` e Enter.

Remoção com fluxo aberto (RF-AUD-04):

7. Conecte o microfone. `cargo run --release -- fluxo` e anote o índice `[n]` do microfone USB na lista; feche com `q`.
8. `cargo run --release -- fluxo --entrada n` (dispositivo escolhido pelo índice, como o produto fará).
9. Fale um pouco; aperte **Enter** e desconecte o microfone.
10. Veja o erro, o take salvo e, quando pedir, digite o índice de outra entrada (por exemplo o microfone embutido) e Enter. Fale de novo e termine com `q`.
11. Repita os passos 8 a 10 **sem** `--entrada` (entrada padrão do Windows), deixando o microfone USB como padrão. Observação: no cpal 0.18 os fluxos abertos pelo dispositivo **padrão** são redirecionados pelo Windows quando o padrão muda (CHANGELOG do cpal); o protótipo avisa se o fluxo continuar depois do erro.

## Resultados

- `out\v3-resumo.txt` — resumo de cada execução, com APROVADO/REPROVADO para C4.
- `out\v3-monitor-<data>.csv`, `out\v3-fluxo-<data>.csv` — eventos com horário.
- `out\v3-take-<data>-NN.wav` — takes gravados (o incompleto incluso).

## O que colar de volta na conversa

O conteúdo de `out\v3-resumo.txt`, o modelo do microfone USB e se o take incompleto (`v3-take-...-01.wav`) abre e contém a fala até a remoção.

## Verificado no Linux (container do assistente)

- `cargo fmt`, `cargo clippy -- -D warnings`, `cargo build` ok.
- `cargo test`: 4 testes (diferença entre listagens: conectado, removido nas duas direções, mesmo nome com id diferente; WAV incompleto válido após finalizar).
- Executado com o dispositivo nulo do ALSA: `monitorar` lista, marca e gera o resumo; `fluxo` grava, detecta o fluxo parado, salva o take e oferece outra entrada. Conexão física só no Windows.

## Riscos

- Os ids de dispositivo vêm de `Device::id()` do cpal 0.18; se um dispositivo aparecer com id diferente a cada listagem, o monitor mostraria trocas falsas **[A verificar]** (o CSV mostra o id).
- A medição depende do seu tempo de reação ao apertar Enter (±0,3 s), pequeno diante do limite de 5 s.
- O teste roda a listagem na thread principal; uma listagem lenta é avisada na tela e registrada no CSV (`listagem_ms`).

## Fontes

- cpal 0.18.2 — CHANGELOG (WASAPI: fluxos padrão redirecionados com `DeviceChanged`; `Device::id`; erros unificados): https://docs.rs/crate/cpal/0.18.2/source/CHANGELOG.md
- cpal 0.18.2 — código do host WASAPI (`AUDCLNT_E_DEVICE_INVALIDATED` → `DeviceNotAvailable`), lido do registro do crates.io
