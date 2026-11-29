# V5 — Efeitos de voz nativos em tempo real e na exportação

Protótipo descartável da Fase 0 (tarefa 6.5). Critérios do ADR-0006: **C12** (cadeia em tempo real
sem falha de buffer) e **C14** (exportação igual à pré-visualização, diferença < -60 dB).
Requisitos: RF-FX-01 a 03, RNF-FX-10, RNF-FX-11 (`openspec/specs/voice-effects/spec.md`).

## O que tem aqui

| Arquivo | Conteúdo |
|---|---|
| `src/compressor.rs` | Compressor feed-forward no domínio logarítmico (limiar, razão, ataque, liberação, ganho) |
| `src/reverb.rs` | Reverb tipo Schroeder/Freeverb: 8 filtros comb com passa-baixas e 4 all-pass |
| `src/yin.rs` | Detecção de afinação YIN |
| `src/autotune.rs` | Autotune: YIN + correção da afinação por TD-PSOLA, com tom, escala e velocidade |
| `src/cadeia.rs` | Cadeia ordenada com bypass por efeito; cada efeito é tipo + parâmetros + estado em JSON (cabe um futuro "plugin externo", ADR-0010) |
| `src/render.rs` | Render em blocos (simula o tempo real) e render offline do arquivo inteiro |
| `src/bin/carga.rs` | Medição de carga: 4 faixas x 3 efeitos a 48 kHz |
| `src/bin/aplicar.rs` | Aplica a cadeia a um WAV e mede a afinação antes e depois |
| `cadeias/tres-efeitos.json` | Cadeia de exemplo (autotune → compressor → reverb) |
| `tests/v5.rs` | Testes automáticos (15) |

Implementação própria a partir das descrições dos algoritmos; dependências só com licença
permissiva (serde, serde_json, rustfft, hound). Regra que garante C14: todo efeito decide em função
do índice global da amostra, nunca do tamanho do bloco, então qualquer divisão em blocos dá o mesmo
resultado do render offline.

## Resultado no ambiente Linux do assistente (referência, não é a medição oficial)

- `cargo test --release`: 15 de 15 testes passando, entre eles:
  - blocos de 128, 256 e 512 amostras e blocos de tamanho variável iguais ao render offline (< -60 dB; na prática idênticos);
  - teste nulo: cadeia toda em bypass idêntica ao take, amostra a amostra (RF-FX-03);
  - autotune com tons desafinados em ±30 e ±50 cents saindo a menos de ±5 cents da nota da escala.
- Carga (`cargo run --release --bin carga`), máquina virtual com 2 threads de um Xeon de 2,1 GHz:
  fator de tempo real de cerca de 30x com 4 faixas x 3 efeitos. Com bloco de 256 e 512 amostras,
  nenhum bloco passou do orçamento. Com bloco de 128, 5 de 22.500 blocos passaram (pior caso
  4,2 ms para 2,7 ms de orçamento), provavelmente por disputa de CPU na máquina virtual compartilhada.
  **[A verificar]** no Windows.
- Latência do autotune: 1.723 amostras (35,9 ms a 48 kHz). Ela entra no aviso de latência do
  retorno com efeitos (RF-FX-05) e é compensada na montagem.
- `aplicar` num tom sintético 35 cents acima de Lá: mediana do desvio de 35,0 para 0,0 cents, com
  99% dos quadros a ±10 cents.

## Como rodar no Windows (você)

Pré-requisitos: `scripts\instalar-prerequisitos.ps1` (Rust e C++ Build Tools).

1. Abra o PowerShell em `spikes\v5-effects`.
2. `cargo test --release` → deve terminar com `15 passed`.
3. `cargo run --release --bin carga` → leva cerca de 1 minuto. No fim aparece "Resultado: OK" ou
   "ATENÇÃO". O relatório fica em `out\v5-carga.txt`.
4. Repita o passo 3 na máquina mais modesta que você tiver (vale também para a V8).
5. Avaliação do autotune com gravações reais (10 gravações, 5 a 15 s cada, WAV mono ou estéreo,
   cantando ou falando com entonação):
   ```powershell
   cargo run --release --bin aplicar -- gravacao01.wav saida01.wav --tom C --escala maior
   ```
   Para cada uma, ouça `saidaNN.wav` e dê uma nota de 1 a 5 (1 = robótico ou com falhas, 5 = natural).
   Cada execução acrescenta uma linha com a afinação antes e depois em `out\v5-aplicar.txt`.
   Para testar a cadeia completa, use `--cadeia cadeias\tres-efeitos.json`.

## O que colar de volta na conversa

- A saída do passo 2 (última linha) e o conteúdo de `out\v5-carga.txt` de cada máquina, com modelo de CPU e RAM.
- O conteúdo de `out\v5-aplicar.txt` e a sua nota de 1 a 5 para cada gravação.

## Tabela de resultados (preencher)

| Máquina (CPU, RAM, Windows) | Fator TR (bloco 256) | Blocos acima do orçamento (128/256/512) | C12 | C14 |
|---|---|---|---|---|
| | | | | |

| Gravação | Antes (mediana, cents) | Depois (mediana, cents) | Nota 1–5 | Observação |
|---|---|---|---|---|
| 01 | | | | |

## Limitações conhecidas

- O TD-PSOLA funciona bem em voz com afinação clara; em sussurro, ruído ou sons não vozeados o
  autotune só repassa o sinal. Correção máxima com velocidade 1,0 soa propositalmente "robótica".
- O reverb é um algoritmo clássico e simples; um reverb por convolução fica para depois, se o teste
  com usuários pedir.
- O protótipo é mono e não otimiza com SIMD. No produto, o código vai para `crates/dubsim-effects`
  (Fase 2).
