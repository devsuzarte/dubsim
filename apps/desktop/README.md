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
