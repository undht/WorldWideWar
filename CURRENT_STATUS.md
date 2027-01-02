# Kestrel Crossing · Steps 14–16

Run `cargo run --locked --release` for the local map or append ` -- --region` for the regional campaign. Switching campaigns pauses play. Each has a separate save slot. See [save rules and exchange](docs/step03.md) for v2 compatibility and v3 replay order.

- **14** · The [region](docs/region.md) adds 99 provinces to the original 12. Zoom changes which labels, capacities and unit stacks appear. Front, Supply and Terrain are available on both maps. The 25,000-node test exercises the routing graph only.
- **15** · [Industry](docs/industry.md) tracks steel, cloth, manpower, two production queues and replacements. On the 1280 × 720 Linux release build, assigning all four factories to rifles stopped both replacements at H1. The panel identified the empty kit queue. Restoring two kit factories supplied both replacements at H2.
- **16** · [Staff office](docs/staff.md) adds a research slot, doctrine, per-brigade design and linked commands. In the seed 5 regression, radios gave Alder three extra attack power and changed the H7 outcome at Stonecut from defeat to capture after reload. A group can switch to the shorter railway when it reopens at H30. If one brigade would miss H72 the entire order is refused.

### Verification at `3c8f614`

Linux passed `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (60 tests), `cargo test --locked --no-default-features` (50 tests) and `cargo build --locked --release`. Both explicit [release workloads](docs/region.md) passed. The Linux desktop test saved a linked order with research and production choices, restarted and verified byte-identical save data after loading.

[Native CI](https://github.com/undht/WorldWideWar/actions/runs/53296064591) passed both test suites, release builds, the routing workload and the Windows ↔ Linux exchanges for v1, v2 and v3. Each direction matched H0–H72, reloaded at H26 and rejected edited save data.

[Desktop CI](https://github.com/undht/WorldWideWar/actions/runs/53296064620) passed the Windows gameplay checks and both 6× timing runs. The 960 × 540 Windows test repeated the shortage drill, recovered production after a reload and advanced research. Moving from 12 to 111 provinces raised frame p99 from 20.07 to 25.23 ms on Linux and from 50.70 to 61.80 ms on Windows. Click p99 rose from 53.55 to 74.42 ms and from 139.58 to 179.97 ms respectively. Both used software rendering. Hardware GPU performance remains unmeasured.

**Next engineering step** · Step 17 covers front planning, reserves, encirclement and weather. Start with a scenario that cuts a supply route and measures opponent order reversals. The Step 13 first-time player observation is still pending.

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
