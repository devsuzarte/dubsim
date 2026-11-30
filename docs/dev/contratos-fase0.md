# Contratos entre módulos — Fase 0

Documento de trabalho para a implementação paralela da change `setup-project-foundation`. Define o que cada módulo expõe e quem é dono de cada pasta, para que o trabalho em paralelo não conflite.

## Donos das pastas

| Frente | Pastas (só o dono edita) | Tarefas de `tasks.md` |
|---|---|---|
| A — Núcleo | `crates/dubsim-domain/`, `crates/dubsim-session/` | 2.2, 2.3, 3.1–3.4 |
| B — Transporte | `crates/dubsim-transport/` | 4.1–4.3 |
| C — App e entrega | `apps/desktop/`, `.github/`, `scripts/`, linha `apps/desktop/src-tauri` em `members` do `Cargo.toml` raiz | 5.1, 5.2, 7.1, 7.2 (e roteiro da 5.3) |
| D — Validações de mídia | `spikes/v1-*`, `spikes/v2-*`, `spikes/v3-*`, `spikes/v4-*`, `spikes/v8-*`, `spikes/assets/` | 6.1–6.4, 6.8 |
| E — Validações de efeitos, instalador e LAN | `spikes/v5-*`, `spikes/v6-*`, `spikes/v7-*` | 6.5–6.7 |
| Integração | `crates/dubsim-contract-tests/`, `docs/`, `openspec/`, `Cargo.toml` raiz (exceto a linha de C), `README.md`, `CLAUDE.md` | 1.x, 4.4, 6.9, 8.1 |

## dubsim-domain (A) — itens CONTRATO

- Identificadores `SceneId`, `CharacterId`, `LineId`, `TakeId`, `ParticipantId`, `SessionId`: newtype de `String`, `serde(transparent)`, `new()`, `as_str()`, `Display`.
- `Ms = u64` (milissegundos desde o início da cena).
- `Character { id, name }`, `Line { id, character, start_ms, end_ms, text }`, `Script { scene, version, duration_ms, characters, lines }`.
- `Script::demo()`: cena de teste com 2 personagens e 4 falas.
- A acrescenta: validação de roteiro (base de RF-DUB-02).

## dubsim-session (A) — itens CONTRATO

- `PROTOCOL_VERSION: u32`.
- `SessionState` (`lobby`, `character_selection`, `recording`, `consolidation`, `review`, `results`, `closed` em JSON).
- `ParticipantView { id, name }` e `SessionView { session_id, protocol_version, scene, state, host, participants, assignments }` — campos podem ser acrescentados, nunca renomeados.
- `HostSession::view()`, `HostSession::script()`.
- `new_single_player(session_id, script, player, player_name) -> HostSession`.
- A define: `Command`, `Event`, `Rejection`, envelope versionado, `HostSession::handle(&mut self, from, cmd) -> Result<Vec<Event>, Rejection>`, réplica de participante que aplica eventos, log de eventos. Tudo serializável com serde e sem relógio do sistema (tempo por parâmetro).

## dubsim-transport (B)

- Não depende de `dubsim-session` (transporta bytes); identifica pares por um `PeerId` próprio (newtype de `String`).
- Síncrono, orientado a `poll`, determinístico: nada de threads ou relógio real nos transportes local e de teste.
- Mensagens ordenadas e confiáveis por par; arquivo com SHA-256 e confirmação do receptor; eventos de conexão e desconexão.
- `LocalTransport` (mesmo processo) e `TestTransport` (atraso, perda com retransmissão, duplicação, queda e reconexão, por semente e relógio simulado).
- Expõe uma suíte de contrato genérica sobre qualquer implementação (módulo público), usada por `dubsim-contract-tests`.

## API implementada (29/11/2026)

**dubsim-session** (`crates/dubsim-session/src/lib.rs`):
- `Command` (JSON com `type` em snake_case): `join`, `leave`, `kick`, `start_character_selection`, `claim_character`, `release_character`, `assign_character`, `exclude_character`, `include_character`, `start_recording`, `record_take_delivered` (só o host, após verificar o arquivo), `finish_recording`, `end_recording`, `conclude_review`, `play_premiere` (qualquer participante, revisão ou resultados: toca a estreia para todos), `ready_for_results` (pede a nota; com todos, vai para resultados), `close`. Eventos novos: `premiere_played`, `participant_ready_for_results`; `SessionView` ganhou `premiere_plays` e `ready_for_results` (rejeição `already_ready`).
- `Event`: `session_created` (sempre o primeiro, leva o roteiro), `participant_joined`, `participant_left`, `state_changed`, `character_assigned`, `character_released`, `character_excluded`, `character_included`, `take_delivered`, `participant_finished`, `session_consolidated`.
- `Rejection { code: RejectionCode, message }` com códigos estáveis (`invalid_state`, `not_host`, `character_taken`, `not_all_assigned`, `session_full`, `incompatible_version`, ...).
- `HostSession::new(session_id, script, host, host_name, SessionConfig) -> (HostSession, Vec<Event>)`, `HostSession::single_player(...)`, `handle(&mut self, from, Command) -> Result<Vec<Event>, Rejection>`, `handle_envelope(from, CommandEnvelope)`, `event_envelopes_since(seq)`, `view()`, `history()`.
- `ReplicaSession::new(&Event)`, `apply(&Event)`, `apply_envelope(&EventEnvelope) -> Result<ApplyOutcome, ReplicaError>` (ignora duplicados, recusa lacunas), `view()`.
- `Envelope<T> { protocol_version, session_id, seq, payload }`, `CommandEnvelope`, `EventEnvelope`, `to_json`/`from_json`, `check_protocol_version`.
- `EventLog<W: Write>` (JSON Lines, `at_ms` fornecido pelo chamador) e `read_log`.

**dubsim-transport** (`crates/dubsim-transport/src/lib.rs`):
- Trait `Transport`: `local_peer`, `connected_peers`, `send`, `send_file` (SHA-256 calculado pelo transporte), `acknowledge_file`, `pending_files`, `poll() -> Vec<TransportEvent>`.
- `TransportEvent`: `PeerConnected`, `PeerDisconnected`, `Message`, `FileReceived`, `FileRejected`, `FileResent`, `FileAcknowledged`.
- `LocalNetwork::new()` / `endpoint(id)`; `TestNetwork::with_faults(semente, Faults)` com `advance`, `run_until_idle`, `disconnect`, `reconnect`, `corrupt_next_files`; `Faults::hostile()`.
- `contract::{ContractNetwork, run_all, cases}`: suíte de contrato genérica.

**dubsim-contract-tests**: arnês `Cluster`, `HostNode`, `ParticipantNode` que roda as regras de sessão sobre qualquer `ContractNetwork` (12 testes).

## Regras comuns

- Rust: `CARGO_TARGET_DIR=/home/claude/cargo-target/<frente>`; antes de terminar, `cargo fmt`, `cargo clippy -- -D warnings` e `cargo test` dos seus crates.
- Testes com o ID do requisito no nome (`rf_ses_05_...`).
- Textos de interface e documentação em pt-BR.
- Fato técnico não verificado vai marcado **[A verificar]**.
