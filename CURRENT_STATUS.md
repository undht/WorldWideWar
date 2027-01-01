# Active step 02 — desktop playtest

Next run `cargo run --locked --release` in a graphical session. Follow [Step 02](ROADMAP.md) on Windows and Linux. Record the OS, resolution, clipping, pause and restart behavior, arrival forecasts versus actual arrivals, and a save/load during the closure. Native desktop interaction, frame pacing and usability remain unverified.

## Step 01 — Kestrel regression trace

Revision `ca09b8c` adds [three integration tests](tests/kestrel.rs) without changing gameplay. The seed 4 trace scripts both sides, checks all 72 hours of combat power and freezes the result after H72. The H26 reload matches the uninterrupted campaign for all 46 remaining ticks, including a new order at H35. A same-seed simulation restart reproduces the final state and log.

| Completed hours | Points | Stock | Hours short |
|---|---|---|---|
| 22 | 45 / 2 | 401 / 400 | 7 / 7 |
| 30 | 45 / 2 | 401 / 400 | 15 / 15 |
| 72 | 48 / 24 | 198 / 198 | 20 / 20 |

Local Linux checks passed with `cargo test --locked --test kestrel`, `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (5 passed) and `cargo build --locked --release`. Reopening rail one hour early in a temporary copy caused the expected failure at H29.

[Native builds for ca09b8c](https://github.com/undht/WorldWideWar/actions/runs/53154168638) passed tests, release compilation and artifact upload on both Windows and Linux.

## First prototype

Across 20 seeds with sides swapped, the forecast policy won 40/40 against always using rail and experienced 10 shortage hours versus 842. This simple baseline ignores a guaranteed rail closure. The result says little about performance against adaptive players.

The 12 locations are schematic. Orders apply immediately at the current simulation hour. Shared capacity splits evenly with odd units alternating by hour. Both sides receive supplies before simultaneous combat. Equal final scores leave the town contested.
