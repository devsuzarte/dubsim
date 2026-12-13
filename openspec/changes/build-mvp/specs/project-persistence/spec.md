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

### Requirement: RF-PRJ-12 Editar a biblioteca
Na tela inicial, o botão direito numa cena (ou o botão de opções dela) SHALL oferecer "Editar cena", "Renomear" e "Remover da biblioteca". Remover SHALL pedir confirmação e apagar a pasta da cena, e MUST recusar pastas fora da biblioteca do app.

#### Scenario: Remover cena
- **WHEN** o usuário remove a cena "trailer" e confirma
- **THEN** a pasta da cena é apagada e ela some da biblioteca

#### Scenario: Renomear cena
- **WHEN** o usuário renomeia a cena para "Trailer novo"
- **THEN** a biblioteca mostra "Trailer novo" e o nome fica salvo no projeto

### Requirement: RF-PRJ-13 Importar vídeo e criar novo vídeo
A tela inicial SHALL ter "Importar vídeo", que traz um pacote `.dub` para a biblioteca, e "Criar novo vídeo", que pergunta se a origem é um MP4 ou um `.dub` e abre o resultado no editor.

#### Scenario: Criar a partir de MP4
- **WHEN** o usuário aciona "Criar novo vídeo" e escolhe "Usar um MP4"
- **THEN** o MP4 é importado e o editor abre com o vídeo e o "Áudio original"

### Requirement: RF-PRJ-14 Capa da cena
Cada cena da biblioteca SHALL ter uma capa: a imagem escolhida pelo usuário (PNG, JPG, WEBP ou GIF, até 10 MB, guardada na pasta da cena) ou, sem ela, o primeiro quadro do vídeo. O menu da cena SHALL oferecer "Escolher capa"/"Trocar capa" e, com capa escolhida, "Usar o primeiro quadro do vídeo".

#### Scenario: Cena sem capa
- **WHEN** o usuário importa um MP4 e abre a biblioteca
- **THEN** a cena aparece com o primeiro quadro do vídeo como capa

#### Scenario: Voltar ao quadro do vídeo
- **WHEN** a cena tem uma capa escolhida e o usuário aciona "Usar o primeiro quadro do vídeo"
- **THEN** a capa volta a ser o primeiro quadro

### Requirement: RF-PRJ-15 Pasta das cenas configurável
Em Perfil e aparência > Sistema, o usuário SHALL poder escolher outra pasta ou outro disco para as próximas cenas e gravações, e voltar à pasta padrão (Documentos\DUBSIM). A pasta MUST ser absoluta e gravável. As cenas já criadas ficam onde estão e continuam na biblioteca.

#### Scenario: Gravar em outro disco
- **WHEN** o usuário escolhe `E:\Dublagens` e importa um vídeo
- **THEN** a cena nova e os takes dela ficam em `E:\Dublagens`, e as cenas antigas continuam na biblioteca
