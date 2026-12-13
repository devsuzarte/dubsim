## MODIFIED Requirements

### Requirement: RF-EDT-01 Estrutura da timeline
A timeline SHALL mostrar, de cima para baixo: o vídeo principal (V1), com miniaturas; a camada A0 "Áudio original" com o áudio do vídeo; as camadas F de falas, uma por personagem (F1, F2…); e as camadas A1, A2… de instrumental, playbacks, efeitos e partes do original. As camadas F MUST conter só marcações de fala (início, fim, personagem e texto), sem áudio: a voz guia sai do A0. A timeline MUST NOT mostrar takes: gravações são do Estúdio.

#### Scenario: Cena com três personagens
- **WHEN** o editor é aberto para uma cena com três personagens e um instrumental
- **THEN** a timeline exibe V1, A0, três camadas F com as marcações de fala e a camada A1 do instrumental, sem faixa de takes

#### Scenario: Projeto recém-importado
- **WHEN** o editor é aberto logo após importar um MP4
- **THEN** a timeline exibe o vídeo no topo e a camada A0 "Áudio original" com o áudio inteiro do MP4

### Requirement: RF-EDT-09 Conjunto fechado de ferramentas
No MVP, o editor SHALL oferecer apenas: selecionar, cortar, dividir, aparar e excluir clipes de áudio; camadas, faixas extras e personagens (criar, renomear, excluir); volume, mudo e solo; efeitos de voz; marcar falas; zoom; desfazer e refazer; salvar; exportar; ajuda. O editor MUST NOT oferecer edição de vídeo, efeitos de vídeo, cor, keyframes nem multicâmera.

#### Scenario: Menu do editor
- **WHEN** o usuário abre os menus e o painel de ferramentas do editor
- **THEN** só aparecem as ferramentas listadas neste requisito

#### Scenario: Vídeo sem corte
- **WHEN** o usuário usa a ferramenta de cortar sobre a camada de vídeo
- **THEN** nada é cortado e o editor indica que o vídeo não é editável no MVP

## ADDED Requirements

### Requirement: RF-EDT-10 Importar MP4
O editor SHALL criar um projeto a partir de um arquivo MP4 escolhido pelo usuário, copiando o vídeo para a pasta do projeto e extraindo o áudio para a camada "Áudio original", com indicação de progresso. Arquivo sem vídeo, corrompido ou em formato não suportado MUST ser recusado com o motivo, sem fechar o aplicativo.

#### Scenario: Importação bem-sucedida
- **WHEN** o usuário escolhe um MP4 com vídeo e áudio
- **THEN** o projeto é criado com o vídeo no topo e o áudio na camada "Áudio original"

#### Scenario: Arquivo inválido
- **WHEN** o usuário escolhe um arquivo que não é um vídeo válido
- **THEN** o editor informa que o arquivo não pôde ser lido e nenhum projeto é criado

### Requirement: RF-EDT-11 Cortar e dividir clipe de áudio
O usuário SHALL poder dividir um clipe de áudio em dois no cursor ou no ponto clicado com a ferramenta de cortar. A divisão MUST preservar o áudio de origem, de modo que juntar os pedaços pelo desfazer reproduza exatamente o clipe original.

#### Scenario: Dividir no cursor
- **WHEN** o cursor está em 00:12 sobre um clipe e o usuário aciona "Dividir no cursor"
- **THEN** o clipe vira dois, um terminando e outro começando em 00:12, sem mudança no som

### Requirement: RF-EDT-12 Tipos de camada de áudio
Cada camada de áudio SHALL ser A0 (áudio original, a voz guia) ou A1+ (instrumental, playback, efeitos ou partes do original), e o usuário SHALL poder trocar o tipo e mover clipes entre camadas. Na dublagem, com a voz guia ligada, o jogador MUST ouvir só o A0 (apenas durante a fala dele); com a voz guia desligada, só as camadas A1+. O vídeo final MUST NOT ter o A0: tocam as camadas A1+ e as vozes gravadas.

#### Scenario: Guia ligada
- **WHEN** o jogador grava uma fala com a voz guia ligada
- **THEN** ele ouve o trecho do A0 dessa fala e não ouve as camadas A1+

#### Scenario: Vídeo final
- **WHEN** a cena dublada é exportada ou exibida na estreia
- **THEN** o A0 não toca; tocam o instrumental (A1+) e as vozes dos jogadores

### Requirement: RF-EDT-13 Excluir clipe e camada
O usuário SHALL poder excluir um clipe ou uma camada de áudio inteira. A exclusão MUST poder ser desfeita e MUST NOT apagar arquivos de origem nem takes do disco.

#### Scenario: Desfazer exclusão de camada
- **WHEN** o usuário exclui a camada "Piloto" e pressiona Ctrl+Z
- **THEN** a camada volta com os mesmos clipes e volume

### Requirement: RF-EDT-14 Marcar falas
O usuário SHALL marcar falas com a ferramenta Fala (F): clica no ponto de início numa camada, clica no ponto de fim, pode arrastar os dois pontos para ajustar e confirma com Enter, escolhendo o personagem (qualquer um da lista ou um novo criado ali) e o texto opcional. A marcação MUST NOT mexer no áudio. Uma fala MUST NOT terminar antes de começar nem passar do fim do vídeo.

#### Scenario: Marcar fala por dois cliques
- **WHEN** o usuário, com a ferramenta Fala, clica em 00:05 e em 00:08 no A0, pressiona Enter e escolhe "Capitã"
- **THEN** a camada F da Capitã ganha a fala de 00:05 a 00:08 e o A0 continua inteiro

#### Scenario: Qualquer personagem
- **WHEN** a cena tem "Ogro" e "Cavaleira" e o usuário escolhe "Cavaleira" na confirmação
- **THEN** a fala é da Cavaleira

#### Scenario: Fala além do vídeo
- **WHEN** o usuário tenta marcar uma fala que termina depois do fim do vídeo
- **THEN** a marcação é recusada com a indicação do limite

### Requirement: RF-EDT-15 Zoom, navegação e área das faixas
O editor SHALL oferecer zoom da timeline (botões e Alt + roda do mouse, entre 1x e 40x), rolagem lateral com Ctrl + roda e vertical com Shift + roda, desfazer e refazer na barra acima das faixas, e uma divisória arrastável que aumenta ou diminui a altura da área das faixas. Play/pausa, voltar/avançar 10 s e o tempo atual SHALL ficar no canto direito dessa barra.

#### Scenario: Zoom para seleção precisa
- **WHEN** o usuário segura Alt e gira a roda sobre a timeline
- **THEN** a escala de tempo aumenta ou diminui e o ponto sob o mouse continua visível

#### Scenario: Faixas mais altas
- **WHEN** o usuário arrasta a divisória entre o vídeo e as faixas para cima
- **THEN** a área das faixas cresce e o vídeo diminui, mantendo a proporção

### Requirement: RF-EDT-16 Ferramentas por clique e popups
As ferramentas do editor (selecionar V, cortar C, fala F, dividir S, excluir Del, volume G, efeito E, propriedades P) SHALL aparecer como ícones acima das faixas; o usuário escolhe a ferramenta e clica na faixa para agir (a tesoura divide o clipe ou a fala no ponto clicado; a lixeira exclui o que foi clicado). Clicar numa faixa com a ferramenta de seleção MUST NOT abrir popup: propriedades, mídia, personagens e exportar abrem só pelos botões. Popups MUST ficar acima de clipes e faixas.

#### Scenario: Tesoura na fala
- **WHEN** o usuário escolhe a tesoura e clica no meio de uma fala de 00:04 a 00:08, em 00:06
- **THEN** a fala vira duas, de 00:04 a 00:06 e de 00:06 a 00:08, do mesmo personagem

#### Scenario: Clique sem popup
- **WHEN** o usuário clica num clipe com a ferramenta de seleção
- **THEN** o clipe fica selecionado e nenhum popup abre

### Requirement: RF-EDT-17 Recuperar parte do corte pela borda
Depois de dividir e excluir um trecho, o usuário SHALL poder arrastar a borda esquerda ou direita de um clipe de áudio para fora, recuperando o áudio original que tinha sido cortado (aparo não destrutivo, como no Audacity). O arraste MUST parar no começo ou no fim do arquivo de origem, no clipe vizinho da mesma camada e nos limites da cena, mostrando a onda do trecho recuperado durante o arraste.

#### Scenario: Recuperar um segundo
- **WHEN** o usuário corta o trecho de 12 s a 15 s e arrasta a borda direita do primeiro pedaço 1 s para a direita
- **THEN** o primeiro pedaço passa a tocar o áudio original até 13 s

#### Scenario: Vizinho no caminho
- **WHEN** o usuário arrasta a borda até encostar no clipe seguinte
- **THEN** a borda para no início do clipe seguinte, sem sobrepor

### Requirement: RF-EDT-18 A fala é uma marcação na camada do personagem
Cada personagem SHALL ter uma camada F, acima das camadas A1+. Cada marcação numa camada F SHALL ser uma fala: com a ferramenta de seleção, arrastar a marcação muda o tempo da fala e arrastar as bordas muda início e fim; excluí-la exclui a fala e os takes dela. Falas de personagens diferentes MAY se sobrepor no tempo.

#### Scenario: Mover a fala
- **WHEN** o usuário arrasta a marcação da fala do Ogro de 00:04 para 00:03,5
- **THEN** a fala do Ogro passa a começar em 00:03,5 com a mesma duração e nenhum áudio muda

### Requirement: RF-EDT-19 Faixa de áudio extra
O editor SHALL adicionar uma faixa de áudio de outro arquivo (MP3, WAV, OGG, FLAC, M4A ou o áudio de um vídeo), como um instrumental, numa camada A nova com o nome do arquivo, começando em 00:00 e cortada no fim da cena. A faixa SHALL tocar no editor, na gravação (como fundo) e na exportação, e a ação MUST poder ser desfeita.

#### Scenario: Instrumental
- **WHEN** o usuário aciona "Adicionar faixa de áudio" e escolhe `instrumental.mp3`
- **THEN** aparece a camada A "instrumental" com o áudio do começo da cena

### Requirement: RF-EDT-20 Gerenciar personagens
O popup "Personagens" SHALL listar os personagens da cena com o número de falas e permitir criar, renomear e excluir. Excluir um personagem com falas SHALL pedir confirmação e excluir as falas dele, sem mexer em nenhum áudio.

#### Scenario: Excluir personagem com falas
- **WHEN** o usuário exclui o "Piloto", que tem 2 falas, e confirma
- **THEN** o Piloto e as 2 falas somem e as camadas de áudio continuam iguais

### Requirement: RF-EDT-21 Mídia do projeto
O popup "Mídia do projeto" SHALL listar os arquivos de áudio do projeto com dois botões de ícone em cada um: "Nova camada" (cria uma camada A1+ com o arquivo a partir de 00:00, cortado no fim da cena) e "Excluir mídia" (com confirmação, tira o arquivo do projeto e todos os clipes dele; camadas que ficarem vazias saem). Uma mídia usada por gravações MUST NOT ser excluída.

#### Scenario: Excluir instrumental
- **WHEN** o usuário exclui a mídia "instrumental" e confirma
- **THEN** os clipes do instrumental e a camada que ficou vazia somem, e a ação pode ser desfeita

### Requirement: RF-EDT-22 Nome do projeto no editor
O nome do projeto, no topo do editor, SHALL ser editável: clicar abre o campo, Enter ou clicar fora salva, Esc cancela. Nome vazio MUST ser recusado.

#### Scenario: Renomear no topo
- **WHEN** o usuário clica no nome, digita "Ponte final" e clica fora
- **THEN** o projeto passa a se chamar "Ponte final"

### Requirement: RF-EDT-23 Editar a fala depois de criada
O popup da fala (ferramenta Editar, ou clicar de novo numa fala já selecionada) SHALL permitir trocar o personagem (inclusive por um novo, criado ali) e o texto, salvando com "Salvar alterações" ou Enter. A altura de cada faixa (A0, F1, F2…, A1…) SHALL ser ajustável arrastando a borda de baixo do nome da faixa; duplo clique volta ao padrão, e a altura fica guardada neste PC.

#### Scenario: Trocar personagem e texto
- **WHEN** o usuário abre a Fala 1 com Editar, escolhe "Piloto", muda o texto e clica em "Salvar alterações"
- **THEN** a fala passa para a faixa F do Piloto com o texto novo, e a ação pode ser desfeita

### Requirement: RF-EDT-24 Efeito em uma fala só
Com a ferramenta Efeitos (E), clicar numa fala SHALL abrir só os efeitos daquela fala ("Efeitos desta fala"); eles valem só para a voz gravada nela e somam-se aos da faixa F. Falas curtas MUST continuar clicáveis.

#### Scenario: Reverb só na Fala 2
- **WHEN** o usuário escolhe Efeitos, clica na Fala 2 e liga o Reverb
- **THEN** só a Fala 2 ganha o reverb (`set_line_effects`), e as outras falas do personagem não mudam

## REMOVED Requirements

### Requirement: RF-EDT-03 Troca de take por fala
**Reason**: Pedido de 30/11/2026: o editor não mostra takes; cada rodada de dublagem começa do zero e o take vale só para aquela rodada.
**Migration**: A gravação e a regravação ficam no Estúdio (RF-DUB-07).

### Requirement: RF-EDT-04 Mover take
**Reason**: Pedido de 30/11/2026: o editor não mostra takes.
**Migration**: O take entra na posição gravada; o tempo da fala se ajusta movendo o clipe da fala (RF-EDT-18).

### Requirement: RF-EDT-08 Regravar a partir do editor
**Reason**: Editor e dublagem ficaram separados (RF-EXP-03).
**Migration**: Regravar fica no Estúdio.
