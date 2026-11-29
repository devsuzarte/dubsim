# Simulador de Dublagem (dubsim)

Aplicativo para Windows em que jogadores dublam cenas de vídeo como num estúdio: escolhem personagens, gravam as falas sincronizadas, ajustam num editor simplificado com efeitos de voz (autotune, reverb, compressor) e recebem pontuação, desafios e progressão. Joga-se sozinho, em dupla no mesmo computador ou em rede local.

**Estado atual:** Fase 0 em implementação (`openspec/changes/setup-project-foundation/`).

**Tecnologia:** Tauri 2 — interface React + TypeScript, núcleo em Rust (ADR-0006, ADR-0011).

## Documentação

| Documento | Conteúdo |
|---|---|
| [docs/00-visao-e-objetivos.md](docs/00-visao-e-objetivos.md) | Visão, pilares, objetivos do MVP, fora de escopo, questões em aberto |
| [docs/01-requisitos.md](docs/01-requisitos.md) | Índice de rastreabilidade dos 104 requisitos (origem e fase) |
| [docs/02-arquitetura.md](docs/02-arquitetura.md) | Camadas, núcleo de sessão, sincronia, requisitos de Windows, dependências técnicas |
| [docs/03-design-interface.md](docs/03-design-interface.md) | Princípios e layouts de Hub, Estúdio, Editor, Resultados, local e LAN |
| [docs/04-mvp-e-roadmap.md](docs/04-mvp-e-roadmap.md) | Escopo do MVP, fases 0 a 7, marcos |
| [docs/05-criterios-de-aceitacao.md](docs/05-criterios-de-aceitacao.md) | Critérios de saída por fase e do MVP |
| [docs/06-estrategia-de-testes.md](docs/06-estrategia-de-testes.md) | Níveis de teste, testes de sincronia, rede, Windows |
| [docs/07-comparativo-tecnologias.md](docs/07-comparativo-tecnologias.md) | Prós e contras de Godot 4, Electron e Tauri |
| [docs/08-backlog-pos-mvp.md](docs/08-backlog-pos-mvp.md) | Itens para depois do MVP (plugins de terceiros, online, Linux e macOS) |
| [docs/adr/](docs/adr/README.md) | Decisões arquiteturais (ADR-0001 a ADR-0011) |

## Especificações (OpenSpec)

- Especificações base: `openspec/specs/` (11 capacidades, 104 requisitos).
- Change em andamento: `setup-project-foundation` (Fase 0).
- Validar: `openspec validate establish-product-baseline --strict`.
- Comandos no Claude Code: `/openspec-propose`, `/openspec-apply-change`, `/openspec-archive-change`.

## Ambiente de desenvolvimento (Windows)

Pré-requisitos para compilar e rodar o app (ADR-0011):
1. Microsoft C++ Build Tools com a carga "Desktop development with C++".
2. WebView2 (já vem no Windows 11 e no Windows 10 atualizado).
3. Rust (rustup).
4. Node.js LTS.

Pasta do repositório: `D:\dev\dubsim` (fora do OneDrive). **[Aprovado]** em 29/11/2026.
