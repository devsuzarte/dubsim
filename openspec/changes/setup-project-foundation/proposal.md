# Proposal

## Why

O planejamento do MVP está concluído e a tecnologia foi escolhida (Tauri 2, ADR-0006). Falta a Fase 0 do roadmap (`docs/04-mvp-e-roadmap.md`): criar o repositório e o app mínimo, implementar o núcleo de sessão que todas as fases vão usar e validar na prática os riscos do Tauri antes de construir o motor de dublagem. Sem isso, as decisões de multiplayer e de sincronia seriam tomadas depois do editor, o que as decisões aprovadas proíbem.

## What Changes

- Cria o repositório (Git, `.gitignore`, estrutura do ADR-0011) e o workspace Rust com `dubsim-domain`, `dubsim-session` e `dubsim-transport`.
- Implementa o núcleo de sessão: modelo único de sessão, estados, host autoritativo, atribuição de personagens, single player como sessão de um jogador, protocolo versionado e registro de eventos (RF-SES-01 a 07 e 12, já especificados em `session-core`).
- Implementa o contrato de transporte com transporte local e transporte de teste com injeção de falhas, e a suíte de contrato compartilhada (RF-SES-06; contrato de entrega de arquivos de RF-SES-08).
- Cria o app Tauri mínimo (React + TypeScript) que abre no Windows e cria uma sessão single player pelo núcleo em Rust.
- Executa as validações técnicas V1 a V8 do Tauri em protótipos descartáveis (`spikes/`) e registra os resultados no ADR-0006.
- Configura o CI (Linux para o núcleo, Windows para o app) e o esqueleto do instalador NSIS por usuário com WebView2 offline.

Fora do escopo: gravação, vídeo, editor, efeitos, pontuação, LAN real e qualquer tela além do Hub mínimo (Fases 1 a 6). O código dos protótipos de `spikes/` não entra no produto.

## Capabilities

### New Capabilities
- Nenhuma.

### Modified Capabilities
- Nenhuma. Esta change implementa requisitos já especificados em `session-core` e prepara ferramentas e validações; não muda comportamento especificado. Por isso `.openspec.yaml` declara `skip_specs: true`. Se uma validação exigir mudar requisito, o ajuste entra por change própria.

## Impact

- Fases afetadas: Fase 0 (conclui o marco M0). Desbloqueia a Fase 1 (`add-audio-device-setup`, `add-dubbing-engine`).
- Código novo: `crates/`, `apps/desktop/`, `spikes/`, `.github/workflows/`.
- Dependências novas: Tauri 2, React, TypeScript, Vite, serde, cpal (nos protótipos), FFmpeg LGPL (nos protótipos de exportação).
- Ambiente: build Windows exige Microsoft C++ Build Tools, WebView2, Rust e Node.js LTS no PC de desenvolvimento ou no CI.
- Decisões pendentes do responsável do produto: pasta definitiva do repositório (recomendado fora do OneDrive) e criação de um repositório no GitHub para o CI.
