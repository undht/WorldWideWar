# Step 13 implemented · first-time player observation pending

The default game is the province campaign. Run `cargo run --locked --release` and open **Tutorial** or press **F1**. The supply drill and H72 summary are in `src/bin/atlas/tutorial.rs` and `summary.rs`. No save migration is needed. The map at `3f99b2c` was retained and its screen orientation corrected.

At `ccc5675`, Linux passed `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (41 tests) and `cargo build --locked --release`. A developer checked the drill, save isolation and debrief at 1280 × 720 and the map at 1920 × 1080. The Windows playtest now exercises the drill and H72 flow.

Next record a first-time player's result using the [five-minute protocol](docs/step13.md). The developer test cannot establish this usability target. Step 14 is the next engineering milestone.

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
