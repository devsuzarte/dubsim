## MODIFIED Requirements

### Requirement: RF-SCO-06 Perfis locais
O sistema SHALL permitir vários perfis de jogador no mesmo computador, cada um com nome, foto, dispositivos de áudio e histórico próprios, além de um modo convidado que não registra histórico. O primeiro perfil SHALL nascer com um nome genérico ("Dublador" e quatro dígitos). O jogador SHALL poder mudar o nome (1 a 40 caracteres) e escolher uma foto PNG, JPG, WEBP ou GIF de até 4 MB, ou tirá-la; a interface MUST mostrar o nome do jogador e a foto (ou as iniciais) e MUST NOT mostrar nível nem XP.

#### Scenario: Convidado
- **WHEN** um convidado conclui uma cena
- **THEN** o resultado é exibido mas nenhum perfil recebe histórico

#### Scenario: Foto grande demais
- **WHEN** o jogador escolhe um GIF de 6 MB como foto
- **THEN** a foto é recusada com o aviso do limite de 4 MB e a foto atual continua

#### Scenario: Mudar o nome
- **WHEN** o jogador clica no perfil, escreve "Benjamin" e salva
- **THEN** o topo da tela inicial e a sala passam a mostrar "Benjamin"

## REMOVED Requirements

### Requirement: RF-SCO-07 Progressão
**Reason**: Pedido de 01/12/2026: tirar o sistema de nível da interface.
**Migration**: O núcleo de pontuação continua calculando a experiência para compatibilidade dos arquivos de perfil, mas nenhuma tela mostra nível, XP ou o que foi liberado.
