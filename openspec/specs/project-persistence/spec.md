# project-persistence Specification

## Purpose

Define como projetos de dublagem são salvos, abertos, recuperados, migrados entre versões e exportados como vídeo e áudio.

## Requirements

### Requirement: RF-PRJ-01 Salvar e abrir projeto
O sistema SHALL salvar um projeto contendo a referência da cena (identificador e versão), os takes, o take ativo de cada fala, as edições e as pontuações, e reabri-lo exatamente no mesmo estado.

#### Scenario: Reabrir projeto editado
- **WHEN** o usuário salva um projeto com takes movidos e volumes alterados, fecha e reabre
- **THEN** posições, volumes, takes ativos e pontuações são os mesmos de antes

### Requirement: RF-PRJ-02 Salvamento automático
O sistema SHALL salvar o projeto automaticamente após cada take concluído e no máximo 10 segundos depois de cada alteração no editor.

#### Scenario: Alteração sem salvar manualmente
- **WHEN** o usuário move um take e não salva manualmente
- **THEN** em até 10 segundos a alteração está gravada no projeto em disco

### Requirement: RF-PRJ-03 Recuperação após falha
Se o aplicativo fechar de forma inesperada, a próxima abertura SHALL oferecer recuperar o projeto no último estado salvo automaticamente, e o arquivo do projeto MUST NOT ficar corrompido por uma gravação interrompida.

#### Scenario: Queda durante salvamento
- **WHEN** o processo é encerrado no meio de um salvamento automático
- **THEN** na próxima abertura o projeto abre no último estado salvo por completo

### Requirement: RF-PRJ-04 Projeto autocontido
O projeto SHALL guardar todos os seus takes junto dele, de modo que copiar a pasta do projeto para outro computador com a mesma cena instalada abra o projeto completo. Se a cena referenciada não estiver instalada, o sistema MUST informar qual cena e versão faltam.

#### Scenario: Copiar para outro computador
- **WHEN** a pasta do projeto é copiada para outro computador com a cena instalada
- **THEN** o projeto abre com todos os takes

#### Scenario: Cena ausente
- **WHEN** o projeto é aberto em computador sem a cena
- **THEN** a mensagem identifica a cena e a versão necessárias

### Requirement: RF-PRJ-05 Compatibilidade entre versões do formato
O projeto SHALL registrar a versão do formato. Uma versão mais nova do produto MUST abrir projetos de versões anteriores, migrando-os, e uma versão mais antiga MUST recusar projeto de formato mais novo com mensagem clara, sem alterá-lo.

#### Scenario: Projeto de versão futura
- **WHEN** um projeto salvo na versão N+1 é aberto na versão N
- **THEN** o projeto não é aberto nem modificado e a mensagem pede atualização do produto

### Requirement: RF-PRJ-06 Exportar vídeo
O sistema SHALL exportar a dublagem como arquivo MP4 com o vídeo da cena e a mixagem final (M&E mais vozes), na resolução da fonte, com barra de progresso e cancelamento. O arquivo MUST tocar no aplicativo de mídia padrão do Windows 10 e 11 sem instalar codecs.

#### Scenario: Exportação concluída
- **WHEN** o usuário exporta uma cena de 3 minutos
- **THEN** o MP4 gerado dura o mesmo que a cena, com diferença de no máximo um quadro, e toca no aplicativo de mídia padrão do Windows

#### Scenario: Cancelar exportação
- **WHEN** o usuário cancela uma exportação em andamento
- **THEN** nenhum arquivo parcial fica no destino e o projeto não é alterado

### Requirement: RF-PRJ-07 Exportar áudio
O sistema SHALL exportar a mixagem final em WAV e, opcionalmente, um arquivo WAV por personagem com suas falas nas posições da cena.

#### Scenario: Faixas por personagem
- **WHEN** o usuário exporta áudio com a opção de faixas por personagem
- **THEN** são gerados o WAV da mixagem e um WAV por personagem, todos com a duração da cena

### Requirement: RF-PRJ-08 Verificação de espaço em disco
Antes de gravar e antes de exportar, o sistema SHALL verificar o espaço livre no destino e MUST avisar o usuário quando o espaço for insuficiente para a operação estimada, sem iniciar a operação.

#### Scenario: Disco quase cheio
- **WHEN** o espaço livre é menor que o estimado para a exportação
- **THEN** a exportação não começa e o aviso informa o espaço necessário
