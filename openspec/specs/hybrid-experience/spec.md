# hybrid-experience Specification

## Purpose

Define como o produto combina estúdio de dublagem, editor simplificado e experiência de jogo, para que o usuário sinta que participa de uma dublagem e não que opera um editor de vídeo.

## Requirements

### Requirement: RF-EXP-01 Modos integrados da experiência
O sistema SHALL organizar a experiência em quatro modos conectados: Hub (escolha de cena, desafios e perfil), Estúdio (gravação), Editor (ajustes) e Resultados (pontuação e estreia). O usuário MUST conseguir ir da escolha da cena até o resultado pontuado sem sair do aplicativo e sem ferramenta externa.

#### Scenario: Ciclo completo dentro do aplicativo
- **WHEN** o jogador escolhe uma cena no Hub, grava todas as falas do seu personagem e conclui a cena
- **THEN** o sistema exibe a tela de Resultados com a pontuação e permite assistir à dublagem montada, sem abrir nenhum programa externo

### Requirement: RF-EXP-02 Fluxo guiado com próximo passo visível
O sistema SHALL conduzir o usuário pela sequência escolher cena, escolher personagem, gravar falas, revisar e ver resultado, mantendo sempre visível a ação do próximo passo. Abrir o editor MUST ser opcional para concluir uma cena.

#### Scenario: Concluir cena sem abrir o editor
- **WHEN** o jogador grava todas as falas e escolhe "Concluir cena" sem abrir o editor
- **THEN** o sistema monta a dublagem com o take ativo de cada fala na posição gravada e calcula a pontuação

#### Scenario: Próximo passo sempre indicado
- **WHEN** o jogador termina de gravar a última fala pendente
- **THEN** a tela destaca as ações "Revisar no editor" e "Concluir cena"

### Requirement: RF-EXP-03 Editor integrado ao fluxo de dublagem
O editor SHALL ser aberto a partir da cena em andamento, mostrar as falas e personagens da cena e permitir voltar ao Estúdio para regravar uma fala ou seguir para Resultados. O editor MUST NOT exigir que o usuário importe arquivos ou monte a timeline manualmente.

#### Scenario: Timeline já montada ao abrir
- **WHEN** o jogador abre o editor depois de gravar falas
- **THEN** a timeline já contém o vídeo da cena, as faixas dos personagens e os takes ativos posicionados em suas falas

### Requirement: RF-EXP-04 Vocabulário de dublagem
As telas de Hub, Estúdio, Editor e Resultados SHALL usar vocabulário de dublagem (cena, fala, take, personagem, estreia). Termos técnicos de vídeo e áudio (codec, taxa de amostragem, bitrate) MUST aparecer apenas em Configurações e Exportação.

#### Scenario: Rótulos do Estúdio
- **WHEN** o jogador está gravando no Estúdio
- **THEN** a tela identifica a gravação como "Fala N de M", o personagem e o número do take, sem termos como "clipe" ou "render"

### Requirement: RF-EXP-05 Retorno imediato a cada take
Durante a gravação, o sistema SHALL exibir contagem regressiva antes de cada fala, a fala atual e a próxima, e um retorno do take (nota parcial e indicação de adiantado, no tempo ou atrasado) em até 1 segundo após o fim do take, sem impedir que o jogador siga para a próxima fala.

#### Scenario: Retorno após o take
- **WHEN** o jogador termina um take
- **THEN** em até 1 segundo o sistema mostra a nota parcial do take e se a entrada foi adiantada, no tempo ou atrasada

#### Scenario: Retorno não bloqueia
- **WHEN** o retorno do take está visível e o jogador aciona "Próxima fala"
- **THEN** o sistema avança para a próxima fala imediatamente

### Requirement: RF-EXP-06 Eventos de jogo destacados e interface persistente discreta
Elementos permanentes (medidor de nível, progresso da cena, indicador do jogador) SHALL ficar nas bordas da tela sem cobrir o vídeo durante a gravação. Eventos de jogo (take excelente, desafio cumprido, nível novo) SHALL ser exibidos de forma destacada e temporária, nunca durante a janela de uma fala em gravação.

#### Scenario: Vídeo livre durante a fala
- **WHEN** uma fala está sendo gravada
- **THEN** nenhuma animação de evento é exibida sobre o vídeo até o fim do take
