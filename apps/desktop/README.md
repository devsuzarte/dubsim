# App desktop — Simulador de Dublagem

Shell Tauri 2 (`src-tauri/`, Rust) e interface React + TypeScript (`src/`). A interface só mostra
as telas e envia comandos; as regras ficam nos crates de `../../crates` (ADR-0011).

## Pré-requisitos (Windows)

Rode uma vez, na raiz do projeto:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\instalar-prerequisitos.ps1
```

Ele instala Microsoft C++ Build Tools, Rust e Node.js LTS e mostra as versões no fim.

## Tarefa 5.3 — rodar o app no Windows

1. Abra o PowerShell na pasta `apps\desktop` do projeto.
2. `npm install`
3. `npm run tauri dev` (a primeira compilação demora vários minutos).
4. Na janela "Simulador de Dublagem", clique em **Jogar sozinho**.
5. Confira que aparece: estado da sessão **lobby**, cena **demo-ponte** e o participante **Jogador 1**.
   Esses dados vêm do núcleo em Rust, não do TypeScript.
6. Repita no outro Windows (10 22H2 ou 11) se tiver acesso a ele.
7. Cole na conversa: versão do Windows, se abriu e o que apareceu na tela (ou o erro do terminal).

## Gerar o instalador

Na pasta `apps\desktop`: `npm run tauri build`. O instalador NSIS aparece em
`target\release\bundle\nsis\` na raiz do projeto. Ele instala por usuário (sem administrador) e
embute o instalador offline do WebView2 (`src-tauri/tauri.conf.json`).

Idioma do instalador: usa o idioma do sistema (padrão). Definir explicitamente o português do Brasil
em `bundle.windows.nsis.languages` fica **[A verificar]**: a documentação do Tauri remete à lista de
idiomas do NSIS, e não confirmamos o nome aceito pelo bundler do Tauri. Teste no primeiro build Windows.

## Verificação completa

`scripts\verificar.ps1` na raiz faz o mesmo que o CI (formatação, lint, testes, build e instalador).

## Comandos úteis

- `npm test`: testes da interface (Vitest).
- `npm run typecheck`: verificação de tipos.
- `npm run build`: build da interface (Vite).

## Roteiro de aceitação do MVP no Windows (change `build-mvp`)

Pré-requisito: `scripts\instalar-prerequisitos.ps1` já rodado. Na raiz do repositório:

```powershell
scripts\baixar-ffmpeg.ps1          # FFmpeg LGPL do sidecar (uma vez)
scripts\verificar.ps1              # testes + instalador
cd apps\desktop
npm install
npm run tauri dev                  # ou instale target\release\bundle\nsis\*-setup.exe
```

1. **Importar MP4** (Início → "Importar vídeo MP4"): o Editor abre com o vídeo no topo e a camada "Áudio original".
2. **Separar camadas** (Editor): "Nova camada de personagem" → crie "Capitã"; com a ferramenta Cortar (C) clique no
   clipe original no começo e no fim da fala; arraste o pedaço para a camada "Capitã".
3. **Marcar fala**: arraste na faixa de falas para selecionar o trecho e marque a fala da Capitã com o texto.
4. **Gravar sozinho**: "Ir para o estúdio" → "Gravar fala 1" (ou Espaço). Confira a contagem 3-2-1, a voz original
   da Capitã muda durante a fala, o fundo tocando e a nota aparecendo em até 1 s depois.
5. **Resultado**: "Concluir cena" → nota, XP, desafios. "Exportar MP4 para o PC" → abra o arquivo no app de mídia
   do Windows e confira imagem e voz sincronizadas.
6. **Pacote .dub**: "Exportar pacote .dub" → em outro PC (ou depois de apagar o projeto), Início → "Abrir pacote
   .dub" (ou duplo clique no arquivo, com o app instalado). A cena aparece em "Sua biblioteca".
7. **Mesmo PC**: dois microfones USB; Início → "Mesmo PC"; cada jogador pega um personagem e escolhe o microfone;
   J1 grava com Espaço e J2 com Enter.
8. **LAN (2 PCs na mesma rede)**: PC 1 → "Na rede (LAN)" → "Criar sala com esta cena" (o Windows pode pedir
   liberação no Firewall: permita em redes privadas). PC 2 → "Na rede (LAN)" → digite o código ou o endereço
   mostrado. O PC 2 recebe a cena, pega um personagem, o PC 1 começa a gravação; o take do PC 2 aparece no
   projeto do PC 1.

Anote o que falhar (tela, passo, mensagem) para corrigir.
