## ADDED Requirements

### Requirement: RF-SES-16 Dublar ou assistir, escolhido no lobby
No lobby (lobby, escolha de personagens ou resultados), cada participante SHALL poder passar a assistir (`set_role` com `spectator: true`, soltando os personagens dele) e cada espectador SHALL poder passar a dublar (`spectator: false`), respeitando o limite de dubladores. Quem passa a dublar MUST confirmar que tem a cena antes da gravação. O host MUST continuar dublador (`host_must_dub`); para só assistir, fica sem personagem. Durante a gravação e a estreia a troca MUST ser recusada.

#### Scenario: Participante passa a assistir
- **WHEN** um participante com a Capitã escolhe assistir na escolha de personagens
- **THEN** ele vai para os espectadores e a Capitã fica livre

#### Scenario: Espectador volta a dublar
- **WHEN** um espectador escolhe dublar no lobby
- **THEN** ele volta para os dubladores, marcado como sem a cena até confirmar que a tem

### Requirement: RF-SES-15 Espectadores
Qualquer pessoa SHALL poder entrar na sessão como espectador (`watch`) em qualquer estado, menos encerrada. Espectadores ficam em `spectators`, separados dos participantes: MUST NOT pegar personagem, gravar, pedir a nota nem contar para "todos prontos", "todos terminaram" ou "todos pediram a nota". Qualquer outro comando de espectador MUST ser recusado com `spectator_only`; ele pode sair (`leave`) e o host pode removê-lo (`kick`).

#### Scenario: Entrar durante a gravação
- **WHEN** alguém envia `watch` com a sessão em gravação
- **THEN** ele aparece em `spectators` e a gravação continua sem esperar por ele

#### Scenario: Nota sem o espectador
- **WHEN** os dois participantes pedem a nota e há um espectador
- **THEN** a sessão vai para resultados

#### Scenario: Espectador tenta dublar
- **WHEN** um espectador envia `claim_character`
- **THEN** o comando é recusado com o código `spectator_only`

### Requirement: RF-SES-14 Cena da sessão e nova rodada
A visão da sessão SHALL trazer o roteiro da cena (`script`, com nome e versão), a situação da cena por participante (`scene_status`; sem entrada = tem a cena) e as cenas indicadas (`suggestions`). Só o host SHALL poder enviar `change_scene` e `new_round`, que limpam personagens, takes e pedidos de nota e voltam à escolha de personagens. `start_recording` MUST ser recusado com `scene_not_ready` enquanto alguém não estiver pronto.

#### Scenario: Nova rodada
- **WHEN** a sessão está em resultados e o host envia `new_round`
- **THEN** a sessão volta para a escolha de personagens, sem donos nem takes

#### Scenario: Convidado tenta trocar a cena
- **WHEN** um participante que não é o host envia `change_scene`
- **THEN** o comando é recusado com o código `not_host`


### Requirement: RF-SES-13 Revisão como estreia para todos
Na revisão e nos resultados, qualquer participante SHALL poder enviar `play_premiere`, que toca a cena montada do início para todos (contador `premiere_plays`). Cada participante SHALL enviar `ready_for_results` para pedir a nota, e quando todos os presentes tiverem pedido a sessão MUST ir para resultados.

#### Scenario: Estreia na rede
- **WHEN** a sessão na rede entra na revisão
- **THEN** o host envia a cada participante a cena com todas as gravações e toca a estreia quando todos confirmarem o recebimento, ou após 20 segundos

#### Scenario: Nota quando todos pedem
- **WHEN** a sessão tem dois participantes na revisão e só um enviou `ready_for_results`
- **THEN** a sessão continua na revisão e vai para resultados quando o segundo enviar

#### Scenario: Pedido repetido
- **WHEN** um participante envia `ready_for_results` pela segunda vez
- **THEN** o comando é recusado com o código `already_ready`

#### Scenario: Saída na revisão
- **WHEN** todos os que ficam já pediram a nota e o último participante pendente sai
- **THEN** a sessão vai para resultados

## REMOVED Requirements

### Requirement: RF-SES-10 Revisão sobre o projeto consolidado
**Reason**: Pedido de 30/11/2026: a revisão virou a estreia da cena para todos, sem edição; quem edita a cena é o editor, fora da dublagem.
**Migration**: A nota usa o projeto consolidado do host (takes ativos), como antes; ajustes de take ficam no editor (RF-EXP-03) e valem na rodada seguinte.
