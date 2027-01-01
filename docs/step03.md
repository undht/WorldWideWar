# Windows and Linux save exchange

Run `cargo test --locked --test exchange -- --nocapture` for the local check. It uses two seed 4 campaigns. In each, frame zero is the initial state, frame 26 captures a save during the rail closure, and frame 72 is the final state.

| Scenario | Save | Check |
|---|---|---|
| Original Kestrel (v1) | `save.json` | Step 01's fixed route changes include an order at H35. The loader must reject an edited score. |
| Province campaign (v2) | `map-save.json` | Veyra's formation 3 has one hour of travel remaining at H26. Both sides issue further orders and fight for Kestrel Crossing. The loader must reject an edited Veyran stockpile. |

Native build jobs set `KESTREL_EXCHANGE=export` and upload both saves and `trace.json` in a Replay artifact per OS. The trace contains the producer OS and both campaigns' full canonical states. Two jobs on the same commit download the opposite system's artifact into `target/exchange/` and set `KESTREL_EXCHANGE=verify`. Run the same command with that environment variable to verify a manually downloaded foreign artifact.

Verification checks the producer and commands, simulates both campaigns from their seeds, compares every encoded state and checks each resumed state from H26 through H72. Scripted orders keep AI policy changes out of this test. The edits check consistency with recorded orders. They cannot authenticate the origin of a save.

The original v1 exchange passed both ways in [run 53155082444](https://github.com/undht/WorldWideWar/actions/runs/53155082444) at 6f798f5. A local pass alone only covers one operating system.
