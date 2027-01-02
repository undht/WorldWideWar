# WorldWideWar · Step 20 (Linux verified · Windows CI pending)

Launch **Kestrel Crossing** with `cargo run --locked --release`, append `-- --region` for the 111-province map, `-- --diplomacy` for **Three Valleys** (`v5`), `-- --maritime` for **Skerry Strait** (`v6`), or `-- --intel` for **Three Valleys Intel & Fog** (`v7`; also reachable via **Three Valleys [D] → Enable Intel & Fog [I]**). See [Intel & Coalition guide](docs/intel.md), [Skerry Strait guide](docs/maritime.md), [Three Valleys guide](docs/diplomacy.md), and [save rules](docs/step03.md) for `v1`–`v7` coexistence and tick order.

### Step 20 implemented and verified on Linux (`x86_64-linux`, Intel Xeon @ 2.00 GHz)

- **20A** · Created failing-first regression suite [tests/intel.rs](tests/intel.rs) (4 tests: hidden enemy movement/order/stock invariance, allied shared sight & coalition target coordination, `v7` replay/tamper rejection/recon expiry, and maritime unwatched-raider fog + Air Recon).
- **20B–20C** · Documented `v7` coexistence and tick order in [docs/step03.md](docs/step03.md), added [src/diplomacy/intel.rs](src/diplomacy/intel.rs) (`VERSION_INTEL = 7`, `IntelState`, `CountryIntel`, `ObservedUnit`, `ReconSweep`, `SightSource`, strictly isolated `IntelView`), added `AirMissionKind::Recon` in [src/diplomacy/maritime.rs](src/diplomacy/maritime.rs), added `DeployRecon` (`2` PC, `3`h sweep covering target + neighbors) and `SetCoalitionFocus` (free, alliance-only) in [src/diplomacy/actions.rs](src/diplomacy/actions.rs), wired tick refresh/combat contact/sea-lane encounters/expiry into [src/diplomacy/sim.rs](src/diplomacy/sim.rs), and implemented `ai::decide_with_intel(theater, &IntelView)` in [src/diplomacy/ai.rs](src/diplomacy/ai.rs). Because `IntelView` omits enemy `path`, `remaining`, `sea_transit`, `supply`, `isolated`, unseen units, enemy stocks and unwatched raiders, hidden state cannot leak into AI orders at compile time. All `v1`–`v6` saves and rules remain byte-compatible.
- **20D** · Added [src/bin/atlas/intel_panel.rs](src/bin/atlas/intel_panel.rs) (**Intelligence & Coalition [I]** overlay), fog-of-war map shading (`[?]`), stale sighting indicators (`H<hour>*`), cyan recon rings, brass coalition focus diamonds, fog-safe hover/province inspector in [src/bin/atlas/theater_ui.rs](src/bin/atlas/theater_ui.rs), `Recon` mission button in [src/bin/atlas/maritime_panel.rs](src/bin/atlas/maritime_panel.rs), and `--intel` / `--fog` launch mode (`www-three-valleys-intel-v7.json`) in [src/bin/atlas/mod.rs](src/bin/atlas/mod.rs). Verified visually at 1280 × 720 under Xvfb (`intel`, `diplomacy` and `maritime` modes).
- **20E** · Extended [tests/exchange.rs](tests/exchange.rs) with `intel-v7.json` / `intel-v7-trace.json` (H0–H72 replay, H26 reload during active coalition war & recon sweep, tampered `coalition_focus` rejection), extended [tools/playtest.ps1](tools/playtest.ps1) with Intel v7 checks, and added [docs/intel.md](docs/intel.md).

### Measured Linux verification commands & results

- `cargo fmt --check` — pass
- `cargo clippy --locked --all-targets -- -D warnings` — pass
- `cargo test --locked` — **101 passed**, 0 failed, 2 ignored (`stress_25000`, `profile_picking`)
- `cargo test --locked --no-default-features` — **91 passed**, 0 failed, 1 ignored (`stress_25000`)
- `KESTREL_EXCHANGE=export cargo test --locked --no-default-features --test exchange -- --nocapture` — all 6 exchange tests (`v1`/`v2`, `v3`, `v4`, `v5`, `v6`, `v7`) passed locally (`linux -> linux`)
- `cargo build --locked --release` — pass
- `cargo run --locked --release --no-default-features --bin bench` (seed 4, warmup 576, samples 4608): Kestrel batch=1 p50 `58.00 ns/tick`, p99 `314.00 ns/tick`; batch=512 p50 `24.63 ns/tick`, p99 `581.89 ns/tick`; Synthetic 25,000-node BFS p50 `211873.00 ns/tick`, p99 `549920.00 ns/tick`
- `cargo test --release --locked --no-default-features --test region stress_25000 -- --ignored --nocapture` — 25,000 nodes, 49,650 links, 348 hops, 696 simulated hours, route search `18.72 ms`
- `cargo test --release --locked --bin desktop profile_picking -- --ignored --nocapture` — 12 cells (2363 tris): 1× `17.71 ms`, 4× `17.05 ms` per 10,000 lookups; 111 cells (6876 tris): 1× `7.12 ms`, 4× `2.88 ms`
- `KESTREL_XVFB=1 LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a python3 tools/map_timing.py target/release/desktop` (960 × 540 software GL, 300 frames, 100 clicks): local frame p50 `30.66 ms`, p99 `41.68 ms`, click p50 `93.13 ms`, p99 `115.34 ms`; regional frame p50 `40.23 ms`, p99 `58.70 ms`, click p50 `120.40 ms`, p99 `154.36 ms`

### Platform gaps and open checks

- **Windows CI pending (Steps 18, 19 & 20)** · Native Windows builds, Windows ↔ Linux bidirectional `v1`–`v7` save exchange (`.github/workflows/build.yml`) and Windows Desktop playtests (`.github/workflows/playtest.yml` including Three Valleys, Skerry Strait and Intel v7 checks in `tools/playtest.ps1`) have not yet run on local commits `320abfa`, `ed4dd06` and this Step 20 commit. Leave Steps 18–20 open in [ROADMAP.md](ROADMAP.md) until both Windows and Linux CI pass on the pushed commit.
- **Unmeasured** · Hardware GPU rendering, physical display latency, broad multi-seed AI balance across v4–v7, and Step 13 first-time human player five-minute observation ([docs/step13.md](docs/step13.md)) remain open.

**Next exact action** · Push local `main` (Steps 18–20) when authorized, verify `.github/workflows/build.yml` (Windows ↔ Linux `v1`–`v7` exchange) and `.github/workflows/playtest.yml` (Windows desktop playtests + screenshots), mark Steps 18–20 complete in [ROADMAP.md](ROADMAP.md), then begin **Step 21** (original historical scenarios, localization resources, license tracking and mod validation reporting bad content with file locations).

## Earlier verified milestones

- **Step 19** (`ed4dd06`, Linux verified) · [Skerry Strait](docs/maritime.md) air missions, naval routes, convoys, escorts and amphibious operations (`v6`). Windows CI pending.
- **Step 18** (`320abfa`, Linux verified) · [Three Valleys](docs/diplomacy.md) three-country politics, trade, diplomacy, occupation and peace (`v5`). Windows CI pending.
- **Step 17** (`f250856` / `f48ea98`) · Front plans, reserves, encirclement, attrition, six-hour weather and AI relief (24/24 seeds in [Reed Junction](docs/relief.md)). Passed [Native CI](https://github.com/undht/WorldWideWar/actions/runs/53297989451) and [Desktop CI](https://github.com/undht/WorldWideWar/actions/runs/53297989437).
- **Steps 14–16** (`3c8f614`) · 111-province regional map, [industry queues](docs/industry.md), [staff office](docs/staff.md) and linked orders.
- **Step 13** (`ccc5675`) · F1 tutorial and H72 debrief implemented; genuine first-time player observation still pending.
- **Steps 01–12** · Classic Kestrel (`v1`), province campaign (`v2`), Windows/Linux exchange, routing/supply graph, simultaneous combat and adaptive opponent.
