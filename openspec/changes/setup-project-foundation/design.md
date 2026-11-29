# Design

## Context

Repositório só com documentação e OpenSpec. Arquitetura de implementação definida no ADR-0011. O assistente trabalha num ambiente Linux (pode compilar e testar os crates do núcleo); o app Tauri para Windows só compila e roda no PC do responsável do produto ou num executor Windows do CI. Requisitos implementados: `session-core` (ver `openspec/specs/session-core/spec.md`).

## Goals / Non-Goals

**Goals:**
- Núcleo de sessão completo para single player e multiplayer local, com regras testadas e independentes de transporte.
- App Tauri mínimo no Windows ligado ao núcleo, provando o caminho comando → Rust → evento → interface.
- Evidência medida dos riscos do Tauri (V1 a V8) antes da Fase 1.

**Non-Goals:**
- Transporte LAN de produção (Fase 6); a V7 usa um protótipo descartável.
- Interface além do Hub mínimo; design visual final.
- Persistência de projeto e perfis (Fases 1 e 3).

## Decisions

### D1. Crates da Fase 0
- `dubsim-domain`: tipos puros (`SceneId`, `CharacterId`, `LineId`, `TakeId`, `ParticipantId`, tempos em milissegundos inteiros) e validação básica de roteiro (fala com fim antes do início, fala fora da duração, personagem sem nome — base de RF-DUB-02).
- `dubsim-session`: `Session` (host, participantes, atribuições, estado), `Command`, `Event`, `apply(command) -> Result<Vec<Event>, Rejection>` no host e `project(event)` nos participantes. Sem I/O, sem relógio do sistema (o tempo entra por parâmetro), o que torna os testes determinísticos.
- `dubsim-transport`: trait `Transport` (enviar e receber mensagens ordenadas e confiáveis; enviar arquivo com hash e receber confirmação), `LocalTransport` (canais em memória) e `TestTransport` (atraso, perda com retransmissão, duplicação, queda e reconexão programáveis por semente).
- Alternativa descartada: um crate único. Separar deixa o domínio sem dependências e facilita o transporte LAN depois.

### D2. Protocolo
Mensagens serializadas em JSON com `serde`, envelope `{ protocol_version, session_id, seq, payload }`. Versão incompatível é recusada na entrada (RF-SES-07). JSON foi preferido a formato binário por ser legível nos logs (RF-SES-12) e suficiente para mensagens de controle; áudio viaja como arquivo, fora do envelope.

### D3. Suíte de contrato
Uma função de testes genérica sobre `T: Transport` roda os mesmos casos contra `LocalTransport` e `TestTransport` (com e sem falhas). Casos: regras de atribuição, transições inválidas, comandos concorrentes, convergência do estado após falhas, entrega de arquivo íntegro e recusa de hash inválido. Na Fase 6, o transporte LAN entra na mesma suíte.

### D4. App Tauri mínimo
`apps/desktop` criado com Tauri 2 + React + TypeScript + Vite. `src-tauri` depende dos crates; expõe o comando `criar_sessao_single` e emite o evento `sessao_atualizada`. O Hub mínimo mostra o estado da sessão. Textos em pt-BR.

### D5. Validações técnicas (spikes/)
Cada validação é um protótipo isolado em `spikes/vN-*` com README contendo método, critério e resultado. Os protótipos usam as mesmas escolhas do ADR-0011 (cpal, `<video>` mudo escravizado ao relógio de áudio, FFmpeg LGPL como sidecar, NSIS por usuário). O assistente escreve os protótipos e os roteiros de medição; as medições em hardware Windows são executadas pelo responsável do produto (tarefas marcadas "executa no Windows").

### D6. CI
GitHub Actions: job `core` em Ubuntu (`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` dos crates do núcleo) e job `desktop` em Windows (`npm ci`, `npx tsc --noEmit`, `npm test`, `tauri build` gerando o instalador NSIS como artefato).

## Risks / Trade-offs

- [Pasta dentro do OneDrive sincronizando `target/` e `node_modules/`] → recomendar mover para `C:\dev\dubsim` antes da tarefa 1.2; `.gitignore` desde o início.
- [Medições dependem do PC do responsável do produto] → roteiros com passos curtos e saída em arquivo de texto para colar no ADR.
- [V1 falhar (seek ou sincronia do WebView2)] → contorno: decodificar quadros no Rust e desenhar no WebView; se inviável, reavaliar o plano B (Electron) antes da Fase 1.
- [V4 depender de build FFmpeg LGPL para Windows] → usar build pronto LGPL de fonte confiável ou compilar no CI; registrar a origem e a licença.
- [Sem repositório no GitHub, sem CI] → até existir, rodar o checklist de CI localmente.

## Migration Plan

Não há código anterior. Ao fim, arquivar esta change; o marco M0 é verificado pelos critérios da Fase 0 em `docs/05-criterios-de-aceitacao.md`.

## Open Questions

- Nome e visibilidade do repositório no GitHub (não altera as tarefas, só o destino do push).
