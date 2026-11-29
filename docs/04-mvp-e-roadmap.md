# 04 — Planejamento do MVP e roadmap

## 1. Escopo do MVP

O MVP é a versão para Windows que entrega a experiência híbrida completa em single player, multiplayer no mesmo computador e multiplayer LAN. **[Aprovado]**

- **Dentro do MVP:** Fases 0 a 6 abaixo, com os 104 requisitos de `01-requisitos.md`.
- **Tecnologia:** Tauri 2, com interface React + TypeScript e núcleo em Rust (ADR-0006, ADR-0011). **[Aprovado]**
- **Fora do MVP:** plugins de terceiros VST3/CLAP, Fase 7 (serviços online e comunidade) e builds para Linux e macOS (`08-backlog-pos-mvp.md`). **[Aprovado]**

Multiplayer local e LAN são **requisitos arquiteturais desde o início**: o núcleo de sessão com transporte plugável é construído na Fase 0, e todas as fases single player rodam sobre ele (RF-SES-02). Nenhuma decisão de multiplayer fica para depois do editor. **[Aprovado]**

## 2. Fases

A ordem 1 a 7 é a aprovada. A Fase 0 é pré-requisito: valida os riscos do Tauri (ADR-0006) e cria o núcleo de sessão antes do motor de dublagem.

| Fase | Nome | Changes OpenSpec previstas | Entregável jogável | Requisitos principais |
|---|---|---|---|---|
| **0** | Fundação arquitetural | `establish-product-baseline`, `setup-project-foundation` | Nenhum jogável. Repositório, workspace Rust + app Tauri, núcleo de sessão com transporte local e de teste, suíte de contrato, CI, esqueleto do instalador e validações técnicas V1 a V8 do Tauri | RF-SES-01 a 07, RF-SES-12, RNF-WIN-12, RNF-WIN-03 (medição) |
| **1** | Motor de dublagem single player | `add-audio-device-setup`, `add-dubbing-engine` | Abrir cena, escolher personagem, gravar takes com contagem, assistir à montagem | RF-DUB-*, RF-AUD-*, RF-EXP-01, 02, RF-WIN-07, RNF-WIN-10, 13, RF-SCO-06 (perfil) |
| **2** | Editor e timeline | `add-timeline-editor`, `add-voice-effects` | Ajustar takes na timeline, regravar e aplicar autotune, reverb e compressor nativos | RF-EDT-*, RF-EXP-03, RF-FX-01 a 05, RNF-FX-10 |
| **3** | Salvamento e exportação | `add-project-save-export` | Salvar, reabrir, recuperar após queda, revisão final com A/B, exportar MP4 e WAV com efeitos | RF-PRJ-*, RF-FX-09, RNF-FX-11 |
| **4** | Pontuação e experiência gamificada | `add-scoring-progression` | Nota por take e cena, desafios, níveis, histórico, eventos de jogo | RF-SCO-01 a 08, RF-EXP-05, 06, RF-FX-12 |
| **5** | Multiplayer no mesmo dispositivo | `add-local-multiplayer` | Dupla no mesmo PC com áudio por jogador, vez e controle dividido | RF-LOC-*, RF-SCO-09, RF-SES-09 a 11, RF-FX-13 |
| **6** | Multiplayer LAN | `add-lan-multiplayer`, `prepare-windows-release` | Sala LAN com 2 a 4 computadores, envio ao host, resultados distribuídos; instalador final assinado | RF-LAN-*, RNF-LAN-*, RF-SES-08 (rede), RF-WIN-04, 05, 08, RNF-WIN-01, 02, 06, RF-FX-13 (LAN) |
| **7** | Serviços online e comunidade | a definir | Pós-MVP | Ainda sem requisitos |
| Pós-MVP | Plugins de terceiros | `add-third-party-plugins` | VST3/CLAP do usuário, isolados | RF-FX-06, RNF-FX-07, RF-FX-08 (reservados) |

Requisitos "contínuos" (RNF-WIN-01, 09, 11, RF-EXP-04) valem a partir da Fase 1 e são verificados em todas.

## 3. Marcos

| Marco | Ao fim da fase | Critério |
|---|---|---|
| M0 — Base pronta | 0 | Validações V1 a V8 do Tauri aprovadas, suíte de contrato de sessão passando com transporte local e de teste, app Tauri mínimo rodando no Windows |
| M1 — Primeira dublagem | 1 | Uma pessoa dubla uma cena inteira e assiste ao resultado |
| M2 — Dublagem completa single player | 4 | Ciclo gravar → editar → aplicar efeitos → salvar → exportar → pontuar em Windows 10 22H2 e 11 |
| M3 — Dupla no sofá | 5 | Dois jogadores concluem uma cena no mesmo PC |
| M4 — MVP | 6 | Sessão LAN com 2 a 4 computadores e instalador público assinado |

## 4. Regras do fluxo de trabalho

1. Uma change por vez, na ordem das fases. A próxima só é proposta quando a anterior estiver arquivada.
2. Cada change atualiza as especificações que ela refina e mantém `01-requisitos.md` e `05-criterios-de-aceitacao.md` coerentes.
3. Cada fase termina com os critérios de saída de `05-criterios-de-aceitacao.md` aprovados.
4. Toda fase de 1 a 6 roda sobre o núcleo de sessão. Uma funcionalidade que contorne o núcleo é recusada na revisão.
5. Comandos OpenSpec: `/openspec-propose`, `/openspec-apply-change`, `/openspec-archive-change` (instalados em `.agents/skills/`).

## 6. Início da implementação

Ordem, a partir do "pode começar":
1. Arquivar `establish-product-baseline` (cria as especificações base em `openspec/specs/`).
2. Aplicar `setup-project-foundation` grupo por grupo: repositório e ambiente; workspace Rust e núcleo de sessão; app Tauri mínimo; validações técnicas V1 a V8; CI e instalador.
3. Com M0 atingido, propor a change da Fase 1 (`add-audio-device-setup`).

## 7. Implementação do MVP (29/11/2026)

O responsável do produto aprovou as telas e pediu o início da implementação do MVP. As Fases 1 a 6 são implementadas na change única `build-mvp`, em frentes paralelas (projeto, áudio e mídia, pontuação e rede, interface, integração); as fases continuam como marcos M1 a M4 para aceite. Isso substitui, só para esta implementação, a regra 1 da seção 4 (uma change por fase). **[Proposta]**

## 5. Alterações em relação ao planejamento anterior

Não existia planejamento anterior nesta pasta: a pasta `dubsim` estava vazia em 28/11/2026. Em relação às decisões enviadas:

- Mantida a ordem aprovada das fases 1 a 7.
- Incluída a Fase 0, para fechar a tecnologia (ADR-0006 em aberto) e construir o núcleo de sessão antes do motor de dublagem, que é o que torna o multiplayer um requisito arquitetural desde o início.
- Explicitado que o MVP inclui as Fases 0 a 6 e que a Fase 7 é pós-MVP.
- Incluída a change `prepare-windows-release` na Fase 6 para instalador final, assinatura e matriz de testes Windows.
- 28/11/2026 (segunda atualização): efeitos de voz nativos na Fase 2 (`add-voice-effects`), revisão final e exportação com efeitos na Fase 3. O motor de efeitos entra nas validações da Fase 0 (C12 e C14).
- 28/11/2026 (terceira atualização): Tauri 2 escolhido; plugins de terceiros movidos para depois do MVP; a Fase 0 passa a validar os riscos do Tauri dentro da change `setup-project-foundation` em vez de comparar três tecnologias.
