# Assets

All art in Lean Workshop (Kaka, the machines, the map, the museum's pictures, the icon and the cover) is drawn in code in `src/art.rs` and `src/views/art.rs`, by idy, under the project's MIT license. Sounds are synthesized tones in `vendor/rayui/src/platform/sound.rs`. No image or audio files are shipped.

## Fonts

| Font | Author | Source | License | Version |
| --- | --- | --- | --- | --- |
| Inter Regular, SemiBold | Rasmus Andersson | via [rayui v0.1.0](https://github.com/gizlet/rayui/tree/v0.1.0/fonts) | SIL OFL 1.1 (`vendor/rayui/fonts/Inter-OFL.txt`) | as in rayui v0.1.0 |
| Space Grotesk Bold | Florian Karsten | via rayui v0.1.0 | SIL OFL 1.1 (`vendor/rayui/fonts/SpaceGrotesk-OFL.txt`) | as in rayui v0.1.0 |
| Droid Sans Fallback | Google | via rayui v0.1.0 | Apache 2.0 (`vendor/rayui/fonts/DroidSansFallback-LICENSE.txt`) | as in rayui v0.1.0 |
| JuliaMono Medium, subset | cormullion | [github.com/cormullion/juliamono](https://github.com/cormullion/juliamono/releases/tag/v0.63.2) | SIL OFL 1.1 (`vendor/rayui/fonts/JuliaMono-OFL.txt`) | v0.63.2, downloaded 2026-12-01 |

Gizlet Sans Regular and Bold are supplied by the Runtime through `GIZLET_FONT_DIR`. The app packages carry the bundled fallback faces and JuliaMono.

JuliaMono was subset with fonttools `pyftsubset` to Latin, Greek, arrows, mathematical operators and the other blocks Lean uses (`U+0020-007E, U+00A0-017F, U+0370-03FF, U+2000-2BFF` ranges). The subset keeps the font's name, as the OFL allows for unmodified glyphs.

## Code

- `vendor/rayui` is based on [gizlet/rayui v0.1.1](https://github.com/gizlet/rayui/tree/v0.1.1) (89ac50b), MIT. Local additions marked "Lean Workshop" provide a monospaced face (`Weight::Mono`), game sounds, `RAYUI_PROFILE=1` frame timing, and CJK punctuation kept off line starts.
- `scripts/package.sh`, `scripts/pack.py`, `scripts/zig-cc`, `scripts/msvc-static-crt.cmake`, `.cargo/config.toml`: adapted from [gizlet/models-viewer](https://github.com/gizlet/models-viewer) and [gizlet/overeaten](https://github.com/gizlet/overeaten), MIT, Copyright (c) 2026 gizlet.
