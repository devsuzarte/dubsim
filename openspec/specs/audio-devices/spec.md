# audio-devices Specification

## Purpose

Garante que cada jogador configure e use seus próprios dispositivos de entrada e saída de áudio no Windows, com teste, calibração de latência e tratamento de conexão e remoção de dispositivos, inclusive com dois jogadores no mesmo computador.

## Requirements

### Requirement: RF-AUD-01 Listagem de dispositivos
O sistema SHALL listar os dispositivos de entrada e de saída de áudio disponíveis com o nome exibido pelo Windows e indicar qual é o padrão do sistema.

#### Scenario: Microfone USB e headset conectados
- **WHEN** o computador tem microfone USB, headset e áudio integrado e o jogador abre a configuração de áudio
- **THEN** os três aparecem na lista com seus nomes e o padrão do sistema vem marcado

### Requirement: RF-AUD-02 Dispositivos por jogador lembrados entre sessões
Cada perfil de jogador SHALL ter dispositivo de entrada e de saída próprios. A escolha MUST ser lembrada entre sessões pela identificação do dispositivo e, se ele não estiver presente, o sistema MUST usar o padrão do sistema e avisar o jogador.

#### Scenario: Dispositivo lembrado
- **WHEN** o jogador escolhe o microfone USB, fecha e reabre o aplicativo
- **THEN** o microfone USB continua selecionado no perfil dele

#### Scenario: Dispositivo ausente
- **WHEN** o microfone salvo no perfil não está conectado ao abrir o aplicativo
- **THEN** o sistema seleciona o microfone padrão e mostra aviso indicando a troca

### Requirement: RF-AUD-03 Teste de microfone
O sistema SHALL oferecer medidor de nível em tempo real e gravação de teste de até 5 segundos com reprodução, e MUST avisar quando o nível estiver baixo demais ou saturando.

#### Scenario: Saturação no teste
- **WHEN** o jogador fala alto o bastante para atingir o nível máximo durante o teste
- **THEN** o medidor indica saturação e o sistema recomenda reduzir o ganho ou afastar o microfone

### Requirement: RF-AUD-04 Desconexão e conexão a quente
Se o dispositivo de entrada em uso for desconectado, o sistema SHALL encerrar o take em curso preservando o áudio já capturado, avisar o jogador e permitir escolher outro dispositivo sem reiniciar. Um dispositivo conectado depois da abertura MUST aparecer na lista sem reiniciar.

#### Scenario: Microfone removido durante o take
- **WHEN** o microfone USB é desconectado no meio de um take
- **THEN** o take é encerrado, o áudio capturado até ali fica salvo como take incompleto e o jogador escolhe outro dispositivo sem reiniciar

#### Scenario: Microfone conectado depois
- **WHEN** um headset é conectado com o aplicativo aberto
- **THEN** ele aparece na lista de dispositivos em até 5 segundos

### Requirement: RF-AUD-05 Compensação e calibração de latência
O sistema SHALL compensar a latência de entrada e de saída ao posicionar cada take no tempo da cena e SHALL oferecer calibração assistida por dispositivo, cujo resultado MUST ficar salvo no perfil do jogador.

#### Scenario: Calibração salva
- **WHEN** o jogador conclui a calibração do seu microfone e fone
- **THEN** o valor medido fica salvo no perfil e é aplicado aos próximos takes gravados com esse par de dispositivos

### Requirement: RNF-AUD-06 Precisão de sincronia do take
Com dispositivos calibrados, a diferença entre a posição do take na cena e o instante real em que o som chegou ao microfone MUST ser de no máximo 20 ms.

#### Scenario: Teste de impulso em loopback
- **WHEN** um impulso sonoro é emitido em instante conhecido da cena e captado pelo microfone calibrado
- **THEN** o take registra o impulso a no máximo 20 ms do instante esperado

### Requirement: RF-AUD-07 Formato de captura sem perdas
Os takes SHALL ser armazenados em áudio PCM sem perdas, mono, com taxa de amostragem de no mínimo 44,1 kHz.

#### Scenario: Arquivo do take
- **WHEN** um take é concluído
- **THEN** o arquivo armazenado é PCM mono sem compressão com pelo menos 44,1 kHz

### Requirement: RF-AUD-08 Aviso de retorno pelo alto-falante
Quando a saída do jogador for alto-falante e não fone de ouvido, o sistema SHALL avisar que o áudio da cena pode vazar para o microfone e recomendar fones. O jogador MUST poder dispensar o aviso confirmando que usa fones.

#### Scenario: Saída em alto-falante
- **WHEN** o jogador seleciona o alto-falante integrado como saída e inicia a gravação
- **THEN** o sistema exibe a recomendação de usar fones, com a opção "Estou usando fones"
