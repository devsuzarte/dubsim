# ADR-0003 — Multiplayer no mesmo computador e em LAN no escopo

- Status: Aceito
- Data: 28/11/2026
- Origem: decisão de produto aprovada

## Contexto
Multiplayer pode ser adiado para depois do single player ou entrar como requisito desde o início. Adiar costuma obrigar a reescrever o motor.

## Decisão
Os dois modos fazem parte do escopo do produto e do MVP:
- **Local**: dois jogadores no mesmo computador, seleção de personagens, configuração de dispositivos de áudio, gravação individual, alternância ou divisão de controle.
- **LAN**: um jogador cria a sala, outros entram pela rede local, sessão sincronizada, seleção de personagens, gravação individual, envio das gravações ao host, consolidação dos resultados.

São requisitos arquiteturais desde o início. A implementação é incremental (Fases 5 e 6), mas as decisões de arquitetura não ficam para depois do editor.

## Consequências
- Capacidades `local-multiplayer`, `lan-multiplayer` e `session-core`.
- Núcleo de sessão construído na Fase 0 (ADR-0004); single player é sessão de um jogador (RF-SES-02).
- Rede local exige tratamento do Firewall do Windows (RF-WIN-08).

## Alternativas consideradas
- Somente local no MVP: descartado pela decisão aprovada.
- Multiplayer pela internet: fora do MVP (Fase 7).
