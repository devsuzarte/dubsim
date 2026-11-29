# windows-platform Specification

## Purpose

Define os requisitos de sistema operacional, instalação, permissões, rede, desempenho e portabilidade para o Windows, plataforma prioritária do MVP, sem impedir a expansão futura para Linux e macOS.

## Requirements

### Requirement: RNF-WIN-01 Versões do Windows suportadas
O sistema SHALL executar em Windows 11 e em Windows 10 versão 22H2, ambos em 64 bits (x64). Versões anteriores do Windows 10, Windows 7/8/8.1 e sistemas de 32 bits MUST NOT ser suportados.

#### Scenario: Windows 10 22H2
- **WHEN** o produto é instalado e executado em Windows 10 22H2 x64 atualizado
- **THEN** o ciclo completo de uma cena (gravar, editar, salvar, exportar) funciona

#### Scenario: Windows 11
- **WHEN** o produto é instalado e executado em Windows 11 x64 atualizado
- **THEN** o ciclo completo de uma cena (gravar, editar, salvar, exportar) funciona

### Requirement: RNF-WIN-02 Recusa clara em sistema não suportado
O instalador SHALL verificar versão e arquitetura do Windows antes de copiar arquivos e MUST recusar a instalação em sistema não suportado, informando a versão mínima exigida.

#### Scenario: Windows 10 anterior ao 22H2
- **WHEN** o instalador é executado em Windows 10 21H2
- **THEN** a instalação é interrompida antes de copiar arquivos e a mensagem informa que é necessário Windows 10 22H2 ou Windows 11

### Requirement: RNF-WIN-03 Requisitos mínimos de hardware publicados e testados
O produto SHALL publicar requisitos mínimos e recomendados de CPU, memória, GPU, disco e áudio, definidos por medição no spike de tecnologia. Cada versão candidata MUST passar pelo ciclo completo de uma cena em uma máquina que atenda apenas ao mínimo publicado.

#### Scenario: Teste na máquina mínima
- **WHEN** uma versão candidata é preparada
- **THEN** existe um relatório de teste mostrando o ciclo completo de uma cena aprovado em máquina com a configuração mínima publicada

### Requirement: RF-WIN-04 Instalador próprio sem privilégio de administrador
O sistema SHALL ser distribuído por instalador próprio que instala por usuário sem exigir privilégio de administrador, cria atalho no menu Iniciar, registra o desinstalador em Aplicativos instalados e inclui todas as dependências de execução, sem downloads manuais pelo usuário.

#### Scenario: Instalação em máquina limpa
- **WHEN** o instalador é executado por conta de usuário padrão em Windows recém-instalado e sem internet
- **THEN** o produto é instalado, aparece no menu Iniciar e abre sem pedir instalação de componentes adicionais

#### Scenario: Desinstalação preserva projetos
- **WHEN** o usuário desinstala o produto
- **THEN** os arquivos do programa são removidos e os projetos do usuário permanecem, a menos que ele marque a opção de apagá-los

### Requirement: RF-WIN-05 Atualização sem perda de dados
O instalador SHALL atualizar uma versão existente sem apagar projetos, perfis, progresso e configurações do usuário.

#### Scenario: Instalar versão nova sobre a anterior
- **WHEN** o usuário instala a versão N+1 sobre a versão N
- **THEN** projetos, perfis, histórico e configurações da versão N continuam disponíveis

### Requirement: RNF-WIN-06 Binários públicos assinados
O instalador e os executáveis de versões públicas SHALL ser assinados digitalmente com certificado de assinatura de código válido. Um build interno de teste sem assinatura MUST ser identificado como build interno na tela inicial.

#### Scenario: Verificação da assinatura
- **WHEN** o usuário abre as propriedades do instalador de uma versão pública
- **THEN** a aba de assinaturas digitais mostra uma assinatura válida do publicador do produto

### Requirement: RF-WIN-07 Orientação quando o Windows bloqueia o microfone
Quando o Windows negar acesso ao microfone, o sistema SHALL detectar o bloqueio, explicar como liberar em Configurações > Privacidade e segurança > Microfone, incluindo a opção que permite aplicativos da área de trabalho acessarem o microfone, e oferecer "Tentar novamente" sem reiniciar o aplicativo.

#### Scenario: Acesso negado pelo sistema
- **WHEN** o acesso de aplicativos da área de trabalho ao microfone está desligado e o jogador abre o teste de microfone
- **THEN** o sistema mostra a instrução de liberação e, após o usuário liberar e tocar "Tentar novamente", o medidor de nível passa a responder

### Requirement: RF-WIN-08 Rede local com o Firewall do Windows ativo
O sistema SHALL permitir hospedar sala LAN com o Firewall do Windows ativo. O instalador ou a primeira hospedagem MUST solicitar a liberação necessária ao usuário, e se conexões de entrada forem bloqueadas o sistema MUST informar a causa provável e como liberar.

#### Scenario: Primeira hospedagem
- **WHEN** o usuário hospeda uma sala pela primeira vez com o Firewall ativo
- **THEN** a liberação é solicitada e, aceita, outro computador da mesma rede consegue entrar na sala

#### Scenario: Conexão bloqueada
- **WHEN** a liberação foi negada e um participante tenta entrar
- **THEN** o host vê aviso de que o firewall pode estar bloqueando conexões e o caminho para liberar

### Requirement: RNF-WIN-09 Escala de tela e resolução
A interface SHALL permanecer legível e sem elementos cortados em resoluções de 1280x720 a 3840x2160 e com escala de exibição do Windows de 100% a 200%.

#### Scenario: Notebook com escala 150%
- **WHEN** o produto é aberto em tela 1920x1080 com escala de 150%
- **THEN** todos os controles de Hub, Estúdio, Editor e Resultados ficam visíveis e clicáveis sem rolagem horizontal

### Requirement: RNF-WIN-10 Locais padrão para dados do usuário
Projetos SHALL ser salvos por padrão em uma pasta dentro de Documentos do usuário, configurável. Perfis, progresso, configurações e logs SHALL ficar na pasta de dados de aplicativo do usuário. O sistema MUST NOT gravar dados na pasta de instalação.

#### Scenario: Instalação somente leitura
- **WHEN** a pasta de instalação não tem permissão de escrita para o usuário
- **THEN** gravar, salvar, exportar e alterar configurações funcionam normalmente

### Requirement: RNF-WIN-11 Funcionamento offline
Single player, multiplayer local e multiplayer LAN SHALL funcionar sem acesso à internet.

#### Scenario: Sessão LAN sem internet
- **WHEN** dois computadores ligados ao mesmo roteador sem acesso à internet iniciam uma sessão LAN
- **THEN** a sessão é criada, gravada, consolidada e pontuada normalmente

### Requirement: RNF-WIN-12 Núcleo portável
As regras de cena, sessão, pontuação e projeto MUST NOT depender de APIs exclusivas do Windows. Áudio, vídeo, arquivos, rede, janelas e instalação SHALL ficar atrás de interfaces de plataforma, de modo que o núcleo seja testável em Linux sem adaptadores do Windows.

#### Scenario: Testes do núcleo fora do Windows
- **WHEN** a suíte de testes do núcleo é executada em um agente de integração contínua Linux
- **THEN** todos os testes do núcleo passam sem carregar nenhum adaptador do Windows

### Requirement: RNF-WIN-13 Reprodução fluida durante a gravação
Na máquina mínima publicada, o sistema SHALL reproduzir a cena em 1080p a 30 quadros por segundo durante a gravação com no máximo 1% de quadros descartados e sem interrupções audíveis no áudio de retorno.

#### Scenario: Medição em cena de 3 minutos
- **WHEN** uma cena de 3 minutos em 1080p30 é reproduzida com gravação ativa na máquina mínima
- **THEN** o registro de desempenho mostra no máximo 1% de quadros descartados e nenhuma falha de buffer de áudio
