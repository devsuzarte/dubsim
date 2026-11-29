# Instruções para agentes — Simulador de Dublagem (dubsim)

## Leia antes de mudar qualquer coisa
- Especificações: `openspec/specs/` (após o arquivamento da change base) e `openspec/changes/`.
- Arquitetura: `docs/02-arquitetura.md` e `docs/adr/ADR-0011-arquitetura-de-implementacao-tauri.md`.
- Roadmap e fase atual: `docs/04-mvp-e-roadmap.md`.

## Regras
1. Trabalhe só dentro da change OpenSpec em aplicação; uma change por vez, na ordem do roadmap.
2. Toda regra de negócio fica em Rust (`crates/`). A interface React (`apps/desktop/src`) só apresenta, envia comandos e recebe eventos.
3. Toda partida passa pelo núcleo de sessão (`dubsim-session`), inclusive o single player.
4. `dubsim-domain`, `dubsim-session`, `dubsim-transport`, `dubsim-scoring`, `dubsim-project` e `dubsim-effects` não usam APIs exclusivas do Windows e precisam passar em `cargo test` no Linux.
5. Takes nunca são alterados nem perdidos: gravação durável antes de marcar como concluído; efeitos são configuração.
6. Testes levam o ID do requisito no nome (por exemplo `rf_ses_05_personagem_sem_dono`).
7. Não invente fatos técnicos: o que não foi verificado vai marcado como **[A verificar]** na documentação.
8. Documentação e textos da interface em português do Brasil.
9. Plugins de terceiros (VST3/CLAP) estão fora do MVP; não implemente.

## Comandos
- Núcleo: `cargo test --workspace`, `cargo clippy --workspace -- -D warnings`, `cargo fmt --check`.
- Interface: `npm test`, `npx tsc --noEmit` em `apps/desktop`.
- App: `npm run tauri dev` e `npm run tauri build` em `apps/desktop` (só no Windows ou no CI Windows).
- OpenSpec: `openspec validate --all --strict`.
