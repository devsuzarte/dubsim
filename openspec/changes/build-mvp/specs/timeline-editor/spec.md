## MODIFIED Requirements

### Requirement: RF-EDT-01 Estrutura da timeline
A timeline SHALL mostrar o vídeo principal na camada de cima, com miniaturas, e abaixo as camadas de áudio: "Áudio original" quando existir, uma camada por personagem, a camada de fundo (música e efeitos) e os takes, com marcadores indicando início e fim de cada fala.

#### Scenario: Cena com três personagens
- **WHEN** o editor é aberto para uma cena com três personagens e fundo separados
- **THEN** a timeline exibe o vídeo no topo, três camadas de personagem, a camada de fundo e os marcadores das falas

#### Scenario: Projeto recém-importado
- **WHEN** o editor é aberto logo após importar um MP4
- **THEN** a timeline exibe o vídeo no topo e uma camada "Áudio original" com o áudio inteiro do MP4

### Requirement: RF-EDT-09 Conjunto fechado de ferramentas
No MVP, o editor SHALL oferecer apenas: selecionar, cortar e dividir clipes de áudio, excluir clipe, criar, renomear e excluir camada de áudio, volume, mudo e solo, efeitos de voz (voice-effects), mover e aparar takes, marcar falas, desfazer e refazer, salvar, exportar e ajuda. O editor MUST NOT oferecer corte ou reordenação do vídeo, efeitos de vídeo, correção de cor, keyframes nem multicâmera. Qualquer ferramenta nova SHALL entrar por mudança de especificação.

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

### Requirement: RF-EDT-12 Camadas de áudio por personagem
O usuário SHALL poder criar camadas de áudio, definir para cada uma se é de um personagem ou de fundo, e mover clipes entre camadas. Na gravação de uma fala, a camada do personagem dessa fala MUST ficar muda; a camada de fundo MUST continuar tocando.

#### Scenario: Separar a voz da Capitã
- **WHEN** o usuário move o trecho da fala da Capitã do "Áudio original" para a camada "Capitã"
- **THEN** na gravação dessa fala o trecho não toca e o restante do áudio continua

### Requirement: RF-EDT-13 Excluir clipe e camada
O usuário SHALL poder excluir um clipe ou uma camada de áudio inteira. A exclusão MUST poder ser desfeita e MUST NOT apagar arquivos de origem nem takes do disco.

#### Scenario: Desfazer exclusão de camada
- **WHEN** o usuário exclui a camada "Piloto" e pressiona Ctrl+Z
- **THEN** a camada volta com os mesmos clipes e volume

### Requirement: RF-EDT-14 Marcar falas
O usuário SHALL poder marcar falas na timeline escolhendo personagem, início, fim e texto, e editar ou excluir marcações. Uma fala MUST NOT terminar antes de começar nem passar do fim do vídeo; fala com takes MUST NOT ser excluída sem antes remover a escolha de take.

#### Scenario: Marcar fala pela seleção
- **WHEN** o usuário seleciona de 00:05 a 00:08 na camada "Capitã" e aciona "Marcar fala"
- **THEN** uma fala da Capitã é criada de 00:05 a 00:08 e aparece nos marcadores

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

### Requirement: RF-EDT-16 Edição em popups
As ferramentas do editor (selecionar V, cortar C, dividir S, excluir Del, volume G, efeito E) SHALL aparecer como ícones acima das faixas. Propriedades de clipe ou camada, novo personagem e mídia do projeto SHALL abrir em popups, sem painel lateral fixo, para que o vídeo e as faixas ocupem a tela.

#### Scenario: Propriedades do clipe
- **WHEN** o usuário dá duplo clique num clipe ou usa as ferramentas Volume ou Efeito
- **THEN** abre um popup com volume do clipe e da camada, efeitos e marcação de fala, fechado por Esc ou pelo X

### Requirement: RF-EDT-17 Recuperar parte do corte pela borda
Depois de dividir e excluir um trecho, o usuário SHALL poder arrastar a borda esquerda ou direita de um clipe de áudio para fora, recuperando o áudio original que tinha sido cortado (aparo não destrutivo, como no Audacity). O arraste MUST parar no começo ou no fim do arquivo de origem, no clipe vizinho da mesma camada e nos limites da cena, mostrando a onda do trecho recuperado durante o arraste.

#### Scenario: Recuperar um segundo
- **WHEN** o usuário corta o trecho de 12 s a 15 s e arrasta a borda direita do primeiro pedaço 1 s para a direita
- **THEN** o primeiro pedaço passa a tocar o áudio original até 13 s

#### Scenario: Vizinho no caminho
- **WHEN** o usuário arrasta a borda até encostar no clipe seguinte
- **THEN** a borda para no início do clipe seguinte, sem sobrepor
