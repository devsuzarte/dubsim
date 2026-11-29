# lan-multiplayer Specification

## Purpose

Define o multiplayer em rede local: criação e descoberta de salas, entrada de participantes, sincronização da sessão, gravação individual em cada computador, envio das gravações ao host e consolidação dos resultados.

## Requirements

### Requirement: RF-LAN-01 Criar sala
O host SHALL criar sala informando nome, cena e limite de participantes entre 2 e 4, e a sala MUST ser anunciada na rede local enquanto estiver no lobby.

#### Scenario: Sala anunciada
- **WHEN** o host cria a sala "Estúdio do Ben" para a cena X com limite 3
- **THEN** a sala aparece para outros computadores da mesma rede com nome, cena e vagas

### Requirement: RF-LAN-02 Descobrir salas e entrar
O participante SHALL ver as salas anunciadas na mesma sub-rede em até 5 segundos e poder entrar por endereço e porta digitados quando a descoberta não funcionar, como em redes virtuais.

#### Scenario: Entrada por endereço
- **WHEN** o participante digita o endereço e a porta do host numa rede em que o anúncio não chega
- **THEN** ele entra na sala normalmente

### Requirement: RF-LAN-03 Mesma cena instalada
A entrada na sala SHALL exigir que o participante tenha a cena da sala instalada com o mesmo identificador e versão. Caso contrário, a entrada MUST ser recusada informando qual cena e versão faltam.

#### Scenario: Versão diferente da cena
- **WHEN** o participante tem a versão 1 da cena e a sala usa a versão 2
- **THEN** a entrada é recusada e a mensagem informa a versão necessária

### Requirement: RF-LAN-04 Sincronização do estado da sessão
Participantes, personagens, estado da sessão e progresso de gravação de cada participante SHALL ser refletidos em todos os computadores em até 1 segundo em rede local sem sobrecarga.

#### Scenario: Escolha de personagem refletida
- **WHEN** um participante escolhe um personagem
- **THEN** em até 1 segundo o host e os demais participantes veem o personagem com o nome dele

### Requirement: RF-LAN-05 Gravação individual em cada computador
Cada participante SHALL gravar as falas dos seus personagens no próprio computador, com reprodução local da cena e seus dispositivos. A latência de rede MUST NOT alterar a posição dos takes no tempo da cena.

#### Scenario: Rede com atraso
- **WHEN** a rede tem 150 ms de atraso entre participante e host durante as gravações
- **THEN** os takes chegam ao host com as mesmas posições registradas no computador do participante

### Requirement: RF-LAN-06 Envio automático das gravações ao host
O take ativo de cada fala SHALL ser enviado ao host automaticamente, com progresso visível ao participante e ao host. Após uma reconexão, o envio MUST continuar sem reenviar takes já confirmados.

#### Scenario: Envio após reconexão
- **WHEN** o participante perde a conexão com três takes confirmados e dois pendentes e depois reconecta
- **THEN** apenas os dois takes pendentes são enviados

### Requirement: RF-LAN-07 Resultados distribuídos
Após a consolidação e a revisão, o host SHALL calcular a pontuação e enviar a todos os participantes os resultados e a trilha de vozes mixada, para que cada um assista à estreia no próprio computador.

#### Scenario: Estreia em todos os computadores
- **WHEN** o host conclui a revisão
- **THEN** cada participante recebe as notas e consegue assistir à dublagem completa sincronizada com o vídeo local

### Requirement: RF-LAN-08 Queda e reentrada de participante
Um participante que perder a conexão SHALL poder reentrar na mesma sessão em até 2 minutos mantendo seus personagens e takes entregues. Takes ainda não enviados MUST permanecer no disco do participante e ser enviados na reentrada.

#### Scenario: Reentrada dentro do prazo
- **WHEN** um participante cai na gravação e reentra após 40 segundos
- **THEN** ele volta com os mesmos personagens e continua da fala em que parou

### Requirement: RF-LAN-09 Queda do host
Se o host sair ou perder a conexão, os participantes SHALL ser avisados e os takes gravados por eles MUST permanecer salvos localmente. No MVP, a sessão MUST NOT continuar sem o host.

#### Scenario: Host fecha o aplicativo
- **WHEN** o host fecha o aplicativo durante a gravação
- **THEN** cada participante vê o aviso de fim da sessão e encontra seus takes salvos em um projeto local

### Requirement: RF-LAN-10 Remover participante
O host SHALL poder remover um participante da sala, liberando seus personagens, e o participante removido MUST ser informado.

#### Scenario: Remoção no lobby
- **WHEN** o host remove um participante no lobby
- **THEN** o participante vê a mensagem de remoção e seus personagens ficam livres

### Requirement: RNF-LAN-11 Rede local sem configuração de roteador
O multiplayer LAN SHALL funcionar em rede cabeada ou Wi-Fi da mesma sub-rede sem configuração de roteador e sem internet, usando porta padrão configurável nas opções.

#### Scenario: Wi-Fi doméstico
- **WHEN** três computadores no mesmo Wi-Fi doméstico, sem internet, jogam uma sessão
- **THEN** a sessão é concluída sem alterar configurações do roteador

### Requirement: RNF-LAN-12 Tempo de consolidação
Em uma cena de até 3 minutos com 4 participantes, a consolidação no host SHALL terminar em até 10 segundos após a última entrega confirmada.

#### Scenario: Cena de 3 minutos
- **WHEN** o último dos 4 participantes tem sua entrega confirmada
- **THEN** o host entra na revisão em até 10 segundos
