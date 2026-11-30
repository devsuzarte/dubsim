# dubsim-scoring

Pontuação por análise de sinal, regras versionadas, desafios, perfis locais e progressão
(RF-SCO-01 a 09, ADR-0008). Crate puro e determinístico: recebe amostras já decodificadas,
não abre áudio nem dispositivos e não usa APIs exclusivas do Windows. O único I/O é o arquivo
de perfis.

## API

| Item | O que faz |
|---|---|
| `Rules::v1()` | Regras da versão 1 (pesos, limites, faixas, desafios, curva de níveis); serializável. |
| `score_take(mono, sample_rate, TakeWindow, &Rules) -> TakeScore` | Nota do take (RF-SCO-01/02). |
| `analyze_take(...) -> TakeAnalysis` | Mesma nota + medidas (desvios em ms, cobertura, saturação, nível, ruído, limiar). |
| `impl From<&TakeScore> for dubsim_project::StoredScore` | Componentes `"sync"`, `"coverage"`, `"technical"`. |
| `scene_score(&[(duracao_ms, Option<nota>)], &Rules) -> SceneScore { total, grade }` | Média ponderada pela duração; fala sem take conta 0 (RF-SCO-03). |
| `multiplayer_scores(&[ScoredLine], &Rules) -> MultiplayerScore { team, participants }` | Nota por participante só pelas suas falas + nota da equipe (RF-SCO-09). |
| `challenges(&SceneResultInput) -> Vec<ChallengeResult { id, nome, concluido }>` | 3 desafios fixos por cena (RF-SCO-05); `challenges_with` aceita outras regras. |
| `LineScore::from(&TakeScore)` / `LineScore::from_stored(&StoredScore)` | Entrada dos desafios a partir da nota calculada ou guardada. |
| `ProfileStore::open(dir)`, `list`, `get`, `create(nome)`, `record(id, ResultEntry) -> XpGain` | Perfis em `<dir>/perfis.json` (RF-SCO-06 a 08). |
| `Profile::best_score(projeto)`, `Profile::scores_over_time(projeto)` | Melhor nota e evolução (RF-SCO-08). |

`Profile` serializa com os campos de `Perfil` em `apps/desktop/src/tipos/estudio.ts`
(`id`, `nome`, `nivel`, `xp`, `xp_nivel_atual`, `xp_proximo_nivel`, `medalhas`, `historico`),
e cada item do histórico com os de `ResultadoResumo` (`projeto`, `nota`, `classificacao`,
`em_ms`). `ChallengeResult` segue `Desafio`. `XpGain` tem `xp_ganho`, `nivel_antes`,
`nivel_depois` e `medalhas_novas`.

Modo convidado (RF-SCO-06): o convidado não tem perfil; a integração não chama `record`.

## Regras v1

| Item | Valor |
|---|---|
| Pesos | sincronia 50, cobertura 30, técnica 20 |
| Janela de análise | 20 ms, energia RMS em dBFS |
| Ruído de fundo | percentil 10 das janelas, limitado a -35 dBFS |
| Limiar de voz | maior entre ruído + 10 dB e -50 dBFS |
| Pausa preenchida / trecho mínimo | até 200 ms / pelo menos 60 ms |
| Sincronia (cada borda) | desvio até 40 ms = 100; cai linearmente até 0 em 1000 ms; início pesa 70%, fim 30% |
| Faixa de busca da voz | janela da fala ± 1000 ms |
| Cobertura | fração da janela com voz; 85% ou mais = 100 |
| Técnica | média de saturação (amostra com \|x\| ≥ 0,99; 1% saturado = 0) e nível (RMS da voz entre -30 e -6 dBFS = 100; 20 dB fora = 0) |
| Faixas | S ≥ 90, A ≥ 80, B ≥ 65, C ≥ 50, D abaixo |
| Desafios | todas as falas com sincronia ≥ 80; nota da cena ≥ 70; nenhuma fala sem take |
| XP | 20 por cena + 5 a cada 10 pontos da nota + 25 por desafio cumprido |
| Níveis | nível n exige 100 × (n − 1) × n / 2 de XP (1: 0, 2: 100, 3: 300, 4: 600...) |
| Medalhas | "Primeira cena", "Nota S", "Dez cenas", "Nível 5" |
| Dica de elogio | todos os componentes ≥ 95 |

Dica principal (RF-SCO-02): vem do componente mais fraco (empate: sincronia, cobertura,
técnica), com o valor medido. Exemplos: "Entrada 0,4 s atrasada", "Final da fala 0,8 s
atrasado", "Voz em só 50% da fala; mantenha a voz do início ao fim", "Saturação em 2,3% das
amostras; afaste-se do microfone ou baixe o ganho", "Volume baixo (-43 dBFS); aproxime-se do
microfone". Sem voz: cobertura 0, `voice_detected = false`, nota 0 e "Nenhuma fala detectada".

Mudar qualquer valor exige uma versão nova das regras (`Rules::v2()`); cada `TakeScore` guarda
`rules_version` (RF-SCO-04). O teste `rf_sco_04_fixture_sintetica_nota_esperada` trava a nota de
um sinal fixo para que mudanças sejam intencionais.

Limitações conhecidas: a detecção de voz é só por energia (não distingue voz de outro som alto);
a nota mede sincronia e técnica, não interpretação (ADR-0008). Os limites da v1 foram escolhidos
com sinais sintéticos; o ajuste com vozes reais gravadas no produto fica **[A verificar]**.

## Como testar

```
cargo test -p dubsim-scoring
```

Os testes geram tom senoidal (no lugar da voz) e ruído pseudoaleatório determinístico no próprio
teste; os nomes levam o ID do requisito (`rf_sco_01_mesmo_audio_mesma_nota`,
`rf_sco_02_entrada_atrasada_dica`, `rf_sco_03_fala_pendente_conta_zero`,
`rf_sco_04_resultado_guarda_versao`, ...).
