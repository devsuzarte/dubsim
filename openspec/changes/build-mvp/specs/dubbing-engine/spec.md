## MODIFIED Requirements

### Requirement: RF-DUB-04 Reprodução para gravação
Ao chegar numa fala (ao entrar no Estúdio ou trocar de fala), o sistema SHALL tocar sozinho o trecho original da fala, para o jogador ouvir antes de dublar. Durante a gravação ou a regravação, o sistema SHALL reproduzir o vídeo sincronizado e, com a voz guia ligada (padrão), só a camada A0; desligada, as camadas A1+. Nenhuma gravação anterior (do jogador ou de outros) MUST tocar enquanto ele grava ou ensaia. O Estúdio SHALL recomendar fones de ouvido com a guia ligada.

#### Scenario: Voz guia ligada por padrão
- **WHEN** um take é iniciado sem mexer no botão da voz guia
- **THEN** o jogador ouve o A0 da cena original com o vídeo sincronizado, e não ouve as camadas A1+

#### Scenario: Voz original desligada no take
- **WHEN** o jogador desliga a voz guia e inicia um take
- **THEN** ouve as camadas A1+ e o vídeo sincronizado, sem o A0 e sem gravações

#### Scenario: Regravar
- **WHEN** o jogador regrava uma fala ao lado de outra que um amigo já dublou
- **THEN** ele ouve a voz original nos dois trechos, não a do amigo

#### Scenario: Ensaio com guia
- **WHEN** o jogador aciona "Ouvir trecho" antes de gravar
- **THEN** o trecho da fala é reproduzido com o A0 da cena original e nada é gravado

#### Scenario: Trecho ao trocar de fala
- **WHEN** o jogador avança para a próxima fala
- **THEN** o trecho original dessa fala toca sozinho, sem gravar nada

### Requirement: RF-DUB-13 Ouvir minha voz
O botão "Ouvir minha voz" SHALL tocar só a gravação da fala atual, a mais recente do jogador, sem a cena original, sem as camadas A1+ e sem as gravações de outras falas ou de outros jogadores. A cena com todas as vozes juntas SHALL tocar só na estreia (e no "Assistir" do Estúdio).

#### Scenario: Só o meu trecho
- **WHEN** o jogador grava a fala 3 e aciona "Ouvir minha voz"
- **THEN** toca só a gravação da fala 3 que ele acabou de fazer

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

### Requirement: RF-DUB-14 Ouvir o original ou o instrumental
O Estúdio SHALL oferecer a escolha "Original" (a voz original toca, para cantar junto) ou "Instrumental" (só as camadas A1, A2…, sem a voz original) para o "Ouvir trecho" e para a gravação. A escolha fica guardada neste PC; sem instrumental na cena, "Instrumental" MUST ficar desabilitado.

#### Scenario: Gravar ouvindo só o instrumental
- **WHEN** o jogador escolhe "Instrumental" e grava a fala
- **THEN** o take é gravado tocando só o instrumental, sem a voz original
