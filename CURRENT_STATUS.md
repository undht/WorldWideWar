# Step 13 — tutorial and campaign summary

Continue from `3f99b2c`. The 12-province campaign is the default desktop mode. Use `--classic` for the original two-route game. The map, camera, inspector, country selection, orders, supply, combat and adaptive opponent are implemented.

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
