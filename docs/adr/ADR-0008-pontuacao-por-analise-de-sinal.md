# ADR-0008 — Pontuação por análise de sinal, determinística e versionada

- Status: Aceito (28/11/2026, no "pode começar" da implementação)
- Data: 28/11/2026
- Origem: proposta técnica para "pontuação" e "desafios" (ADR-0001)

## Contexto
A pontuação precisa ser justa, explicável e reproduzível, e funcionar sem internet.

## Decisão proposta
- Componentes medidos no áudio do take: sincronia (início e fim da voz contra a janela da fala), cobertura (fração da janela com voz) e qualidade técnica (saturação e nível).
- Detecção de atividade de voz determinística.
- Pesos, limites e faixas de classificação em configuração versionada; cada resultado guarda a versão.
- Sem reconhecimento de fala ou avaliação de interpretação no MVP.

## Consequências
- Requisitos RF-SCO-01 a 04.
- A nota mede sincronia e técnica, não a qualidade da interpretação. Isso deve ficar claro para o jogador.
- Fixtures de áudio com nota esperada garantem que mudanças nas regras sejam intencionais.

## Alternativas consideradas
- Reconhecimento de fala para conferir o texto: exige modelo e recursos maiores; avaliar após o MVP.
- Votação entre jogadores: possível complemento no multiplayer após o MVP.
