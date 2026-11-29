# dubsim-project

Projeto de dublagem do Simulador de Dublagem: modelo em camadas, edições desfazíveis,
validação, plano de mixagem e persistência (RF-EDT-*, RF-PRJ-01 a 05, RF-DUB-11).
Sem I/O de áudio e sem APIs de plataforma; passa em `cargo test` no Linux.
Contrato público: `docs/dev/contratos-mvp.md` §3.1.

## Módulos

| Módulo | Conteúdo |
|---|---|
| `model` | CONTRATO: `Project`, camadas, clipes, takes, notas (formato de `projeto.json`). |
| `edit` | CONTRATO: `Edit`, edições pedidas pela interface. |
| `editor` | `Editor` (aplica `Edit` com as regras da timeline; desfazer/refazer de até `UNDO_LIMIT` = 200 passos; `add_take`, `set_take_score`) e `EditError`. |
| `project` | `Project::from_import`, `to_script`, `validate` e `ProjectError`. |
| `mix` | `Project::mix_plan(MixPurpose) -> MixPlan`: quem toca, quando, com que ganho, efeitos e trechos mudos. |
| `persist` | `save`, `load`, `save_autosave`, `recover` e `PersistError` (`projeto.json`, `projeto.autosave.json`; temporário + sync + rename). |
| `ids` (interno) | Ids determinísticos: `camada-N`, `clipe-N`, `fala-N`, personagem por slug do nome. |

Todas as mensagens de erro (`Display`) estão em português, prontas para a interface.

## Como testar

```sh
cargo fmt -p dubsim-project
cargo clippy -p dubsim-project --all-targets -- -D warnings
cargo test -p dubsim-project
```

Os testes ficam em `tests/` (editor, mixagem, projeto, persistência) e levam o ID do
requisito no nome, por exemplo `rf_edt_11_dividir_preserva_audio`.
