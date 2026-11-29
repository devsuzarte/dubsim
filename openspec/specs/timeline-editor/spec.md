# timeline-editor Specification

## Purpose

Define o editor simplificado de timeline, que dá controle real sobre os takes da dublagem com um conjunto fechado de ferramentas, sem a complexidade de editores de vídeo profissionais.

## Requirements

### Requirement: RF-EDT-01 Estrutura da timeline
A timeline SHALL mostrar faixa de vídeo com miniaturas, faixa M&E, faixa guia de vozes originais (silenciada por padrão, quando existir) e uma faixa por personagem, com marcadores indicando início e fim de cada fala.

#### Scenario: Cena com três personagens
- **WHEN** o editor é aberto para uma cena com três personagens e trilha guia
- **THEN** a timeline exibe vídeo, M&E, guia silenciada e três faixas de personagem com os marcadores das falas

### Requirement: RF-EDT-02 Pré-visualização sincronizada
O editor SHALL reproduzir, pausar e posicionar a reprodução em qualquer ponto, com vídeo e mixagem sincronizados, e a tecla Espaço MUST alternar entre reproduzir e pausar.

#### Scenario: Posicionar no meio da cena
- **WHEN** o usuário clica na régua em 01:30 e pressiona Espaço
- **THEN** vídeo e áudio começam em 01:30 sincronizados

### Requirement: RF-EDT-03 Troca de take por fala
O editor SHALL permitir escolher, para cada fala, qual take é o ativo, ouvindo cada take antes de escolher.

#### Scenario: Comparar takes
- **WHEN** o usuário abre a lista de takes de uma fala e ouve o take 2
- **THEN** o take 2 toca no contexto da cena e pode ser marcado como ativo

### Requirement: RF-EDT-04 Mover take
O usuário SHALL poder mover um take arrastando, com encaixe opcional nos marcadores da fala, e ajustar a posição pelo teclado em passos de 10 ms. Um take MUST NOT ser posicionado antes do início nem depois do fim da cena.

#### Scenario: Ajuste fino
- **WHEN** o usuário seleciona um take e pressiona a seta para a direita três vezes
- **THEN** o take avança 30 ms na cena

#### Scenario: Limite da cena
- **WHEN** o usuário arrasta um take para antes de 00:00
- **THEN** o take para em 00:00

### Requirement: RF-EDT-05 Aparar sem destruir
O usuário SHALL poder aparar início e fim de um take. O áudio original do take MUST ser preservado, de modo que o aparo possa ser desfeito ou ampliado depois.

#### Scenario: Recuperar trecho aparado
- **WHEN** o usuário apara 0,5 s do fim de um take e depois arrasta a borda de volta
- **THEN** o trecho aparado volta a tocar sem perda

### Requirement: RF-EDT-06 Volume, mudo e solo
O editor SHALL permitir ajustar o volume de cada take e de cada faixa e ativar mudo e solo por faixa. As bordas dos takes MUST receber transição curta automática para evitar estalos.

#### Scenario: Solo de personagem
- **WHEN** o usuário ativa solo na faixa de um personagem
- **THEN** a pré-visualização toca só essa faixa e o vídeo

### Requirement: RF-EDT-07 Desfazer e refazer
O editor SHALL permitir desfazer e refazer pelo menos as 50 últimas alterações da sessão de edição, por Ctrl+Z e Ctrl+Y e por botões visíveis.

#### Scenario: Desfazer movimento
- **WHEN** o usuário move um take e pressiona Ctrl+Z
- **THEN** o take volta à posição anterior

### Requirement: RF-EDT-08 Regravar a partir do editor
O editor SHALL oferecer "Regravar fala" para a fala selecionada, levando ao Estúdio já posicionado nessa fala e voltando ao editor após o take.

#### Scenario: Regravar e voltar
- **WHEN** o usuário aciona "Regravar fala" na fala 4 e conclui um take
- **THEN** o editor reabre com o novo take ativo na fala 4

### Requirement: RF-EDT-09 Conjunto fechado de ferramentas
No MVP, o editor MUST NOT oferecer corte ou reordenação do vídeo, efeitos de vídeo, correção de cor, keyframes, multicâmera nem criação de faixas livres. Efeitos de voz SHALL ser oferecidos apenas como definido em voice-effects. Qualquer ferramenta nova SHALL entrar por mudança de especificação.

#### Scenario: Menu do editor
- **WHEN** o usuário abre os menus e o painel de ferramentas do editor
- **THEN** só aparecem as ferramentas definidas nesta especificação e em voice-effects, mais salvar, exportar e ajuda
