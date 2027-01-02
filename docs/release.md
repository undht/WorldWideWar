# Accessibility, Onboarding, Long Campaigns & Release Packages (Step 23)

This document records the Step 23 deliverables, named-hardware measurements on Linux, packaged native launch checks, `v1`–`v7` save migration checks, long-campaign stability results, and open cross-platform / human-observation gaps.

## Accessibility, Keyboard Navigation & Onboarding

- **Headless preferences (`src/accessibility.rs`)**: `UiScale` (`Normal = 100%`, `Large = 115%`, `ExtraLarge = 130%`), `AccessibilityPrefs` (`scale`, `high_contrast`, `non_color_cues`, `keyboard_hints`, persisted to `www-accessibility.json`), and deterministic wrap-around `cycle_sorted`. Zero Macroquad dependency (`--no-default-features`).
- **Desktop overlay (`A` / `F2`)**: [a11y_panel.rs](../src/bin/atlas/a11y_panel.rs) exposes text scaling (`100%`/`115%`/`130%`), high-contrast palette remapping, non-color map cue toggling, EN/ES language switching, preference saving, a complete keyboard control table, and a direct **Start F1 Supply Drill** launcher. Startup CLI flags: `--ui-scale 100|115|130`, `--high-contrast`, `--non-color`, `--a11y` (115% + high contrast + non-color), and `--window WxH` (alongside `--small` 960×540 and `--full-hd` 1920×1080).
- **Non-color map cues (grayscale-verified)**:
  - Exact triangle-clipped diagonal/cross hatching (`map::hatch_cell`) differentiates faction control and contested territory strictly inside province polygons with zero border bleed.
  - Distinct map pin shapes: circle = own, diamond = ally, triangle = hostile/foreign.
  - Explicit text tags: `[AL]`/`[VY]`/`[--]` (Kestrel), `[NO]`/`[UK]`/`[DE]` etc. (theaters), `/P`/`/F`/`/H`/`/U` in Terrain mode, `[CUT]` on encircled units, and `[OK]`/`[INT]`/`[ESC]`/`[CUT]` on sea lanes.
  - `Tab` / `Shift+Tab` draws an outer brass focus square around the active province and auto-pans the camera when off-viewport.
- **Full keyboard playability**:
  - `F1` Supply Drill: `1` (link capacity diagnosis) → `Tab` (select Willow Ford 210) → `Enter` (issue order) → `Enter` (advance 2h) → `Enter` (return to campaign), `R` retry, `Esc` exit.
  - Main map & theaters: `Tab`/`Shift+Tab` cycle provinces, `1`–`9` or `[`/`]` select formation, `Enter`/`O` issue order, `Backspace`/`X` cancel order, `Space` play/pause, `F` toggle 6× speed, Arrow keys pan, `=`/`-`/`0`/`Home` zoom/fit, `V` cycle Front/Supply/Terrain, `R` reports, `K` save, `M` scenarios & 336h long mode, `L` EN/ES, `A`/`F2` accessibility.
- **Layout safety at `130%` scale**: `button()`, `text_fit()`, `center_fit()`, and `text_width()` prevent clipping and overlap across headers, footers, sea-lane/province pills, and the accessibility modal.

## Long Campaigns & Save Migration (`v1`–`v7`)

- **Configurable duration**: `DiplomaticCampaign` adds `end_hour: u32` with `#[serde(default = "default_end_hour", skip_serializing_if = "is_default_end_hour")]` (`MIN_CAMPAIGN_HOURS = 24`, `LONG_END = 336`, `MAX_CAMPAIGN_HOURS = 4320`).
  - Default `72h` saves **omit** `"end_hour"` and round-trip legacy JSON byte-identically.
  - Scenarios may declare `metadata.duration_hours` (validated at `/metadata/duration_hours` with `file:line:col` diagnostics).
  - Launch extended durations via **Scenarios [M]** → **Duration: 72h / 336h** (saved to separate `www-<slug>-336h-v<ver>.json` slots), or CLI `--long` / `--hours <N>`.
  - Header clock switches to `DAY {day} · H{hour} / {end}` when `end_hour > 72`.
  - Authoritative multiplayer (`src/net.rs`) honors extended `--max-hour` (tested through H96 in `tests/release.rs`).
- **Stability & conservation (`tests/release.rs`)**:
  - 336-hour (14-day) AI-vs-AI-vs-AI runs passed on `Three Valleys` (`v5`), `Skerry Strait` (`v6`), `Three Valleys Intel` (`v7`), and `Narvik 1940` (`v7`).
  - 720-hour (30-day) stability runs passed on `Narvik 1940` (`v7`) and `Three Valleys` (`v7`).
  - Asserted at H72/H168/H336/H720: `strength <= 100`, `political <= POLITICAL_CAP`, valid ownership/control, unique war/alliance/agreement IDs, no active trade during war/embargo, expired truces and recon sweeps purged, post-`end_hour` `tick()` is a no-op, mid-campaign save/reload (H168/H360) matches final JSON and SHA-256 byte-for-byte, and tampered `stock`, `end_hour < hour`, out-of-range `end_hour`, and `hour > end_hour` are rejected.
  - Backward compatibility verified for `v1` (`Game`), `v2` (`Campaign::new`), `v3` (`Campaign::strategy`), `v4` (`Campaign::operations` local & 111-province regional), `v5`, `v6`, `v7`, and `v7` long (`336h`).

## Release Packaging (`tools/package_release.py`)

Run `python3 tools/package_release.py --verify` after `cargo build --locked --release` to produce `target/release-pkg/WorldWideWar-<ver>-<os>-<arch>.(tar.gz|zip)` containing:

- `bin/`: `desktop`, `server`, `mp_client`, `validate`, `bench`, `sim`, `duel` (`.exe` on Windows)
- `scenarios/`, `assets/`, `mods/`
- `source/`: matching GPLv3 source snapshot (`Cargo.toml`, `Cargo.lock`, `src/`, `tests/`, `tools/`, `docs/`, etc.)
- `LICENSE`, `THIRD_PARTY_NOTICES.md`, `README.md`, `LAUNCH.txt`, `SHA256SUMS.txt`

`--verify` extracts the archive to a temporary directory, checks every SHA-256 entry in `SHA256SUMS.txt`, checks required license/source/binary files, and runs extracted `bin/validate`, `bin/server --help`, `bin/mp_client --help`, and `bin/sim`. `.github/workflows/build.yml` runs `validate` and `package_release.py --verify` and uploads `Release-${{ runner.os }}`.

## Measured Linux Results (`x86_64-linux`, `Intel(R) Xeon(R) CPU @ 2.00GHz`, 4 vCPUs, Software GL / Xvfb)

- `cargo fmt --check` / `cargo clippy --locked --all-targets -- -D warnings`: pass (0 warnings)
- `cargo test --locked`: **117 passed**, 0 failed, 2 ignored (`stress_25000`, `profile_picking`) *(post-polish `cargo test --locked --bin desktop`: **10 passed**, 0 failed, 1 ignored)*
- `cargo test --locked --no-default-features`: **107 passed**, 0 failed, 1 ignored (`stress_25000`)
- `KESTREL_EXCHANGE=export cargo test --locked --no-default-features --test exchange`: **7 passed** (8 scenarios, `linux -> linux`)
- `cargo run --locked --no-default-features --bin validate`: `PASS: 9 workspace checks clean · 0 errors`
- `python3 tools/mixed_mp.py --role local --bin-dir target/release`: `PASS: server + 2 peers matched byte-for-byte at H24 (narvik_1940)` (`reconnected=true`, `sha256=1f0219e1e6fdd6974872829038574d5750f2d035fba48914307da1a07a7d626d`)
- `python3 tools/package_release.py --verify`: `PASS: verified WorldWideWar-0.1.0-linux-x86_64.tar.gz` (`8,482,396` bytes post-polish; SHA-256 manifest, GPLv3 source, licenses, 7 binaries, 4 smoke checks)
- `bench` (seed 4, warmup 576, samples 4608): Kestrel batch=1 p50 `52.00 ns/tick`, p99 `213.00 ns/tick` (`10,320,015 ticks/s`); batch=512 p50 `25.02 ns/tick`, p99 `400.13 ns/tick` (`24,682,755 ticks/s`); Synthetic 25,000-node BFS p50 `239990.00 ns/tick`, p99 `421763.00 ns/tick` (`3,926 ticks/s`)
- `bench -- --long-campaign` (`Narvik 1940`, v7, 3 AI, 336h, 1 warmup + 2 measured runs = 672 ticks): p50 `83.34 µs/tick`, p99 `345.95 µs/tick` (`10,372 ticks/s`)
- `stress_25000`: 25,000 nodes, 49,650 links, 348 hops, 696 simulated hours, route search `21.00236 ms`
- `profile_picking`: 12 cells (2363 tris) `489.655 µs` build, 1× `24.404072 ms`, 4× `16.406743 ms` per 10,000 lookups; 111 cells (6876 tris) `5.082343 ms` build, 1× `11.202652 ms`, 4× `2.967386 ms`
- `tools/map_timing.py` (960×540 software GL, 300 frames, 100 clicks): local frame p50 `28.990 ms`, p99 `52.030 ms`, click p50 `88.872 ms`, p99 `113.514 ms`; regional frame p50 `36.678 ms`, p99 `54.740 ms`, click p50 `110.729 ms`, p99 `141.512 ms`
- **Packaged Xvfb playtests (`WorldWideWar-0.1.0-linux-x86_64.tar.gz` extracted `bin/desktop`)**:
  - Keyboard-only `F1` Supply Drill (`F1` → `1` → `Tab` → `Enter` ×3) + Kestrel order + `K` save verified (1 order recorded).
  - `--narvik --long --ui-scale 130 --high-contrast --non-color`: Accessibility overlay `[A]`, `DAY 01 · H000 / 336`, `Tab` focus frame, grayscale render, and `www-narvik-1940-336h-v7.json` (`end_hour == 336`) all verified and visually inspected post-polish with zero clipping or overlap.
  - `--full-hd --narvik --non-color` at `1920×1080` visually inspected cleanly.
  - Regression playtests (`playtest_content.py`, `playtest_mp.py` H16 byte-identical) passed prior to the 4-line `a11y_panel` / `center_fit` / pill baseline polish tweak.

## Open Checks & Platform Gaps

- **Windows CI & release package**: Native Windows build, 8-scenario Windows ↔ Linux exchange, Windows desktop playtest, and `WorldWideWar-0.1.0-windows-x86_64.zip` have not yet run on unpushed local commits (Steps 18–23).
- **Mixed Windows ↔ Linux live multiplayer**: Cross-host live TCP session using `tools/mixed_mp.py --role host|peer` remains pending.
- **Human usability & physical hardware**: Step 13 first-time human player observation ([docs/step13.md](step13.md)), screen-reader / OS AT integration, hardware GPU frame times, and physical display latency remain unmeasured.
