# WorldWideWar · Step 18 (Linux verified · Windows CI pending)

Launch **Kestrel Crossing** with `cargo run --locked --release`, append `-- --region` for the 111-province map, or click **Three Valleys** (hotkey **D**) / run `cargo run --locked --release -- --diplomacy` for the three-country campaign. See [Three Valleys guide](docs/diplomacy.md) for politics, trade, alliances, occupation vs. legal ownership and peace terms, and [save rules](docs/step03.md) for `v1`–`v5` coexistence and tick order.

### Step 18 implemented and verified on Linux (`x86_64-linux`, Intel Xeon @ 2.00 GHz)

- **18A–18B** · Added data-driven multi-country scenario [Three Valleys](scenarios/three_valleys.json) (`Alder`, `Barrow`, `Corva`; 15 provinces, depots, rail links, 6 brigades) and `frontier::diplomacy` (`CountryId`, `UnitId`, `AllianceId`, `WarId`, `OfferId`, `AgreementId`, `ProposalId`, `Theater`, `DiplomaticCampaign`, `version: 5`). Legal ownership (`owners`), current occupation (`controllers`), alliance membership, war participation (`leader_attacker`/`leader_defender`), formation ownership and static scenario defaults are kept distinct. All `v1`–`v4` formats, Kestrel scenarios and save slots remain unchanged.
- **18C–18D** · Implemented Political Capital (`+1/h` while holding own depot, cap `60`), `WarEconomy` (8 PC, `+1` factory, `+2` rifles/kits), `RequisitionSupplies` (4 PC, `+40` supply, `+2` steel/cloth, 6h cooldown), embargoes (2 PC), recurring hourly trade offers/agreements with route checks and strict global conservation, simultaneous action resolution (`apply_simultaneous`), neutral territory restrictions, allied movement/supply access, coalition combat (order-independent, liberation restores legal owner, occupation updates `controllers` without mutating `owners`), occupation vs. ownership production (50% resources and 0 recruits on occupied land), captured-depot disruption, atomic peace treaty validation (rejects contradictory, duplicate, conflicting-claim, neutral, stale or repeated settlements; relocates transferred depots; displaces illegal units; enforces truce) and visible-information legal-order AI (`src/diplomacy/ai.rs`).
- **18E** · Added the discoverable **Three Valleys [D]** entry button on Kestrel and full multi-country desktop view (`src/bin/atlas/theater_ui.rs`, `diplomacy_panel.rs`) with inset occupation overlays (`[OCC X]`), owner-vs-controller inspector, Relations & Politics, Trade composer, interactive Peace Conference, N-country Industry/Staff/Reports/Summary panels and `www-three-valleys-v5.json` save/load. Verified end-to-end at 1280 × 720 under Xvfb with software OpenGL (Kestrel -> Three Valleys -> AI Barrow ratifies alliance & trade -> war on Corva -> coalition occupation -> Restart + Load byte-identical save -> Peace Conference transfer ratified by AI Corva -> borders & displaced units settled) and visually inspected rendered screenshots.
- **18F** · Extended [tests/exchange.rs](tests/exchange.rs) with `diplomacy-v5.json` / `diplomacy-v5-trace.json` (H0–H72 replay, H26 reload during active occupation through H30 transfer and H45 three-country alliance, tampered legal-ownership rejection). Extended [tools/playtest.ps1](tools/playtest.ps1) with Three Valleys checks for Windows Desktop CI.

### Measured Linux verification commands & results

- `cargo fmt --check` — pass
- `cargo clippy --locked --all-targets -- -D warnings` — pass
- `cargo test --locked` — **91 passed**, 0 failed, 2 ignored (`stress_25000`, `profile_picking`)
- `cargo test --locked --no-default-features` — **81 passed**, 0 failed, 1 ignored (`stress_25000`)
- `KESTREL_EXCHANGE=export cargo test --locked --no-default-features --test exchange -- --nocapture` — all 4 exchange tests (`v1`, `v2`, `v3`, `v4`, `v5`) passed locally (`linux -> linux`)
- `cargo build --locked --release` — pass
- `cargo run --locked --release --no-default-features --bin bench` (seed 4, warmup 576, samples 4608): Kestrel batch=1 p50 `51.00 ns/tick`, p99 `138.00 ns/tick`; batch=512 p50 `25.68 ns/tick`, p99 `390.68 ns/tick`; Synthetic 25,000-node BFS p50 `201580.00 ns/tick`, p99 `268823.00 ns/tick`
- `cargo test --release --locked --no-default-features --test region stress_25000 -- --ignored --nocapture` — 348 hops, 696 simulated hours, route search `28.45 ms`
- `cargo test --release --locked --bin desktop profile_picking -- --ignored --nocapture` — 12 cells (2363 tris): 1× `18.68 ms`, 4× `16.04 ms` per 10,000 lookups; 111 cells (6876 tris): 1× `7.32 ms`, 4× `3.32 ms`
- `KESTREL_XVFB=1 LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a python3 tools/map_timing.py target/release/desktop` (960 × 540 software GL, 300 frames, 100 clicks): local frame p99 `38.64 ms`, click p99 `103.96 ms`; regional frame p99 `49.30 ms`, click p99 `124.73 ms`

### Platform gaps and open checks

- **Windows CI pending** · Native Windows build, Windows ↔ Linux bidirectional `v1`–`v5` save exchange (`.github/workflows/build.yml`) and Windows Desktop playtest (`.github/workflows/playtest.yml` including updated `tools/playtest.ps1`) have not yet been run on this revision. Keep Step 18 open in [ROADMAP.md](ROADMAP.md) until both Windows and Linux CI pass on the pushed commit.
- **Unmeasured** · Hardware GPU rendering, physical display latency, overall v4/v5 AI balance across broad seed suites, and Step 13 first-time human player five-minute observation ([docs/step13.md](docs/step13.md)) remain open.

**Next exact action** · Push this commit to `origin/main` (when authorized), monitor `.github/workflows/build.yml` (Windows ↔ Linux `v1`–`v5` exchange) and `.github/workflows/playtest.yml` (Windows desktop playtest + screenshots), verify both pass, then mark Step 18 complete in [ROADMAP.md](ROADMAP.md) before starting Step 19 (air missions, naval routes, convoys and amphibious operations).

## Earlier verified milestones

- **Step 17** (`f250856` / `f48ea98`) · Front plans, reserves, encirclement, attrition, six-hour weather and AI relief (24/24 seeds in [Reed Junction](docs/relief.md)). Passed [Native CI](https://github.com/undht/WorldWideWar/actions/runs/53297989451) and [Desktop CI](https://github.com/undht/WorldWideWar/actions/runs/53297989437).
- **Steps 14–16** (`3c8f614`) · 111-province regional map, [industry queues](docs/industry.md), [staff office](docs/staff.md) and linked orders.
- **Step 13** (`ccc5675`) · F1 tutorial and H72 debrief implemented; genuine first-time player observation still pending.
- **Steps 01–12** · Classic Kestrel (`v1`), province campaign (`v2`), Windows/Linux exchange, routing/supply graph, simultaneous combat and adaptive opponent.
