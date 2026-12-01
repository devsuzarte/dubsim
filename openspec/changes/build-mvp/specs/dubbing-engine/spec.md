## MODIFIED Requirements

### Requirement: RF-DUB-04 Reprodução para gravação
Durante um take, o sistema SHALL reproduzir o vídeo sincronizado e, por padrão, a voz guia: só a camada A0 (áudio original), apenas durante a fala do jogador. O Estúdio SHALL ter um botão de ícone para ligar ou desligar a voz guia; desligada, tocam as camadas A1+ (instrumental, playbacks). O Estúdio SHALL recomendar fones de ouvido quando a guia estiver ligada, e o jogador SHALL poder ouvir o trecho original antes de gravar.

#### Scenario: Voz guia ligada por padrão
- **WHEN** um take é iniciado sem mexer no botão da voz guia
- **THEN** o jogador ouve o A0 do trecho da fala dele, com o vídeo sincronizado, e não ouve as camadas A1+

#### Scenario: Voz original desligada no take
- **WHEN** o jogador desliga a voz guia e inicia um take
- **THEN** ouve as camadas A1+ e o vídeo sincronizado, sem o A0

#### Scenario: Ensaio com guia
- **WHEN** o jogador aciona "Ouvir trecho" antes de gravar
- **THEN** o trecho da fala é reproduzido com o A0 e nada é gravado

### Requirement: RF-DUB-01 Pacote de cena dublável
O sistema SHALL abrir cenas compostas por vídeo, trilha de música e efeitos sem vozes (M&E), roteiro de falas (personagem, início, fim e texto) e, opcionalmente, trilha de vozes originais usada como guia. Cada pacote MUST ter identificador e versão. Uma cena SHALL também poder vir de um projeto criado a partir de MP4 importado (RF-DUB-11).

#### Scenario: Cena válida
- **WHEN** o jogador abre uma cena com vídeo, M&E e roteiro válidos
- **THEN** o Estúdio mostra a lista de personagens e falas da cena

#### Scenario: Cena de MP4 importado
- **WHEN** o jogador abre no Estúdio um projeto importado de MP4 com personagens e falas marcadas
- **THEN** o Estúdio mostra os personagens e as falas desse projeto

## ADDED Requirements

### Requirement: RF-DUB-12 Cada rodada começa do zero
Ao começar uma nova dublagem da cena (sozinho ou com amigos), o sistema SHALL descartar os takes da rodada anterior e apagar os arquivos deles, mantendo a edição da cena. Dentro da mesma rodada, regravar uma fala continua possível (RF-DUB-07).

#### Scenario: Dublar de novo
- **WHEN** o jogador termina uma cena e aciona "Dublar de novo"
- **THEN** o Estúdio abre com 0% concluído e nenhuma fala tem take

#### Scenario: Edição preservada
- **WHEN** o jogador começa uma nova rodada numa cena que ele editou
- **THEN** camadas, cortes e falas marcadas continuam iguais

### Requirement: RF-DUB-11 Cena a partir de MP4 importado
O sistema SHALL permitir criar uma cena dublável a partir de um MP4 escolhido pelo jogador: o vídeo vira a camada principal, o áudio do MP4 vira a camada "Áudio original" e o jogador marca personagens e falas no editor. A cena MUST ser recusada no Estúdio enquanto não tiver ao menos um personagem com uma fala válida, informando o que falta.

#### Scenario: Importar e jogar
- **WHEN** o jogador importa um MP4, cria o personagem "Capitã" e marca uma fala dela
- **THEN** o Estúdio abre a cena com a Capitã e essa fala

#### Scenario: Sem falas marcadas
- **WHEN** o jogador tenta ir ao Estúdio com um projeto importado sem falas
- **THEN** o sistema não abre a gravação e informa que é preciso marcar ao menos uma fala
