## MODIFIED Requirements

### Requirement: RF-DUB-01 Pacote de cena dublável
O sistema SHALL abrir cenas compostas por vídeo, trilha de música e efeitos sem vozes (M&E), roteiro de falas (personagem, início, fim e texto) e, opcionalmente, trilha de vozes originais usada como guia. Cada pacote MUST ter identificador e versão. Uma cena SHALL também poder vir de um projeto criado a partir de MP4 importado (RF-DUB-11).

#### Scenario: Cena válida
- **WHEN** o jogador abre uma cena com vídeo, M&E e roteiro válidos
- **THEN** o Estúdio mostra a lista de personagens e falas da cena

#### Scenario: Cena de MP4 importado
- **WHEN** o jogador abre no Estúdio um projeto importado de MP4 com personagens e falas marcadas
- **THEN** o Estúdio mostra os personagens e as falas desse projeto

## ADDED Requirements

### Requirement: RF-DUB-11 Cena a partir de MP4 importado
O sistema SHALL permitir criar uma cena dublável a partir de um MP4 escolhido pelo jogador: o vídeo vira a camada principal, o áudio do MP4 vira a camada "Áudio original" e o jogador marca personagens e falas no editor. A cena MUST ser recusada no Estúdio enquanto não tiver ao menos um personagem com uma fala válida, informando o que falta.

#### Scenario: Importar e jogar
- **WHEN** o jogador importa um MP4, cria o personagem "Capitã" e marca uma fala dela
- **THEN** o Estúdio abre a cena com a Capitã e essa fala

#### Scenario: Sem falas marcadas
- **WHEN** o jogador tenta ir ao Estúdio com um projeto importado sem falas
- **THEN** o sistema não abre a gravação e informa que é preciso marcar ao menos uma fala
