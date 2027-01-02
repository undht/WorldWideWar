# Historical Scenarios, Localization, Licenses, and Mod Validation (Step 21)

Step 21 adds two original historical campaigns, external localization catalogs with English fallback and `{placeholder}` checks, machine-validated source license provenance, a valid external example mod pack, and a headless CLI validator reporting exact `file:line:col` diagnostics.

## Original historical scenarios

Both scenarios are original map abstractions derived solely from public historical facts under `GPL-3.0-or-later` and require no external assets:

- **Narvik 1940** ([scenarios/narvik_1940.json](../scenarios/narvik_1940.json), `--narvik`, save `www-narvik-1940-v7.json`) — 14 provinces, 8 ports, 5 fjord sea lanes, 2 railways, `initial_alliances: [Allied Forces: Norway, Britain]`, merged coalition war against Germany at H0, initial German occupation of Norwegian-owned **Bjerkvik (310)** and **Ankenes (320)**, maritime ops + strict `v7` fog of war.
- **Meuse & Scheldt 1940** ([scenarios/low_countries_1940.json](../scenarios/low_countries_1940.json), `--meuse`, save `www-meuse-scheldt-1940-v7.json`) — 15 provinces, 5 rail corridors, `initial_alliances: [Western Allies: France, Belgium]`, merged coalition war against Germany at H0, strict `v7` fog of war.

Scenarios may declare optional `metadata` (`id`, `historical_date`, `summary`, `author`, `license`, `sources`, `default_intel`) and `initial_alliances`. `DiplomaticCampaign::build` materializes initial alliances before `initial_wars` and merges opposing allied war pairs into a single coalition war. When `initial_alliances` is empty (Three Valleys `v5`/`v7`, Skerry Strait `v6`), behavior and serialized state remain byte-identical.

## Localization (`en` & `es`)

Built-in UI text lives in [assets/locales/en.json](../assets/locales/en.json) and [assets/locales/es.json](../assets/locales/es.json) (`src/locale.rs`). Press **`L`** or open **Scenarios, Mods & Language (`M`)** to switch languages at runtime, or launch with:

```sh
cargo run --locked --release -- --lang es
cargo run --locked --release -- --lang es --locale path/to/overrides.json
```

Each locale catalog uses `{ "code", "name", "strings": { "key": "template" } }` with `deny_unknown_fields`. Partial overrides fall back cleanly to English. The validator enforces non-empty values and exact `{placeholder}` set equality against English. Serialized simulation logs and command journals stay language-independent so save replay parity holds across locales.

## External mod packs

See [mods/example_baltic_1939/](../mods/example_baltic_1939/) (**Baltic Corridor 1939**, `1939-09-01`, Poland, neutral Lithuania, Germany). A mod directory contains:

- `mod.json` — `id`, `name`, `version`, `author`, `license` (GPLv3-compatible SPDX), `description`, `scenario`, `locales` map, `licenses_file`.
- Relative paths only (absolute paths, backslashes, and `..` traversal are rejected with `MOD_PATH`).
- Scenario JSON, optional locale override JSON files, and a `licenses.json` manifest referencing existing files.

Launch directly via:

```sh
cargo run --locked --release -- --mod mods/example_baltic_1939
cargo run --locked --release -- --scenario path/to/scenario.json
```

Invalid CLI `--mod`, `--scenario`, or `--locale` inputs print `file:line:col` diagnostics to stderr and exit non-zero.

## Validator CLI & diagnostics

Run the zero-dependency headless validator (`src/content.rs`, `src/bin/validate.rs`):

```sh
cargo run --locked --no-default-features --bin validate
cargo run --locked --no-default-features --bin validate -- --mod mods/example_baltic_1939
cargo run --locked --no-default-features --bin validate -- --scenario scenarios/kestrel.json
cargo run --locked --no-default-features --bin validate -- --locale assets/locales/es.json
cargo run --locked --no-default-features --bin validate -- --licenses assets/licenses.json
```

Every error reports exact 1-indexed location, severity, code, and JSON Pointer path:

```text
mods/bad/semantic.json:42:13: error [COUNTRY_DEPOT_OWNER] (/countries/0/depot): country 1 depot 200 is not legally owned by that country
```

Syntax and schema errors use `serde_json`'s exact `(line, col)`. Semantic scenario, world, locale, and license checks collect all issues in one pass via an internal JSON span indexer (`JsonSpans`).

## Source license tracking

- [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) documents GPLv3-or-later project terms, original content provenance, bundled **Liberation Fonts (`SIL-OFL-1.1`)**, all `Cargo.lock` crate licenses, and CI-only Mesa3D test tooling.
- [assets/licenses.json](../assets/licenses.json) is machine-validated by `validate` and `tests/content.rs`: every file inside `scenarios/`, `assets/fonts/`, and `assets/locales/` must have an entry with valid relative paths, existing asset and license files, non-empty provenance/copyright, and a GPLv3-compatible SPDX identifier.
