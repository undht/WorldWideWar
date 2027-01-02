# Third-Party Notices and Source Provenance

WorldWideWar (`frontier`) is licensed under the **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)**. See [LICENSE](LICENSE) for full terms.

## Original Game Content

- **Scenarios** (`scenarios/kestrel.json`, `scenarios/three_valleys.json`, `scenarios/skerry_strait.json`, `scenarios/narvik_1940.json`, `scenarios/low_countries_1940.json`) — Original fictional scenarios and original historical map abstractions derived from public historical facts by the WorldWideWar Project (`GPL-3.0-or-later`). No third-party map polygons, game data, or copyrighted prose are used.
- **Example Mod Pack** (`mods/example_baltic_1939/`) — Original example mod pack authored by the WorldWideWar Project (`GPL-3.0-or-later`).
- **Localization Catalogs** (`assets/locales/en.json`, `assets/locales/es.json`) — Original UI text authored by the WorldWideWar Project (`GPL-3.0-or-later`).

Machine-validated asset provenance is tracked in [assets/licenses.json](assets/licenses.json). Run `cargo run --locked --no-default-features --bin validate` to verify all tracked files, licenses, locales, and mods.

## Bundled Font Assets

- **Liberation Fonts** (`assets/fonts/LiberationSans-Regular.ttf`, `assets/fonts/LiberationSans-Bold.ttf`, `assets/fonts/LiberationSerif-Bold.ttf`)
  - Upstream: `https://github.com/liberationfonts`
  - Copyright: Digitized data (c) 2010 Google Corporation (Reserved Font Names Arimo, Tinos, Cousine); (c) 2012 Red Hat, Inc. (Reserved Font Name Liberation).
  - License: **SIL Open Font License 1.1 (`SIL-OFL-1.1`)** — full text bundled at [assets/fonts/LICENSE.txt](assets/fonts/LICENSE.txt).

## Rust Crate Dependencies (`Cargo.lock`)

Direct dependencies (all GPLv3-compatible):

| Crate | Version | License | Upstream |
|---|---|---|---|
| `macroquad` (optional, `gui`) | `0.4.16` | `MIT OR Apache-2.0` | `https://github.com/not-fl3/macroquad` |
| `serde` | `1.0.230` | `MIT OR Apache-2.0` | `https://github.com/serde-rs/serde` |
| `serde_json` | `1.0.158` | `MIT OR Apache-2.0` | `https://github.com/serde-rs/json` |

Transitive dependencies resolved in `Cargo.lock` (from `cargo metadata --locked --format-version 1`):

- `0BSD OR MIT OR Apache-2.0`: `adler2` 2.0.1
- `Apache-2.0 OR MIT`: `autocfg` 1.5.2, `equivalent` 1.0.3
- `MIT`: `color_quant` 1.1.0, `core_maths` 0.1.1, `libm` 0.2.16, `malloc_buf` 0.0.6, `objc-rs` 0.2.8, `quad-rand` 0.2.3, `simd-adler32` 0.3.10, `zmij` 1.0.23
- `MIT OR Apache-2.0`: `adler32furious` 0.1.3, `allocator-api2` 0.2.22, `bitflags` 1.3.2, `cfg-if` 1.0.5, `crc32fast` 1.5.6, `fdeflate` 0.3.7, `flate2` 1.2.0, `glam` 0.27.0, `hashbrown` 0.15.5, `image` 0.24.9, `itoa` 1.0.19, `libc` 0.2.192, `macroquad_macro` 0.1.8, `miniquad` 0.4.11, `ndk-sys` 0.2.2, `num-traits` 0.2.19, `png` 0.17.16, `proc-macro2` 1.0.113, `quote` 1.0.47, `serde_core` 1.0.230, `serde_derive` 1.0.230, `sirocco` 0.4.3, `syn` 3.0.15, `ttf-parser` 0.25.1, `winapi` 0.3.9, `winapi-i686-pc-windows-gnu` 0.4.0, `winapi-x86_64-pc-windows-gnu` 0.4.0
- `MIT OR Apache-2.0 OR Zlib`: `fontdue` 0.9.5, `miniz_oxide` 0.8.9, `miniz_oxide` 0.9.1
- `(MIT OR Apache-2.0) AND Unicode-3.0`: `unicode-ident` 1.0.27
- `Unlicense OR MIT`: `byteorder` 1.5.1, `memchr` 2.8.4
- `Zlib`: `foldhash` 0.1.5, `zlib-rs` 0.6.10
- `Zlib OR Apache-2.0 OR MIT`: `bytemuck` 1.25.2

## CI-Only Test Tooling (Not Redistributed)

- **Mesa3D (`mesa-dist-win` 26.3.3)** is downloaded strictly inside `.github/workflows/playtest.yml` for headless software OpenGL rendering on hosted Windows CI runners. It is not bundled or redistributed with WorldWideWar builds.
