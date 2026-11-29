# session-core Specification

## Purpose

Define as regras de sessão de dublagem compartilhadas por single player, multiplayer no mesmo computador e multiplayer LAN, independentes do meio de transporte, para que os modos usem a mesma lógica desde o início.

## Requirements

### Requirement: RF-SES-01 Modelo único de sessão
Toda partida SHALL ser uma sessão com host, participantes, cena, atribuição de personagens e estado. As regras de sessão MUST ser as mesmas em single player, multiplayer local e LAN, variando apenas o transporte e a forma de entrada dos comandos.

#### Scenario: Mesma regra nos dois modos
- **WHEN** dois participantes tentam ficar com o mesmo personagem, uma vez numa sessão local e outra numa sessão LAN
- **THEN** nas duas sessões o segundo pedido é recusado com o mesmo motivo

### Requirement: RF-SES-02 Single player como sessão de um jogador
O single player SHALL ser executado como sessão com um único participante, que também é o host, passando pelos mesmos estados e regras das sessões multiplayer.

#### Scenario: Estados no single player
- **WHEN** um jogador conclui uma cena sozinho
- **THEN** o registro da sessão mostra a mesma sequência de estados de uma sessão multiplayer

### Requirement: RF-SES-03 Estados e transições da sessão
A sessão SHALL seguir os estados lobby, seleção de personagens, gravação, consolidação, revisão, resultados e encerrada. Um comando inválido para o estado atual MUST ser recusado com motivo e sem alterar o estado.

#### Scenario: Gravar no lobby
- **WHEN** um participante envia comando de iniciar take com a sessão no lobby
- **THEN** o comando é recusado com motivo de estado inválido e a sessão continua no lobby

### Requirement: RF-SES-04 Host autoritativo
O host SHALL ser a única fonte de verdade do estado da sessão: participantes enviam comandos e aplicam somente os eventos confirmados pelo host. O estado visto por cada participante MUST convergir para o estado do host.

#### Scenario: Comandos concorrentes
- **WHEN** dois participantes pedem o mesmo personagem quase ao mesmo tempo
- **THEN** o host aceita um único pedido e todos os participantes passam a ver o mesmo dono do personagem

### Requirement: RF-SES-05 Atribuição de personagens
Cada personagem SHALL ter no máximo um jogador, e um jogador SHALL poder ter vários personagens. A gravação MUST começar apenas quando todos os personagens da cena estiverem atribuídos ou marcados pelo host como fora da sessão.

#### Scenario: Personagem sem dono
- **WHEN** o host tenta iniciar a gravação com um personagem sem jogador e não marcado como fora da sessão
- **THEN** a gravação não começa e o host vê qual personagem falta atribuir

### Requirement: RF-SES-06 Independência de transporte
O núcleo de sessão SHALL depender apenas de um canal de mensagens ordenadas e confiáveis e de um canal de transferência de arquivos. A mesma suíte de testes de contrato MUST passar com o transporte local e com o transporte LAN.

#### Scenario: Suíte de contrato
- **WHEN** a suíte de contrato de sessão é executada contra o transporte local e contra o transporte LAN
- **THEN** todos os casos passam nos dois transportes

### Requirement: RF-SES-07 Protocolo versionado
Mensagens de sessão SHALL levar a versão do protocolo. Participantes com versão incompatível MUST ser recusados na entrada com mensagem que informe as duas versões.

#### Scenario: Versões diferentes
- **WHEN** um participante com protocolo versão 2 tenta entrar em sala de host com versão 3
- **THEN** a entrada é recusada e a mensagem mostra a versão do host e a do participante

### Requirement: RF-SES-08 Entrega confirmada de takes ao host
Cada take de participante SHALL ser enviado ao host com identificador e verificação de integridade. Um take MUST ser considerado entregue apenas após o host confirmar o recebimento íntegro; entregas que falharem MUST ser repetidas.

#### Scenario: Arquivo corrompido em trânsito
- **WHEN** o host recebe um take cuja verificação de integridade falha
- **THEN** o host não confirma a entrega e o participante reenvia o take

### Requirement: RF-SES-09 Consolidação no host
O host SHALL consolidar o projeto da sessão com os takes ativos de todos os participantes quando todos confirmarem que terminaram ou quando o host encerrar a gravação, caso em que falas sem take entregue MUST ficar marcadas como vazias.

#### Scenario: Host encerra com fala pendente
- **WHEN** o host encerra a gravação com uma fala sem take entregue
- **THEN** o projeto consolidado marca essa fala como vazia e a sessão segue para revisão

### Requirement: RF-SES-10 Revisão sobre o projeto consolidado
No multiplayer, a edição na fase de revisão SHALL ser feita pelo host sobre o projeto consolidado, e o resultado final MUST ser calculado a partir desse projeto.

#### Scenario: Ajuste do host antes do resultado
- **WHEN** o host move um take de um participante durante a revisão e conclui
- **THEN** a pontuação final usa a posição ajustada

### Requirement: RF-SES-11 Saída de participante
Se um participante sair durante a sessão, o host SHALL manter os takes já entregues, liberar os personagens desse participante para reatribuição e permitir continuar a sessão.

#### Scenario: Participante sai na gravação
- **WHEN** um participante sai com dois takes entregues e três falas pendentes
- **THEN** os dois takes continuam no projeto do host e seus personagens ficam disponíveis para reatribuição

### Requirement: RF-SES-12 Registro de eventos da sessão
O sistema SHALL registrar em log local os comandos e eventos de cada sessão com carimbo de tempo, para diagnóstico, sem gravar áudio no log.

#### Scenario: Log após sessão
- **WHEN** uma sessão termina
- **THEN** o log local contém a sequência de estados, comandos recusados e entregas de takes dessa sessão
