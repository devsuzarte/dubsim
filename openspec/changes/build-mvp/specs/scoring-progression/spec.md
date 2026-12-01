## MODIFIED Requirements

### Requirement: RF-SCO-06 Perfis locais
O sistema SHALL permitir vários perfis de jogador no mesmo computador, cada um com nome, foto, dispositivos de áudio e histórico próprios, além de um modo convidado que não registra histórico. O primeiro perfil SHALL nascer com um nome genérico ("Dublador" e quatro dígitos), que o jogador SHALL poder mudar (1 a 40 caracteres). A interface MUST mostrar o nome e a foto (ou as iniciais) e MUST NOT mostrar nível nem XP.

#### Scenario: Convidado
- **WHEN** um convidado conclui uma cena
- **THEN** o resultado é exibido mas nenhum perfil recebe histórico

#### Scenario: Mudar o nome
- **WHEN** o jogador abre o perfil, escreve "Benjamin" e salva
- **THEN** a tela inicial e a sala passam a mostrar "Benjamin"

## ADDED Requirements

### Requirement: RF-SCO-10 Foto do perfil com recorte
O jogador SHALL escolher uma foto PNG, JPG, WEBP ou GIF de até 10 MB e ajustá-la antes de salvar: mover, dar zoom, girar de 90 em 90 graus e recortar no círculo. GIF MUST continuar animado. A original SHALL ficar guardada para ajustar o recorte de novo, e a interface MUST NOT oferecer "Tirar foto".

#### Scenario: Foto grande demais
- **WHEN** o jogador escolhe um GIF de 12 MB como foto
- **THEN** a foto é recusada com o aviso do limite de 10 MB e a foto atual continua

#### Scenario: Recortar e girar
- **WHEN** o jogador escolhe uma foto deitada, gira uma vez para a direita, dá zoom e confirma
- **THEN** o perfil passa a mostrar o recorte girado, em 256 × 256

## REMOVED Requirements

### Requirement: RF-SCO-07 Progressão
**Reason**: Pedido de 01/12/2026: tirar o sistema de nível da interface.
**Migration**: O núcleo de pontuação continua calculando a experiência para compatibilidade dos arquivos de perfil, mas nenhuma tela mostra nível, XP ou o que foi liberado.
