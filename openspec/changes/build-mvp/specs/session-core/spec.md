## ADDED Requirements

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
