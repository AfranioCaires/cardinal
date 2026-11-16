@AGENTS.md

# Working in this repository

## Crates

- `cardinal`: the GPUI app (desktop and web). It holds the UI only: canvas, inspector, panels, shell, file dialogs.
- `cardinal-core`: the model (diagrams, elements, extras), editing, layout geometry, routing and the `.cardinal` format.
- `cardinal-layout`: automatic layout (Sugiyama, trees, conceptual blocks).
- `cardinal-sql`, `cardinal-reverse`, `cardinal-analysis`: SQL generation and migrations, reverse engineering from DDL
  or live databases, and model validation and normalization.
- `cardinal-interop`, `cardinal-uml`, `cardinal-drawio`, `cardinal-excalidraw`, `cardinal-astah`, `cardinal-brmodelo`,
  `cardinal-readers`: readers and writers of other tools' formats.
- `cardinal-i18n`: the `tr!` catalogs in `locales/<language>/<area>.toml` (en, es, it, pt-BR).

## Agents

Delegate to these subagents in `.claude/agents/` when the task fits:

- `reviewer`: reviews a diff against these rules before a commit, read-only.
- `translator`: adds or changes `tr!` keys in every catalog.
- `test-writer`: writes engine-crate tests for a change or a bug.
- `ci-doctor`: finds why a GitHub Actions run failed and fixes it locally.

## Skills

- `/check`: clippy, tests and the wasm check, with a short report.
- `/fmt`: format the changed Rust files without touching their children.
- `/translate <area.key> <English text>`: add a key to every catalog.
- `/new-format <name>`: add a reader or writer for another tool's format.
- `/ci [run id]`: status of the latest Actions run on `main`, and why it failed.
- `/commit`: a Conventional Commit of the staged work, without AI attribution.

Machine-specific notes (toolchain, PATH) go in `CLAUDE.local.md`, which is not committed.
