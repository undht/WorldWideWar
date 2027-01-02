# Windows and Linux save exchange

Run `cargo test --locked --test exchange -- --nocapture` for the local check. It uses three seed 4 campaigns. In each, frame zero is the initial state, frame 26 captures a save during the rail closure, and frame 72 is the final state.

| Scenario | Save | Check |
|---|---|---|
| Original Kestrel (v1) | `save.json` | Step 01's fixed route changes include an order at H35. The loader must reject an edited score. |
| Province campaign (v2) | `map-save.json` | Veyra's formation 3 has one hour of travel remaining at H26. Both sides issue further orders and fight for Kestrel Crossing. The loader must reject an edited Veyran stockpile. |
| Regional strategy campaign (v3) | `region-v3.json` | At H26 Alder has a joint march in progress, three rifle factories and three hours of radio research. Reload must preserve all three and reject edited research progress. |

Native build jobs set `KESTREL_EXCHANGE=export` and upload all three saves, `trace.json` and `region-v3-trace.json` in a Replay artifact per OS. The traces contain the producer OS and the campaigns' full canonical states. Two jobs on the same commit download the opposite system's artifact into `target/exchange/` and set `KESTREL_EXCHANGE=verify`. Run the same command with that environment variable to verify a manually downloaded foreign artifact.

Verification checks the producer and commands, simulates all three campaigns from their seeds, compares every encoded state and checks each resumed state from H26 through H72. Scripted orders keep AI policy changes out of this test. The edits check consistency with recorded orders. They cannot authenticate the origin of a save.

The original v1 exchange passed both ways in [run 53155082444](https://github.com/undht/WorldWideWar/actions/runs/53155082444) at 6f798f5. A local pass alone only covers one operating system.

## Rules for v3

Replaying old movement orders under new replacement and combat rules would change prior results. A v2 save therefore stays on the v2 simulation. A new v3 campaign records production and staff decisions separately from movement. On each replayed hour the loader applies those decisions, then the movement orders, then simulates that hour. Changes to factories, research and formation bonuses have no effect on route validation. A linked move is stored as individual validated orders, so a later unlink cannot change its destination. Orders issued while paused in the saved hour are applied without advancing the clock.

Combat uses bonuses available at the start of the hour. Production, replacements and research progress follow combat. The loader compares the entire reconstructed state to the saved state, including control of every province, so the two maps cannot be interchanged.
