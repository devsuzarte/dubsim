# 00 — Visão e objetivos do produto

> Atualizado em 28/11/2026 com as decisões aprovadas de experiência, plataforma, multiplayer, efeitos de voz, tecnologia (Tauri 2) e plugins de terceiros (pós-MVP).

## Legenda de origem

Todo o planejamento usa estes rótulos para separar o que foi decidido do que é sugestão:

| Rótulo | Significado |
|---|---|
| **[Aprovado]** | Decisão de produto aprovada em 28/11/2026, incluindo os efeitos de voz, a escolha do Tauri 2 e o adiamento dos plugins de terceiros. Definitiva para o planejamento atual. |
| **[Derivado]** | Consequência direta de uma decisão aprovada. |
| **[Proposta]** | Sugestão técnica, incluindo valores numéricos. Pendente de aprovação (tarefa 1.1 da change `establish-product-baseline`). |
| **[Verificado]** | Fato técnico conferido em fonte externa, com link na seção Fontes do documento. |
| **[A verificar]** | Hipótese que as validações técnicas da Fase 0 (V1 a V8) ou uma fase posterior precisam confirmar. |

## Visão

O Simulador de Dublagem é um aplicativo para Windows em que uma ou mais pessoas dublam cenas de vídeo como se estivessem num estúdio: escolhem personagens, gravam as falas sincronizadas com a imagem, ajustam o resultado num editor simples e recebem pontuação, desafios e progressão. **[Aprovado]**

O usuário deve sentir que está participando de uma dublagem, e não apenas operando um editor de vídeo. **[Aprovado]**

## Pilares

1. **Dublar é o jogo.** O centro da experiência é gravar a fala no tempo certo. Contagem regressiva, retorno imediato do take e pontuação existem para isso. **[Aprovado]**
2. **Controle real sem complexidade.** O editor permite escolher, mover, aparar e ajustar takes de verdade, com um conjunto fechado de ferramentas, longe de Premiere ou DaVinci Resolve. **[Aprovado]**
3. **Jogar junto.** Dois jogadores no mesmo computador ou vários na rede local, com as mesmas regras do single player. **[Aprovado]**
4. **Windows primeiro, portável depois.** O MVP sai para Windows 10 e 11, com arquitetura pronta para Linux e macOS. **[Aprovado]**

## Experiência híbrida [Aprovado]

| Componente | Papel no produto | Onde está especificado |
|---|---|---|
| Interface de estúdio de dublagem | Gravação fala a fala, com guia visual e retorno | `hybrid-experience`, `dubbing-engine` |
| Editor de vídeo simplificado | Controle real sobre os takes, conjunto fechado | `timeline-editor` |
| Experiência de jogo | Hub, modos, eventos de jogo | `hybrid-experience` |
| Gamificação, desafios e pontuação | Nota por take e cena, desafios por cena | `scoring-progression` |
| Progressão e histórico | Experiência, níveis, histórico por perfil | `scoring-progression` |
| Efeitos de voz nativos (autotune, reverb, compressor) | Personalizar a voz na criação do clipe e na revisão antes da exportação | `voice-effects` [Aprovado]; plugins de terceiros depois do MVP |

## Público-alvo [Proposta]

- Grupos de amigos que querem dublar cenas por diversão, no mesmo PC ou em LAN.
- Criadores de conteúdo que querem exportar a dublagem como vídeo.
- Interessados em dublagem que querem treinar sincronia.

## Objetivos do MVP

| # | Objetivo | Medida de sucesso | Origem |
|---|---|---|---|
| O1 | Ciclo completo de dublagem single player no Windows | Cena de 3 min gravada, editada, salva e exportada em Windows 10 22H2 e 11 | [Aprovado] |
| O2 | Experiência de jogo, não de editor | Em teste com 5 a 8 jogadores novos, pelo menos 6 concluem a primeira cena sem abrir o editor e sem ajuda | [Proposta] |
| O3 | Multiplayer no mesmo computador | Dupla conclui cena dividindo personagens, com nota individual e da dupla | [Aprovado] |
| O4 | Multiplayer LAN | 2 a 4 computadores concluem cena com envio das gravações ao host e resultado consolidado | [Aprovado]; número de jogadores [Proposta] |
| O5 | Sincronia confiável | Desvio do take de no máximo 20 ms com dispositivo calibrado | [Proposta] |
| O6 | Nenhuma gravação perdida | Encerramento forçado do app ou queda de rede não perde take concluído | [Proposta] |
| O7 | Voz personalizável sem complicação | Autotune, reverb e compressor nativos aplicáveis por predefinição e removíveis sem alterar o take | Aprovado; métricas: [Proposta] |

## Fora do escopo do MVP

- Serviços online, contas, comunidade e compartilhamento na nuvem (Fase 7). **[Aprovado]**
- Builds para Linux e macOS (a arquitetura fica preparada). **[Aprovado]**
- Multiplayer pela internet sem VPN ou rede virtual. **[Derivado]**
- Gravação simultânea de dois microfones no mesmo computador. **[Proposta]**
- Efeitos de vídeo, correção de cor, corte de vídeo, keyframes e multicâmera no editor. **[Derivado]** Efeitos de **voz** fazem parte do produto (`voice-effects`).
- Plugins de terceiros (VST3/CLAP) para efeitos de voz. **[Aprovado como pós-MVP]** Ver `08-backlog-pos-mvp.md`.
- Plugins de instrumento (sintetizadores); só efeitos de áudio para a voz. **[Proposta]**
- Reconhecimento de fala ou avaliação de interpretação por IA na pontuação. **[Proposta]**
- Migração de host quando o host cai na LAN. **[Proposta]**

## Restrições

- Windows 10 22H2 e Windows 11, x64. **[Aprovado; versão e arquitetura: Proposta]**
- A Microsoft encerrou o suporte ao Windows 10 em 14/10/2025. **[Verificado]** Por isso o mínimo é a última versão (22H2), e o suporte do WebView2 ao Windows 10 22H2 vai até pelo menos outubro de 2028 (ADR-0006).
- Funcionar sem internet em todos os modos do MVP. **[Derivado]**
- Não implementar funcionalidades antes de validar o planejamento. **[Aprovado]**

## Questões em aberto

| # | Questão | Impacto | Status |
|---|---|---|---|
| Q1 | Tecnologia base (motor ou framework) | Afeta arquitetura de adaptadores, instalador e requisitos mínimos | **Resolvida** em 28/11/2026: Tauri 2 (ADR-0006, ADR-0011) |
| Q2 | Origem e licença das cenas do MVP (próprias, licenciadas ou vídeo importado pelo usuário) | Afeta conteúdo e distribuição, não as especificações. Não bloqueia as Fases 0 e 1, que usam cenas de teste próprias | Em aberto: tarefa 1.3 |
| Q3 | Como obter trilha M&E (sem vozes) para as cenas | Sem M&E a voz original vaza na dublagem | Em aberto: depende de Q2 |
| Q4 | Monetização | Nenhum impacto no MVP técnico | Fora do escopo atual |
| Q5 | Plugins de terceiros (VST3/CLAP) no MVP (Fase 3) ou pós-MVP | Escopo e prazo do MVP | **Resolvida** em 28/11/2026: pós-MVP |

## Fontes

- Comparativo de tecnologias com fontes: `docs/07-comparativo-tecnologias.md`

- Microsoft — Turn on app permissions for your microphone in Windows (nota sobre o fim do suporte ao Windows 10): https://support.microsoft.com/en-us/windows/turn-on-app-permissions-for-your-microphone-94991183-f69d-b4cf-4679-c98ca45f577a
