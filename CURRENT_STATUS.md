# WorldWideWar · Step 19 (Linux verified · Windows CI pending)

Launch **Kestrel Crossing** with `cargo run --locked --release`, append `-- --region` for the 111-province map, `-- --diplomacy` for **Three Valleys** (`v5`), or `-- --maritime` for **Skerry Strait** (`v6`; also reachable via **Three Valleys [D] → Skerry Strait**). See [Skerry Strait guide](docs/maritime.md) for air missions, naval routes, convoys, escorts and amphibious landings, [Three Valleys guide](docs/diplomacy.md) for politics/diplomacy/peace, and [save rules](docs/step03.md) for `v1`–`v6` coexistence and tick order.

### Step 19 implemented and verified on Linux (`x86_64-linux`, Intel Xeon @ 2.00 GHz)

- **19A–19B** · Added failing-first regression suite [tests/maritime.rs](tests/maritime.rs) and maritime scenario [Skerry Strait](scenarios/skerry_strait.json) (`Alder`, `Barrow`, `Corva`; 14 provinces, 7 ports, 5 sea lanes, `initial_wars: [[1, 3]]`, starting convoys/escorts/raiders/air wings; no land bridge to Corva's island). Extended `Theater` (`SeaLaneId`, `SeaLaneSpec`, `ports`, `sea_lanes`, `initial_wars`, `route_with_edges`) and documented `v6` coexistence and 8-step tick order in [docs/step03.md](docs/step03.md). All `v1`–`v5` saves and maps remain byte-compatible.
- **19C–19D** · Implemented [src/diplomacy/maritime.rs](src/diplomacy/maritime.rs) (`version: 6`, `MaritimeState`, `MaritimeCountry`, `LaneSnapshot`, `AirMissionKind`, `AirZone`, `AirMissionOrder`), four atomic `DiplomacyAction` variants (`AssignEscorts`, `AssignRaiders`, `AssignAirMission`, `BuildConvoys`), exact hourly upkeep (`4` stock/escort, `2` stock/raider, `3` stock/air wing; air grounded in `Storm` at `0` cost/`0` effect; unaffordable missions stand down without negative stock), convoy construction (`2` steel + `2` PC → `+3` convoys), sea-lane supply & trade routing, exact `delivery_lost` counterfactual accounting, convoy sinkings (`net / 3`), amphibious landing penalty (`-3` combat power), Close Air Support vs. Air Superiority, cut sea-lane isolation/attrition/retreat capture, and visible-state maritime/air AI in [src/diplomacy/ai.rs](src/diplomacy/ai.rs).
  - **Identical-route comparison (`tests/maritime.rs`, H18–H22 Clear, seed 4, Southern Passage cap `8`, 2 brigades)**: Normal delivered `32` (`0` lost, `0` convoys lost, `0` escort stock); Interdicted (1 raider + 1 air interdiction, net `6`) delivered `8` (`24` delivery lost, `8` convoys lost); Escorted (same interdiction + 2 escorts + 1 Air Superiority) recovered `32` (`0` delivery/convoys lost) at an exact escort cost of `44` depot stock (`11/h`).
- **19E** · Added discoverable **Skerry Strait** switching (`--maritime`/`--skerry` CLI and bottom-right button in `TheaterDesk`), dashed sea-lane rendering with capacity/interdiction/cut pills, port rings, air mission badges, and the **Air & Naval [N]** modal ([src/bin/atlas/maritime_panel.rs](src/bin/atlas/maritime_panel.rs)) saving to `www-skerry-strait-v6.json`. Verified visually at 1280 × 720 under Xvfb (Kestrel → Three Valleys → Skerry Strait → convoy build, escorts & Air Superiority → amphibious landing on Red Shore under live AI Corva raiding/interdiction → Supply & Front views → byte-identical Restart + Load reload), and re-verified Three Valleys `v5` desktop flow with zero regressions.
- **19F** · Extended [tests/exchange.rs](tests/exchange.rs) with `maritime-v6.json` / `maritime-v6-trace.json` (H0–H72 replay, H26 reload during interdicted beachhead, tampered escort-cost rejection), extended [tools/playtest.ps1](tools/playtest.ps1) with Skerry Strait checks, and added [docs/maritime.md](docs/maritime.md).

### Measured Linux verification commands & results

- `cargo fmt --check` — pass
- `cargo clippy --locked --all-targets -- -D warnings` — pass
- `cargo test --locked` — **96 passed**, 0 failed, 2 ignored (`stress_25000`, `profile_picking`)
- `cargo test --locked --no-default-features` — **86 passed**, 0 failed, 1 ignored (`stress_25000`)
- `KESTREL_EXCHANGE=export cargo test --locked --no-default-features --test exchange -- --nocapture` — all 5 exchange tests (`v1`/`v2`, `v3`, `v4`, `v5`, `v6`) passed locally (`linux -> linux`)
- `cargo build --locked --release` — pass
- `cargo run --locked --release --no-default-features --bin bench` (seed 4, warmup 576, samples 4608): Kestrel batch=1 p50 `50.00 ns/tick`, p99 `135.00 ns/tick`; batch=512 p50 `25.57 ns/tick`, p99 `403.42 ns/tick`; Synthetic 25,000-node BFS p50 `202748.00 ns/tick`, p99 `700329.00 ns/tick`
- `cargo test --release --locked --no-default-features --test region stress_25000 -- --ignored --nocapture` — 25,000 nodes, 49,650 links, 348 hops, 696 simulated hours, route search `19.71 ms`
- `cargo test --release --locked --bin desktop profile_picking -- --ignored --nocapture` — 12 cells (2363 tris): 1× `24.34 ms`, 4× `15.63 ms` per 10,000 lookups; 111 cells (6876 tris): 1× `7.15 ms`, 4× `3.16 ms`
- `KESTREL_XVFB=1 LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a python3 tools/map_timing.py target/release/desktop` (960 × 540 software GL, 300 frames, 100 clicks): local frame p50 `30.85 ms`, p99 `43.08 ms`, click p50 `93.43 ms`, p99 `110.36 ms`; regional frame p50 `41.29 ms`, p99 `62.00 ms`, click p50 `123.79 ms`, p99 `159.79 ms`

### Platform gaps and open checks

- **Windows CI pending (Steps 18 & 19)** · Native Windows build, Windows ↔ Linux bidirectional `v1`–`v6` save exchange (`.github/workflows/build.yml`) and Windows Desktop playtest (`.github/workflows/playtest.yml` including Three Valleys and Skerry Strait checks in `tools/playtest.ps1`) have not yet run on Steps 18–19 (`main` is 2 commits ahead of `origin/main` once Step 19 commits). Keep Steps 18 and 19 open in [ROADMAP.md](ROADMAP.md) until Windows and Linux CI pass on the pushed commit.
- **Unmeasured** · Hardware GPU rendering, physical display latency, broad multi-seed AI balance across v4/v5/v6, and Step 13 first-time human player five-minute observation ([docs/step13.md](docs/step13.md)) remain open.

**Next exact action** · Push local `main` (Steps 18–19) when authorized, verify `.github/workflows/build.yml` (Windows ↔ Linux `v1`–`v6` exchange) and `.github/workflows/playtest.yml` (Windows desktop playtests + screenshots), mark Steps 18 and 19 complete in [ROADMAP.md](ROADMAP.md), then begin Step 20 (intelligence, uncertainty and coalition planning — starting with a failing test proving unseen enemy movements leave AI orders unchanged until observed).

## Earlier verified milestones

- **Step 18** (`320abfa`, Linux verified) · [Three Valleys](docs/diplomacy.md) three-country politics, trade, diplomacy, occupation and peace (`v5`). Windows CI pending.
- **Step 17** (`f250856` / `f48ea98`) · Front plans, reserves, encirclement, attrition, six-hour weather and AI relief (24/24 seeds in [Reed Junction](docs/relief.md)). Passed [Native CI](https://github.com/undht/WorldWideWar/actions/runs/53297989451) and [Desktop CI](https://github.com/undht/WorldWideWar/actions/runs/53297989437).
- **Steps 14–16** (`3c8f614`) · 111-province regional map, [industry queues](docs/industry.md), [staff office](docs/staff.md) and linked orders.
- **Step 13** (`ccc5675`) · F1 tutorial and H72 debrief implemented; genuine first-time player observation still pending.
- **Steps 01–12** · Classic Kestrel (`v1`), province campaign (`v2`), Windows/Linux exchange, routing/supply graph, simultaneous combat and adaptive opponent.
