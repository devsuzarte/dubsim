# dubbing-engine Specification

## Purpose

Define o motor de dublagem: abrir cenas dubláveis, reproduzir vídeo e trilhas, guiar o jogador fala a fala e gravar takes com segurança, base de todos os modos de jogo.

## Requirements

### Requirement: RF-DUB-01 Pacote de cena dublável
O sistema SHALL abrir cenas compostas por vídeo, trilha de música e efeitos sem vozes (M&E), roteiro de falas (personagem, início, fim e texto) e, opcionalmente, trilha de vozes originais usada como guia. Cada pacote MUST ter identificador e versão.

#### Scenario: Cena válida
- **WHEN** o jogador abre uma cena com vídeo, M&E e roteiro válidos
- **THEN** o Estúdio mostra a lista de personagens e falas da cena

### Requirement: RF-DUB-02 Recusa de pacote inválido
O sistema MUST recusar um pacote de cena inválido informando o motivo, sem fechar o aplicativo. São inválidos, entre outros: arquivo ausente, fala com fim anterior ao início, fala fora da duração do vídeo e personagem sem nome.

#### Scenario: Fala além do fim do vídeo
- **WHEN** o roteiro tem uma fala que termina depois do fim do vídeo
- **THEN** a cena não é aberta e a mensagem identifica a fala e o motivo

### Requirement: RF-DUB-03 Escolha de personagens
O sistema SHALL listar os personagens da cena com número de falas e duração total de fala, e permitir que o jogador escolha um ou mais personagens para dublar.

#### Scenario: Dois personagens no single player
- **WHEN** o jogador escolhe dois personagens de uma cena
- **THEN** a sequência de gravação inclui as falas dos dois personagens na ordem do roteiro

### Requirement: RF-DUB-04 Reprodução para gravação
Durante um take, o sistema SHALL reproduzir vídeo e trilha M&E sincronizados, com a voz original desligada. Antes do take, o jogador SHALL poder ensaiar ouvindo a fala original quando a cena tiver trilha guia.

#### Scenario: Voz original desligada no take
- **WHEN** um take é iniciado em cena com trilha guia
- **THEN** o jogador ouve apenas a trilha M&E e o vídeo é exibido sincronizado

#### Scenario: Ensaio com guia
- **WHEN** o jogador aciona "Ouvir original" antes de gravar
- **THEN** o trecho da fala é reproduzido com a voz original e nada é gravado

### Requirement: RF-DUB-05 Pré-roll, pós-roll e contagem regressiva
Cada take SHALL começar a reprodução um intervalo configurável antes do início da fala (padrão 2 s), exibir contagem regressiva até o início, indicar o progresso durante a janela da fala e continuar um intervalo configurável após o fim (padrão 1 s).

#### Scenario: Take com valores padrão
- **WHEN** o jogador inicia o take de uma fala que começa em 00:10,0
- **THEN** a reprodução começa em 00:08,0, a contagem termina em 00:10,0 e a gravação segue até 1 s após o fim da fala

### Requirement: RF-DUB-06 Gravação de take vinculada ao tempo da cena
Cada gravação SHALL criar um novo take associado à fala, ao personagem e ao jogador, com sua posição registrada no tempo da cena. Gravar de novo MUST NOT apagar takes anteriores.

#### Scenario: Regravação mantém histórico
- **WHEN** o jogador grava três vezes a mesma fala
- **THEN** a fala tem três takes, cada um com sua posição no tempo da cena

### Requirement: RF-DUB-07 Take ativo
Cada fala SHALL ter no máximo um take ativo, usado na montagem e na pontuação. O take mais recente MUST se tornar o ativo por padrão, e o jogador SHALL poder escolher outro.

#### Scenario: Escolher take anterior
- **WHEN** o jogador marca o take 1 como ativo depois de gravar o take 2
- **THEN** a montagem e a pontuação da cena passam a usar o take 1

### Requirement: RF-DUB-08 Persistência imediata do take
Um take MUST ser gravado em disco de forma durável antes de aparecer como concluído. Se o aplicativo fechar de forma inesperada, todos os takes concluídos MUST ser recuperáveis na próxima abertura.

#### Scenario: Encerramento forçado
- **WHEN** o processo do aplicativo é encerrado à força logo após o jogador concluir um take
- **THEN** na próxima abertura o take aparece no projeto e pode ser reproduzido

### Requirement: RF-DUB-09 Navegação entre falas
O sistema SHALL permitir avançar, voltar e ir diretamente a qualquer fala, inclusive gravar falas fora da ordem do roteiro, mostrando quais falas já têm take ativo.

#### Scenario: Gravar fora de ordem
- **WHEN** o jogador vai direto para a fala 7 e grava
- **THEN** a fala 7 passa a ter take ativo e as falas 1 a 6 continuam pendentes

### Requirement: RF-DUB-10 Montagem da dublagem
O sistema SHALL montar a dublagem da cena combinando vídeo, trilha M&E e os takes ativos nas suas posições, e permitir assistir à montagem do início ao fim. Falas sem take ativo MUST ficar em silêncio na montagem.

#### Scenario: Assistir com fala pendente
- **WHEN** o jogador assiste à montagem com uma fala sem take
- **THEN** a montagem toca normalmente e o trecho dessa fala fica sem voz
