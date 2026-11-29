# voice-effects Specification

## Purpose

Define os efeitos nativos aplicados às vozes gravadas (autotune, reverb, compressor), usados na criação do clipe e na revisão antes da exportação, sem perder o take original. Plugins de terceiros ficam para depois do MVP.

## Requirements

### Requirement: RF-FX-01 Cadeia de efeitos por take e por faixa
O sistema SHALL permitir aplicar uma cadeia ordenada de efeitos a um take e a uma faixa de personagem, com ativar e desativar (bypass) por efeito e reordenação. A cadeia da faixa MUST ser aplicada depois da cadeia do take.

#### Scenario: Reordenar efeitos
- **WHEN** o usuário move o reverb para antes do compressor na cadeia de um take
- **THEN** a pré-visualização passa a processar o reverb antes do compressor

#### Scenario: Bypass
- **WHEN** o usuário desativa o autotune de um take
- **THEN** o take toca sem autotune e os parâmetros do efeito continuam salvos

### Requirement: RF-FX-02 Efeitos nativos obrigatórios
O produto SHALL incluir, sem instalação adicional, ao menos autotune (correção de afinação com tom, escala e velocidade de correção), reverb e compressor, cada um com predefinições e controles ajustáveis.

#### Scenario: Autotune em tom definido
- **WHEN** o usuário aplica o autotune com tom Dó maior e correção máxima a um take
- **THEN** a pré-visualização toca o take com a afinação corrigida para as notas de Dó maior

### Requirement: RF-FX-03 Efeitos não destrutivos
Efeitos MUST NOT alterar o arquivo original do take. Eles SHALL ser aplicados na pré-visualização e na exportação, e o usuário SHALL poder remover ou alterar qualquer efeito a qualquer momento.

#### Scenario: Remover efeito depois de salvar
- **WHEN** o usuário salva um projeto com reverb num take, reabre e remove o reverb
- **THEN** o take volta a tocar exatamente como foi gravado

### Requirement: RF-FX-04 Predefinições e controles simples
Cada efeito nativo SHALL abrir com predefinições nomeadas e no máximo três controles principais visíveis, com os demais em uma área "Avançado". O usuário SHALL poder salvar a própria predefinição e aplicá-la a um take, a uma faixa ou a todas as falas de um personagem.

#### Scenario: Predefinição do usuário
- **WHEN** o usuário salva a predefinição "Robô do vilão" e a aplica ao personagem Vilão
- **THEN** todos os takes do Vilão passam a usar essa cadeia e a predefinição fica disponível em outros projetos

### Requirement: RF-FX-05 Ouvir com efeitos durante a gravação
O Estúdio SHALL oferecer a opção de ouvir a própria voz com os efeitos da faixa durante o take, desligada por padrão, informando a latência adicional. A gravação MUST salvar sempre o áudio sem efeitos.

#### Scenario: Retorno com reverb
- **WHEN** o jogador liga o retorno com efeitos e grava um take numa faixa com reverb
- **THEN** ele ouve a voz com reverb no fone e o arquivo do take é salvo sem reverb

### Requirement: RF-FX-09 Revisão final antes de exportar
Antes de exportar, o sistema SHALL mostrar uma revisão final em que o usuário compara a dublagem com e sem efeitos (A/B) e confirma a exportação. A exportação MUST começar apenas após essa confirmação.

#### Scenario: Comparação A/B
- **WHEN** o usuário aciona "Comparar sem efeitos" na revisão final
- **THEN** a reprodução alterna entre a versão com efeitos e a versão sem efeitos no mesmo ponto da cena

### Requirement: RNF-FX-10 Efeitos em tempo real na pré-visualização
Na máquina mínima publicada, a pré-visualização SHALL tocar 4 faixas de personagem, cada uma com cadeia de 3 efeitos nativos, sem falhas de buffer de áudio.

#### Scenario: Medição de carga
- **WHEN** uma cena de 3 minutos com 4 faixas e 3 efeitos nativos por faixa é reproduzida na máquina mínima
- **THEN** o registro de desempenho não mostra falhas de buffer de áudio

### Requirement: RNF-FX-11 Exportação igual à pré-visualização
A exportação SHALL aplicar os mesmos efeitos e parâmetros da pré-visualização. Com efeitos nativos, a diferença entre o áudio exportado e a pré-visualização renderizada MUST ficar abaixo de -60 dB.

#### Scenario: Comparação de sinal
- **WHEN** a mesma cena com efeitos nativos é renderizada pela pré-visualização e pela exportação
- **THEN** a diferença entre os dois sinais fica abaixo de -60 dB

### Requirement: RF-FX-12 Pontuação sobre a voz sem efeitos
A pontuação SHALL ser calculada sobre o take sem efeitos, para que efeitos como reverb ou autotune não alterem sincronia, cobertura ou qualidade técnica.

#### Scenario: Reverb não muda a nota
- **WHEN** o usuário adiciona reverb longo a um take já pontuado
- **THEN** a nota do take continua a mesma

### Requirement: RF-FX-13 Efeitos no multiplayer
No multiplayer, os efeitos SHALL ser guardados como configuração do take ou da faixa, e não como áudio processado, e MUST ser aplicados no projeto consolidado do host.

#### Scenario: Efeito definido por participante LAN
- **WHEN** um participante LAN aplica autotune nos seus takes e os envia ao host
- **THEN** o host recebe os takes sem efeitos com a configuração do autotune e a montagem consolidada toca com o autotune aplicado
