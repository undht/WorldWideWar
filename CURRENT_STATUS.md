# Kestrel Crossing · Step 17

Start a fresh local campaign with `cargo run --locked --release` or add ` -- --region` for the larger map. Select a brigade and province, press **P**, then choose **Hold reserve** or **Auto reserve**. [Front orders](docs/operations.md) explains deployment and the [weather guide](docs/logistics17.md) covers capacity, alternate supply routes and encirclement.

### Verified behavior at `f250856`

- In the [Reed Junction exercise](docs/relief.md), Adaptive restored the 1st Rifles' supply route by H8 in all 24 seeds. It issued one relief order per run. Fixed restored none by H8. In the separate moving-reserve case, Adaptive redirected an existing march once at H4, then held that course until recapture at H13. Overall campaign balance remains unmeasured under v4.
- The 1280 × 720 Linux desktop test exercised holding, committing, stopping and automatically deploying a reserve, a captured depot, the forecast, end-of-campaign attrition and restoring a paused plan. A real Step 16 regional save round-tripped unchanged. Restarting created a separate v4 save that preserved the new plan. See [save rules](docs/step03.md).
- Linux passed `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (80 tests), `cargo test --locked --no-default-features` (70 tests) and `cargo build --locked --release`. The two [explicit release workloads](docs/region.md) passed, including a 348-hop route on the 25,000-node graph.

[Native CI](https://github.com/undht/WorldWideWar/actions/runs/53297989451) passed on Windows and Linux. Both directions of the exchange matched all four formats from H0 through H72, including reload at H26. The v4 check rejected an edited isolation count. The 25,000-node route search took 7.53 ms on Linux and 8.94 ms on Windows.

[Desktop CI](https://github.com/undht/WorldWideWar/actions/runs/53297989437) verified manual and automatic orders, restart, reload, tutorial and factory controls on Windows. The [6× timing method](docs/region.md) measured 300 frames and 100 layer clicks per map with software OpenGL at 960 × 540.

| Platform | Frame p99, 12 provinces | Frame p99, 111 provinces | Click p99, 12 provinces | Click p99, 111 provinces |
|---|---:|---:|---:|---:|
| Linux | 17.31 ms | 21.44 ms | 45.56 ms | 54.93 ms |
| Windows | 43.04 ms | 54.11 ms | 123.12 ms | 154.98 ms |

Hardware GPU and physical display latency remain unmeasured. Desktop tests do not establish the five-minute usability target from Step 13.

**Next engineering step** · Step 18 covers politics, trade, diplomacy, occupation and peace. Begin with a test that tracks ownership and control as three countries form an alliance, fight and settle territory.

## Steps 14–16

Run `cargo run --locked --release` for the local map or append ` -- --region` for the regional campaign. Switching campaigns pauses play. Each has a separate save slot. See [save rules and exchange](docs/step03.md) for v2 compatibility and v3 replay order.

- **14** · The [region](docs/region.md) adds 99 provinces to the original 12. Zoom changes which labels, capacities and unit stacks appear. Front, Supply and Terrain are available on both maps. The 25,000-node test exercises the routing graph only.
- **15** · [Industry](docs/industry.md) tracks steel, cloth, manpower, two production queues and replacements. On the 1280 × 720 Linux release build, assigning all four factories to rifles stopped both replacements at H1. The panel identified the empty kit queue. Restoring two kit factories supplied both replacements at H2.
- **16** · [Staff office](docs/staff.md) adds a research slot, doctrine, per-brigade design and linked commands. In the seed 5 regression, radios gave Alder three extra attack power and changed the H7 outcome at Stonecut from defeat to capture after reload. A group can switch to the shorter railway when it reopens at H30. If one brigade would miss H72 the entire order is refused.

### Verification at `3c8f614`

Linux passed `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (60 tests), `cargo test --locked --no-default-features` (50 tests) and `cargo build --locked --release`. Both explicit [release workloads](docs/region.md) passed. The Linux desktop test saved a linked order with research and production choices, restarted and verified byte-identical save data after loading.

[Native CI](https://github.com/undht/WorldWideWar/actions/runs/53296064591) passed both test suites, release builds, the routing workload and the Windows ↔ Linux exchanges for v1, v2 and v3. Each direction matched H0–H72, reloaded at H26 and rejected edited save data.

[Desktop CI](https://github.com/undht/WorldWideWar/actions/runs/53296064620) passed the Windows gameplay checks and both 6× timing runs. The 960 × 540 Windows test repeated the shortage drill, recovered production after a reload and advanced research. Moving from 12 to 111 provinces raised frame p99 from 20.07 to 25.23 ms on Linux and from 50.70 to 61.80 ms on Windows. Click p99 rose from 53.55 to 74.42 ms and from 139.58 to 179.97 ms respectively. Both used software rendering. Hardware GPU performance remains unmeasured.

## Step 13 implemented · first-time player observation pending

The default game is the province campaign. Run `cargo run --locked --release` and open **Tutorial** or press **F1**. The supply drill and H72 summary are in `src/bin/atlas/tutorial.rs` and `summary.rs`. No save migration is needed. The map at `3f99b2c` was retained and its screen orientation corrected.

At `ccc5675`, Linux passed `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (41 tests) and `cargo build --locked --release`. A developer checked the drill, save isolation and debrief at 1280 × 720 and the map at 1920 × 1080. The Windows playtest now exercises the drill and H72 flow.

Next record a first-time player's result using the [five-minute protocol](docs/step13.md). The developer test cannot establish this usability target.

## Steps 06–12

- [Native CI](https://github.com/undht/WorldWideWar/actions/runs/53158665035) passed Windows and Linux test suites, release builds, benchmarks and both directions of the save exchange.
- [Windows playtest](https://github.com/undht/WorldWideWar/actions/runs/53158665046) passed classic and map flows, including orders, side changes, restart and reload. These scripted checks cannot establish whether a new player understands the interface.
- [Movement and supply](docs/network.md) and [opponent trials](docs/opponent.md) document the rules. Adaptive won 25/40, split 5/20 as Alder and 20/20 as Veyra. The starting positions favor Veyra.

## Completed through Step 05

- **01** · [Regression trace](tests/kestrel.rs). Seed 4, two route changes and the eight-hour rail closure yield 48–24 points after 72 hours. Replaying a save from H26 and restarting from the seed preserve the final state.
- **02** · [Desktop playtest](docs/step02.md). Fixed the moving arrival label and outdated closure notice. Checked Linux and native Windows with software graphics. The Windows taskbar covered the bottom margin on the small test display. Hardware rendering and high-DPI behavior remain unverified.
- **03** · [Save exchange](docs/step03.md). Both native jobs matched all 73 states and rejected a modified score in [CI](https://github.com/undht/WorldWideWar/actions/runs/53155082444).
- **04** · [Headless timings](docs/step04.md). Keep full-game ticks separate from synthetic graph searches. Compare multiple runs on equivalent hosts. At 0e70860 the benchmark reports samples below clock resolution explicitly.
- **05** · [Kestrel graph](scenarios/kestrel.json). The two original corridors are validated independently of legacy combat and save data. The desktop still draws a schematic. Graph-based movement and supply come later.

Local checks at 0e70860 passed with `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (16 tests), `cargo build --locked --release` and `cargo run --locked --release --no-default-features --bin bench`. CI builds both native clients and runs the exchange on pushes. The Windows playtest is separately dispatchable.
