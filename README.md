# Lean Workshop · 机关工坊

A puzzle game for learning [Lean 4](https://lean-lang.org), for children and grown-ups playing together on [Gizlet](https://gizlet.io) handhelds such as the R36S, and on Windows and macOS through the Gizlet Launchers. Players fix broken machines with rule cards and proof cards; every verdict comes from the real Lean compiler, run ahead of time.

![The map](store/screenshots/map.png)

| Under the hood | Main switch | Gauss's sum | Workshop |
| --- | --- | --- | --- |
| ![](store/screenshots/hood.png) | ![](store/screenshots/gate-boss.png) | ![](store/screenshots/gauss.png) | ![](store/screenshots/workshop.png) |

## What is in it

The map joins three places; Kaka the robot walks to the one you pick.

- **Journey · 旅途.** Stations of levels. Version 0.1 has two stations, twelve levels: the Lamp Room (`Bool`, functions, `cases`, `rfl`, `decide`, a counterexample) and the Robot Shop (`inductive` types, function composition, `rw` with lemmas, `unfold`). Level kinds are rule cards, filling a gap, finding a counterexample, and proofs with tactic cards. The goal panel shows Lean's open goals after every card, `cases` splits the machine on screen into one per case, lemmas you prove go into the backpack, and each level has three stars and three hints. Each station ends with a boss.
- **Museum · 博物馆.** Proofs played one step at a time, with Lean's goal after each step and a moving picture: the Library Hall (ten theorems Lean knows, such as `Nat.add_comm`, `List.reverse_reverse` and De Morgan's law, each naming its Lean library theorem) and the Hall of Famous Proofs (the barber paradox and Gauss's sum).
- **Workshop · 工坊.** Make a finite type, give it a rule `next`, state a property and prove it with `cases`, `rfl` and `decide`. A small checker decides it on the handheld, and the project exports as a `.lean` file into the save folder.

### Real Lean, ahead of time

The handheld can't run Lean, so `scripts/lean-gen.py` does, with the toolchain pinned in `lean/lean-toolchain` (Lean 4.36.0), and writes `data/lean.json`, which is compiled into the game:

- For a level with holes, every combination of options is compiled with each of the level's checks; Lean's errors are kept per combination.
- For a proof level, `LW.explore` (`lean/LeanWorkshop/Explore.lean`) applies every card to every proof state it reaches, breadth first, and records each state's goals as Lean prints them, and each card's result or error.
- For an exhibit, `LW.walk` runs its steps and records the goals after each; generation fails unless the steps finish the proof and the named library theorem exists.

CI regenerates the file and fails if it differs from the committed one. It also runs `scripts/workshop-agree.py`, which compiles hundreds of random Workshop projects with Lean and fails on any where Lean and the Workshop's checker disagree.

## Controls

| Button | Keyboard | Does |
| --- | --- | --- |
| D-pad | Arrows, W A S D | Move; left and right change a value or step a proof |
| A | Space, Enter, K | Use a card, ask Lean, open |
| B | Backspace, J | Back |
| X | I | Lean's own words; rename a value in the Workshop |
| Y | U | Try the machine, undo a step, open the backpack, step back |
| L1 / R1 | Q / E | Previous or next station or hall |
| L2 / R2 | Z / C | — |
| Select | O | — |
| Start | P | A hint in a level; settings on the map |

Controls come from [gizlet-device-input](https://github.com/gizlet/device-input) through [rayui](https://github.com/gizlet/rayui): custom desktop mappings (`GIZLET_INPUT_CONFIG`) and the Launcher's A/B swap (`GIZLET_SWAP_AB`) are followed automatically, and Escape, Tab, F1–F12 and modifier keys stay free for the system. Text is English or Simplified Chinese, from `GIZLET_LANG`; Lean code is never translated. Progress, settings and Workshop projects are saved in `GIZLET_SAVE_DIR` (`progress.json`, exports in `workshop/`).

## Screens of every size

Everything is laid out in [rayui](https://github.com/gizlet/rayui)'s logical units: the screen's short side is 720 units, so 640×480, 1280×720 and 1920×1080 share one layout at their own scale, and wider screens get wider panels. 640×480 is the design target: body text is at least 30 units (20 px there), code 27 (18 px), and code panels hold 34 columns. `src/fit.rs` measures every string with the real font metrics in the space it gets at 640×480 and fails the tests if one does not fit.

Menus, lessons and puzzle text use Gizlet Sans when the Launcher supplies its Regular and Bold faces in `GIZLET_FONT_DIR`. Older runtimes and standalone desktops use the bundled Inter, Space Grotesk and Droid Sans Fallback. Lean code, tactics and goals use JuliaMono in both cases. To check both sets of metrics locally, run `LW_TEST_FONT_DIR=/path/to/runtime/fonts ./scripts/dev.sh test`. Use `GIZLET_FONT_DIR` with `capture` to preview the same Runtime fonts.

## Performance

The art is drawn with shapes, no textures. Effects (gears, smoke, the Q.E.D. stamp, confetti) are a kind and a start time, drawn from the time since with hashed positions: nothing is simulated or allocated per frame, at most eight run at once, and when they end the app stops redrawing (rayui redraws a still screen once a second). Font atlases are seeded with every string of the current language at start. `RAYUI_PROFILE=1` prints frame and draw times every three seconds; the target is 60 FPS on the R36S, never under 30.

## Develop

| Tool | Version |
| --- | --- |
| Rust | 1.88 or newer (`rust-version`), with `Cargo.lock` |
| Python | 3.11 or newer for the scripts; set `PYTHON` if `python3` is older (macOS ships 3.9) |
| [elan](https://github.com/leanprover/elan) | any; it installs the Lean in `lean/lean-toolchain` |
| zig 0.17, and Gizlet runtime 1's `libraylib.so` | only for the Gizlet OS package |

On Linux the desktop build needs the X11 and GL development packages raylib-sys builds against (`libgl1-mesa-dev libx11-dev libxcursor-dev libxi-dev libxinerama-dev libxrandr-dev`, and `libclang-dev`, `cmake`).

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Runs the game in a window (1280×720; `RAYUI_WINDOW=640x480` for the handheld's size) |
| `./scripts/dev.sh build` | Builds the desktop executable |
| `./scripts/dev.sh test` | Runs the tests: every level solvable and cleared by the autopilot with three stars, Lean data consistent with the content, the checker, the explanations, saves, effects, every capture scene, and text fitting at 640×480 |
| `./scripts/dev.sh lean [--check]` | Asks Lean again and writes `data/lean.json`, or checks it is current |
| `./scripts/dev.sh capture [OUT] [SIZE...]` | Screenshots of every scene in both languages, at 640x480, 1280x720 and 1920x1080 by default |
| `./scripts/dev.sh package [TARGET...]` | Builds `.gzl` packages into `dist/`: Gizlet OS by default (needs `GIZLET_RAYLIB_LIB`), or `x86_64-pc-windows-msvc`, `aarch64-apple-darwin`, `x86_64-apple-darwin` |
| `python3 scripts/workshop-agree.py [N]` | Compares the Workshop's checker with Lean on N random projects |

`LW_CAPTURE=SCENE LW_SHOT=PATH` opens one scene (see `src/capture.rs`), saves a screenshot and quits; `icon` and `cover` draw the Store art.

## Key files

| Path | Holds |
| --- | --- |
| `content/journey.toml`, `content/museum.toml`, `content/ui.toml` | Levels, exhibits and interface strings, in English and Chinese |
| `data/lean.json` | Lean's answers, generated; do not edit |
| `lean/` | The Lean project: `LeanWorkshop/Explore.lean` explores and walks proofs |
| `scripts/lean-gen.py`, `scripts/workshop-agree.py` | Generate and check Lean's answers |
| `src/play.rs` | Playing a level without drawing it: holes, proof graphs, stars, hints |
| `src/workshop.rs` | Workshop projects, the checker and `.lean` export |
| `src/explain.rs` | Lean's messages in plain words |
| `src/app.rs`, `src/views/` | The app's state and its screens |
| `src/art.rs`, `src/fx.rs` | Kaka, the machines and the map; effects |
| `src/mono.rs`, `fonts/` | Bundled JuliaMono Medium subset and monospaced code rendering |
| `src/sound.rs` | Synthesized game feedback tones (alongside upstream [rayui](https://github.com/gizlet/rayui) UI sounds) |
| `src/fit.rs` | The text-fit test |
| `store/` | The Store's icon, cover, screenshots and about pages |

## The agreed goal

Lean Workshop · 机关工坊 is a Lean 4 learning game for children and adults on the R36S (640×480) that also adapts to other resolutions, in Rust and raylib with rayui. A map joins three modules: Journey (stations of levels from rule cards to multi-step tactic proofs, a live goal panel, a lemma backpack, stars and hints), Museum (library theorems and famous proofs stepped through with Lean's goals and pictures) and Workshop (your own finite type, rule, property and proof, checked on the device and exported as Lean). All verdicts come from a pinned Lean 4 run in CI. Animations are lively but cheap, targeting 60 FPS. Version 0.1.0 has Journey stations 1–2 (12 levels), 10 library exhibits plus the barber paradox and Gauss's sum, and the finite-type Workshop. It ships for Gizlet OS, Windows and macOS through the Gizlet Store from GitHub Actions. Later versions add the Logic Lock, Number Factory and Conveyor stations, and more famous proofs (Cantor, the drinker paradox, odd sums, Euclid).

## License

Code, levels and art: MIT, see [LICENSE](LICENSE). Fonts and copied build scripts are listed with their licenses in [ASSETS.md](ASSETS.md); packages carry the notices in `licenses/`.

Started with [gizlet/skill](https://github.com/gizlet/skill) at bde2005.
