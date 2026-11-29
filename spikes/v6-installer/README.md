# V6 — Instalador por usuário, offline, sem administrador

Roteiro da Fase 0 (tarefa 6.6). Critérios do ADR-0006: **C7** (instala em máquina limpa sem internet e
sem administrador) e **C10** (tamanho do instalador e memória). Requisitos: RF-WIN-04, RF-WIN-05,
RNF-WIN-02 (`openspec/specs/windows-platform/spec.md`).

O instalador é gerado pelo app em `apps/desktop` (Tauri 2, NSIS). A configuração está em
`apps/desktop/src-tauri/tauri.conf.json`:

- `bundle.windows.nsis.installMode = "currentUser"`: por padrão o instalador instala só para o usuário
  atual. **[Verificado]** https://v2.tauri.app/distribute/windows-installer/
- `bundle.windows.webviewInstallMode = { "type": "offlineInstaller" }`: permite instalar mesmo sem
  conexão com a internet. **[Verificado]** (mesma fonte)

## 1. Gerar o instalador (no seu PC)

Na pasta `apps\desktop`: `npm install` e `npm run tauri build`. O arquivo `.exe` aparece em
`target\release\bundle\nsis\` na raiz do projeto. Anote o **tamanho** do arquivo.

## 2. Ambiente limpo para o teste

Escolha uma opção:

- **Máquina virtual** (Hyper-V, VirtualBox ou VMware) com Windows 10 22H2 e outra com Windows 11,
  recém-instaladas, com a rede desligada durante a instalação. É a opção que mais se parece com o PC de
  um usuário novo.
- **Windows Sandbox**: só existe nas edições Pro, Enterprise e Education (não na Home) e precisa de
  virtualização ativada na BIOS. **[Verificado]**
  https://learn.microsoft.com/windows/security/application-security/application-isolation/windows-sandbox
  Ressalvas: o Sandbox já traz o Microsoft Edge, então provavelmente não testa a instalação do WebView2
  do zero, e a conta do Sandbox é administradora, então não testa "sem administrador". **[A verificar]**
  Use o Sandbox só como teste rápido.

Para o teste "sem administrador", crie no ambiente uma **conta local padrão** (não administradora) e
entre com ela.

## 3. Roteiro (em cada ambiente)

1. Desligue a rede do ambiente.
2. Copie o instalador para o ambiente e execute **com a conta padrão**.
3. Confira e anote:
   - [ ] Não apareceu pedido de administrador (UAC).
   - [ ] Instalou em `%LOCALAPPDATA%\Simulador de Dublagem` (ou caminho parecido; anote o real).
   - [ ] Apareceu o atalho no menu Iniciar.
   - [ ] O app abre, e "Jogar sozinho" mostra o estado **lobby** (sem internet).
   - [ ] Em Configurações > Aplicativos > Aplicativos instalados, o app aparece e pode ser desinstalado.
4. Com o app aberto, veja no Gerenciador de Tarefas a memória somada dos processos do app (inclui os
   processos do WebView2) e anote.
5. Desinstale. Confira se a pasta de instalação foi removida.
6. (RF-WIN-05) Se já houver duas versões do instalador, instale a antiga, abra o app, instale a nova por
   cima e confira que nada se perdeu.

## O que colar de volta na conversa

Versão do Windows de cada ambiente, tamanho do instalador, caminho de instalação, se pediu
administrador, se abriu sem internet, a memória do app aberto e qualquer mensagem de erro.

## Tabela de resultados (preencher)

| Ambiente | Tamanho do instalador | Pediu admin? | Caminho | Abriu sem internet? | Memória (MB) | Desinstalou? | C7 |
|---|---|---|---|---|---|---|---|
| Windows 10 22H2 | | | | | | | |
| Windows 11 | | | | | | | |
