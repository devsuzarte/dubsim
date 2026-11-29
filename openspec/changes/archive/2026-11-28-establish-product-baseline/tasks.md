# Tasks

Esta change é de planejamento e não implementa funcionalidades. A implementação começa na change `setup-project-foundation`.

## 1. Revisão das decisões

- [x] 1.1 Revisar as propostas marcadas como [Proposta] em `docs/01-requisitos.md`; o "pode começar" do responsável do produto aceita as propostas como padrão, ajustáveis depois por mudança de especificação; verificar registrando a data da aceitação no topo de `docs/01-requisitos.md`
- [x] 1.2 Revisar ADR-0005, ADR-0007, ADR-0008, ADR-0009, ADR-0010 e ADR-0011 e mudar o status para Aceito ou registrar a alteração; verificar com `grep -l "Status: Proposto" docs/adr` que nenhum ADR ficou proposto
- [ ] 1.3 Definir a origem do conteúdo de cenas do MVP e registrar a decisão em `docs/00-visao-e-objetivos.md` (Q2); não bloqueia as Fases 0 e 1, que usam cenas de teste próprias; verificar que Q2 está marcada como resolvida antes da Fase 3
- [x] 1.4 Decidir em que fase entram os plugins de terceiros; decidido em 28/11/2026: pós-MVP, registrado em `docs/08-backlog-pos-mvp.md` e `docs/04-mvp-e-roadmap.md`

## 2. Tecnologia

- [x] 2.1 Comparar Godot 4, Electron e Tauri e registrar em `docs/07-comparativo-tecnologias.md`; verificado: documento com fontes
- [x] 2.2 Escolher a tecnologia base; decidido em 28/11/2026: Tauri 2, ADR-0006 com status Aceito
- [x] 2.3 Registrar a arquitetura de implementação no ADR-0011 e mover as validações técnicas V1 a V8 para `setup-project-foundation`; verificado com `openspec validate --all --strict`

## Workflow follow-up

- Arquivar a change com `openspec archive establish-product-baseline` no início da implementação, para criar as especificações base em `openspec/specs/`.
- Aplicar a change `setup-project-foundation`.
