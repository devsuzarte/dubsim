## ADDED Requirements

### Requirement: RF-PRJ-09 Exportar pacote de cena .dub
O usuário SHALL poder gerar, a partir do projeto aberto, um arquivo único `.dub` com o vídeo, as camadas de áudio, os personagens e as falas, para levar a cena a outro computador. As gravações MUST ficar fora do pacote, a menos que o usuário marque "incluir minhas gravações". Se faltar algum arquivo da cena, o pacote MUST NOT ser criado e o motivo SHALL ser informado.

#### Scenario: Pacote para os amigos
- **WHEN** o usuário exporta o pacote de uma cena com camadas separadas e falas marcadas, sem marcar "incluir minhas gravações"
- **THEN** um arquivo `.dub` é criado com a cena completa e sem nenhum take

#### Scenario: Arquivo da cena ausente
- **WHEN** um arquivo de áudio do projeto foi apagado e o usuário exporta o pacote
- **THEN** nenhum `.dub` é criado e o app informa qual arquivo falta

### Requirement: RF-PRJ-10 Importar pacote de cena .dub
O app SHALL importar um arquivo `.dub` copiando a cena para uma pasta nova da biblioteca local e abrindo-a pronta para dublar. Arquivo que não seja um pacote válido, pacote de versão mais nova que a suportada ou pacote com caminhos fora da pasta MUST ser recusado com o motivo, sem deixar arquivos para trás.

#### Scenario: Importar cena recebida
- **WHEN** o usuário abre um `.dub` recebido de um amigo
- **THEN** a cena aparece na biblioteca e pode ser jogada sozinho, no mesmo PC ou na LAN

#### Scenario: Arquivo inválido
- **WHEN** o usuário abre um arquivo com extensão `.dub` que não é um pacote
- **THEN** o app recusa a importação, informa o motivo e não cria pasta na biblioteca

### Requirement: RF-PRJ-11 Biblioteca local de cenas
O app SHALL manter os projetos numa pasta própria do usuário (Documentos\Simulador de Dublagem) e mostrar na tela inicial a lista desses projetos — importados de MP4, de `.dub`, editados ou gravados — com nome, duração, personagens, falas e última classificação, para o usuário escolher uma cena já importada. No MVP tudo é local, sem conta nem serviço online.

#### Scenario: Escolher cena da biblioteca
- **WHEN** o usuário abre o app depois de importar duas cenas
- **THEN** a tela inicial lista as duas cenas e abre a escolhida
