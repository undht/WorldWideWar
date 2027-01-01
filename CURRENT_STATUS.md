# Active step 01 — Kestrel regression trace

Baseline 5669f73. Windows and Linux tests and release builds passed in [run 53153478926](https://github.com/undht/WorldWideWar/actions/runs/53153478926). Desktop interaction remains unverified.

Next read src/lib.rs and add a fixed 72-hour trace in tests/kestrel.rs per [the roadmap](ROADMAP.md). No gameplay changes in the planning update.

## First prototype

Linux debug build, cargo test (two tests), cargo fmt and cargo clippy --all-targets -- -D warnings passed. No local graphical display or Windows runtime. Native desktop launch, frame pacing and usability remain unverified.

Across 20 seeds with sides swapped, the forecast policy won 40/40 against always using rail and experienced 10 shortage hours versus 842. This simple baseline ignores a guaranteed rail closure. The result says little about performance against adaptive players.

The 12 locations are schematic. Orders apply immediately at the current simulation hour. Shared capacity splits evenly with odd units alternating by hour. Both sides receive supplies before simultaneous combat. Equal final scores leave the town contested.
