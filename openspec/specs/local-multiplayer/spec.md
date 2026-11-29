# local-multiplayer Specification

## Purpose

Define o multiplayer com dois jogadores no mesmo computador: perfis, seleção de personagens, áudio por jogador, gravação individual e alternância ou divisão do controle.

## Requirements

### Requirement: RF-LOC-01 Sessão local com dois jogadores
O sistema SHALL permitir criar sessão local com dois jogadores no mesmo computador, cada um usando um perfil local ou o modo convidado.

#### Scenario: Perfil e convidado
- **WHEN** um jogador entra com seu perfil e o outro como convidado
- **THEN** a sessão local é criada com os dois participantes identificados por nome e cor

### Requirement: RF-LOC-02 Seleção de personagens na mesma tela
Os dois jogadores SHALL escolher personagens na mesma tela, com cor e rótulo de jogador em cada personagem escolhido, seguindo as regras de atribuição do núcleo de sessão.

#### Scenario: Dividir personagens
- **WHEN** o jogador 1 escolhe a personagem A e o jogador 2 escolhe o personagem B
- **THEN** cada personagem aparece marcado com a cor e o nome do seu jogador

### Requirement: RF-LOC-03 Áudio por jogador no mesmo computador
Cada jogador SHALL escolher seu dispositivo de entrada e de saída. O sistema MUST permitir que os dois usem o mesmo microfone, gravando um de cada vez.

#### Scenario: Um microfone para dois
- **WHEN** os dois jogadores escolhem o mesmo microfone
- **THEN** a sessão funciona e cada fala é gravada com esse microfone na vez do jogador dono do personagem

### Requirement: RF-LOC-04 Gravação individual por vez
A gravação SHALL seguir a ordem do roteiro. Na fala de um personagem do jogador X, o sistema MUST anunciar a vez do jogador X com nome e cor, usar os dispositivos de X e registrar o take como de X.

#### Scenario: Troca de vez
- **WHEN** a próxima fala pertence ao personagem do jogador 2
- **THEN** a tela anuncia a vez do jogador 2 e o take é gravado com o microfone dele

### Requirement: RF-LOC-05 Alternância ou divisão do controle
O sistema SHALL oferecer dois modos de controle: compartilhado, em que um único conjunto de controles passa para o jogador da vez, e dividido, em que cada jogador tem teclas ou controle de jogo próprios. No modo dividido, comandos de gravação fora da vez MUST ser ignorados com indicação visual.

#### Scenario: Comando fora da vez
- **WHEN** no modo dividido o jogador 1 aciona gravar durante a vez do jogador 2
- **THEN** nada é gravado e a tela indica que é a vez do jogador 2

### Requirement: RF-LOC-06 Falas sobrepostas
Quando falas de jogadores diferentes se sobrepuserem no tempo, o sistema SHALL gravá-las em takes separados, um de cada vez, e a montagem MUST combinar os takes nas suas posições originais.

#### Scenario: Diálogo sobreposto
- **WHEN** a fala do jogador 1 vai de 00:20 a 00:24 e a do jogador 2 de 00:23 a 00:26
- **THEN** cada fala é gravada em sua vez e a montagem toca as duas vozes sobrepostas entre 00:23 e 00:24

### Requirement: RF-LOC-07 Resultado e progressão por jogador
Ao fim da sessão local, cada jogador SHALL ver sua nota individual e a nota da dupla, e a progressão e o histórico MUST ser gravados no perfil de cada jogador com perfil.

#### Scenario: Progresso separado
- **WHEN** uma sessão local termina com dois perfis
- **THEN** cada perfil recebe no histórico a própria nota e a experiência correspondente
