# scoring-progression Specification

## Purpose

Define a pontuação dos takes e das cenas, os desafios, a progressão dos perfis locais e o histórico de desempenho que dão à dublagem a camada de jogo.

## Requirements

### Requirement: RF-SCO-01 Nota do take por componentes objetivos
Cada take SHALL receber nota de 0 a 100 calculada a partir de componentes medidos no áudio: sincronia (início e fim da voz em relação à janela da fala), cobertura (fração da janela com voz) e qualidade técnica (ausência de saturação e nível adequado). O cálculo MUST ser determinístico.

#### Scenario: Mesmo áudio, mesma nota
- **WHEN** o mesmo arquivo de take é pontuado duas vezes com a mesma versão das regras
- **THEN** as duas notas e seus componentes são idênticos

#### Scenario: Take em silêncio
- **WHEN** um take não contém voz detectável
- **THEN** a cobertura é 0 e a nota indica que nenhuma fala foi detectada

### Requirement: RF-SCO-02 Explicação da nota
O sistema SHALL mostrar, para cada take, o valor de cada componente e uma dica principal derivada do componente mais fraco, como o atraso medido na entrada da fala.

#### Scenario: Entrada atrasada
- **WHEN** a voz de um take começa 0,4 s depois do início da fala
- **THEN** a explicação mostra a sincronia reduzida e a dica informa entrada 0,4 s atrasada

### Requirement: RF-SCO-03 Nota e classificação da cena
A nota da cena SHALL ser a média das notas dos takes ativos ponderada pela duração das falas, com falas sem take contando como zero, e SHALL ser convertida em uma classificação por faixas configuráveis.

#### Scenario: Fala pendente
- **WHEN** uma cena é concluída com uma fala sem take ativo
- **THEN** essa fala entra no cálculo com nota zero

### Requirement: RF-SCO-04 Regras de pontuação versionadas
Pesos dos componentes, limites e faixas de classificação SHALL ficar em configuração versionada, e cada resultado MUST registrar a versão das regras usada no cálculo.

#### Scenario: Resultado antigo após mudança de regras
- **WHEN** as regras mudam da versão 1 para a 2
- **THEN** resultados já registrados continuam mostrando a nota da versão 1 e indicam essa versão

### Requirement: RF-SCO-05 Desafios por cena
O sistema SHALL oferecer desafios ligados a cenas, cada um com critério verificável a partir dos resultados (por exemplo, nota mínima, sincronia mínima ou cena sem regravação), e MUST indicar ao fim da cena quais foram cumpridos.

#### Scenario: Desafio cumprido
- **WHEN** o jogador conclui a cena com nota acima do mínimo exigido por um desafio
- **THEN** a tela de Resultados marca o desafio como cumprido

### Requirement: RF-SCO-06 Perfis locais
O sistema SHALL permitir vários perfis de jogador no mesmo computador, cada um com nome, dispositivos de áudio, progressão e histórico próprios, além de um modo convidado que não acumula progressão.

#### Scenario: Convidado
- **WHEN** um convidado conclui uma cena
- **THEN** o resultado é exibido mas nenhum perfil recebe experiência nem histórico

### Requirement: RF-SCO-07 Progressão
Cada perfil SHALL acumular experiência por cena concluída e por desafio cumprido, subindo de nível por limites configuráveis, e níveis SHALL poder liberar cenas ou desafios definidos em configuração.

#### Scenario: Subir de nível
- **WHEN** a experiência de um perfil ultrapassa o limite do próximo nível ao fim de uma cena
- **THEN** o perfil sobe de nível e a tela de Resultados anuncia o nível novo e o que foi liberado

### Requirement: RF-SCO-08 Histórico de desempenho
Cada cena concluída SHALL ser registrada no histórico do perfil com data, cena, personagens, notas, classificação e desafios, e o sistema SHALL mostrar a melhor nota por cena e a evolução das notas ao longo do tempo.

#### Scenario: Melhor nota
- **WHEN** o jogador conclui a mesma cena três vezes com notas 60, 82 e 75
- **THEN** o histórico mostra as três tentativas e 82 como melhor nota da cena

### Requirement: RF-SCO-09 Pontuação em multiplayer
Em sessões com mais de um jogador, cada jogador SHALL ser pontuado apenas pelas falas dos seus personagens, e o resultado MUST mostrar a nota individual de cada um e a nota da equipe na cena.

#### Scenario: Dupla no mesmo computador
- **WHEN** dois jogadores concluem uma cena dividindo os personagens
- **THEN** cada um vê a própria nota, calculada só pelas suas falas, e a nota da equipe
