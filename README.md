# Ultrastar Ultimate (working title)

One desktop app to create, review and sing UltraStar songs: Ultrastar DJ's library and party features with the
Ultrastar Creator Tool's AI pipeline and editor, on Tauri 2 + SolidJS 2, a Rust core and the Creator Tool's
Python engine.

- The plan and its progress: [docs/plan.md](docs/plan.md)
- Rules for everyone working here (people and agents): [AGENTS.md](AGENTS.md)

| Folder | Contents |
|---|---|
| `creator/` | The Ultrastar Creator Tool, merged in with its history. `creator/backend/` is the engine |
| `spikes/` | Phase 0 prototypes: one folder per question, each with a `RESULT.md` |
| `crates/` | The Rust core |
| `packages/` | TypeScript packages shared by the interface |
| `fixtures/` | Test data shared by the Rust, TypeScript and Python tests |
| `apps/` | The desktop app (from Phase 2) |

Licence: GPL-3.0, as both source projects.
