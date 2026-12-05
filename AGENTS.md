# Lean Workshop · 机关工坊

A Lean 4 learning game for Gizlet handhelds and desktops, whose verdicts all come from real Lean run ahead of time. Setup, controls, the agreed goal and key files are in [README.md](README.md).

## Commands

Run these from the repository root. `./scripts/dev.sh test` must pass before each commit. Also run `./scripts/dev.sh package` after changing the build, packaging, assets, or `gizlet.toml`.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Runs the game in a desktop window with keyboard and gamepad |
| `./scripts/dev.sh build` | Builds the desktop executable |
| `./scripts/dev.sh test` | Runs every test, including the autopilot and the 640×480 text-fit test |
| `./scripts/dev.sh lean` | Regenerates `data/lean.json` with the pinned Lean; `--check` verifies it |
| `./scripts/dev.sh capture` | Screenshots of every scene at three sizes and both languages |
| `./scripts/dev.sh package` | Writes the `.gzl` packages declared in `gizlet.toml` to `dist/` |

## Project rules

- After changing `content/journey.toml`, `content/museum.toml` or `lean/`, run `./scripts/dev.sh lean` and commit `data/lean.json` with the change. Never edit `data/lean.json` by hand; CI fails when it differs from Lean's answers.
- A proof level's cards must finish the proof within the exploration depth, and its `par` is at least the shortest proof. A holes level must start wrong and have an answer. The tests check both.
- Every new Lean message a level can show needs a specific explanation in `src/explain.rs`; the tests fail on an unexplained one.
- Changes to the Workshop's checker must keep `scripts/workshop-agree.py` passing.
- Lean code lines stay within 34 columns; Lean's goals are wrapped to 34 by `lean/LeanWorkshop/Explore.lean`.
- Every string must fit at 640×480: `src/fit.rs` measures them. Add a key to `content/ui.toml` in both languages.
- Keep animations allocation-free per frame, as `src/fx.rs` does, and let the screen go still when nothing moves.

## Gizlet rules

- `gizlet.toml` describes the app for the Store and devices, as the [format specification](https://github.com/gizlet/gizlet/blob/main/docs/gizlet-toml.md) defines. Keep `id`, the package targets, and the save layout compatible with released versions.
- Every push to `main` publishes `<version>-dev.<run number>` to the Store's dev channel. To publish a stable release, tag a commit on `main` with `v<version>`, then raise `version` in a pull request. Keep `version` plain, without a `-` or `+` suffix.
- Design for the R36S: a 640×480 screen, every screen usable with the D-pad, A, and B, and keyboard equivalents on desktop. Controls, custom mappings (`GIZLET_INPUT_CONFIG`) and the A/B setting (`GIZLET_SWAP_AB`) come through `rayui` and `gizlet-device-input`.
- Keep saves and app state under `GIZLET_SAVE_DIR`. Choose localized text from `GIZLET_LANG`.
- Ship only code and assets the project may redistribute. Record each third-party asset in `ASSETS.md` and keep the license notices of copied code.
- Keep `README.md` and this file current when commands, controls, structure, or rules change.

Started with [gizlet/skill](https://github.com/gizlet/skill) at bde200510b30d19e2c28f74697e6511548041432. Use its migration guide to adopt newer conventions.
