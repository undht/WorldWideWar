# Windows and Linux save exchange

Run `cargo test --locked --test exchange -- --nocapture` for the local check. It uses five seed 4 campaigns. In each, frame zero is the initial state, frame 26 captures a save mid-campaign, and frame 72 is the final state.

| Scenario | Save | Check |
|---|---|---|
| Original Kestrel (v1) | `save.json` | Step 01's fixed route changes include an order at H35. The loader must reject an edited score. |
| Province campaign (v2) | `map-save.json` | Veyra's formation 3 has one hour of travel remaining at H26. Both sides issue further orders and fight for Kestrel Crossing. The loader must reject an edited Veyran stockpile. |
| Regional strategy campaign (v3) | `region-v3.json` | At H26 Alder has a joint march in progress, three rifle factories and three hours of radio research. Reload must preserve all three and reject edited research progress. |
| Local operations (v4) | `front-v4.json` | At H26 the lead at Kestrel has been cut off for four hours and the reserve is waiting. The replay commits the reserve, stops both and rejects an edited isolation count. |
| Three Valleys diplomacy (v5) | `diplomacy-v5.json` | At H26 Alder has enacted War Economy, allied with Barrow, fought Corva and occupies Corva-owned Redvale. Replay settles the transfer at H30, unites all three countries in one alliance at H45, and rejects edited legal ownership. |

Native build jobs set `KESTREL_EXCHANGE=export` and upload all five saves, `trace.json`, `region-v3-trace.json`, `front-v4-trace.json` and `diplomacy-v5-trace.json` in a Replay artifact per OS. The traces contain the producer OS and the campaigns' full canonical states. Two jobs on the same commit download the opposite system's artifact into `target/exchange/` and set `KESTREL_EXCHANGE=verify`. Run the same command with that environment variable to verify a manually downloaded foreign artifact.

Verification checks the producer and commands, simulates all five campaigns from their seeds, compares every encoded state and checks each resumed state from H26 through H72. Scripted orders keep AI policy changes out of this test. The edits check consistency with recorded orders. They cannot authenticate the origin of a save.

The original v1 exchange passed both ways in [run 53155082444](https://github.com/undht/WorldWideWar/actions/runs/53155082444) at 6f798f5. A local pass alone only covers one operating system.

## Rules for v3

Replaying old movement orders under new replacement and combat rules would change prior results. A v2 save therefore stays on the v2 simulation. A new v3 campaign records production and staff decisions separately from movement. On each replayed hour the loader applies those decisions, then the movement orders, then simulates that hour. Changes to factories, research and formation bonuses have no effect on route validation. A linked move is stored as individual validated orders, so a later unlink cannot change its destination. Orders issued while paused in the saved hour are applied without advancing the clock.

Combat uses bonuses available at the start of the hour. Production, replacements and research progress follow combat. The loader compares the entire reconstructed state to the saved state, including control of every province, so the two maps cannot be interchanged.

## Rules for v4

Front actions share the movement journal so same-hour moves, cancellations and reserve orders retain their exact order. The loader replays the journal and derives automatic deployments during the tick. Recording those automatic moves as additional player commands would deploy the same reserve twice. Older map formats never apply v4 rules.

Weather follows the seed and current hour. At the start of the tick, automatic reserves choose their destination before anyone moves. Supplies are allocated at the new positions using control from the previous hour. Isolation losses apply before combat. Combat then updates territory, and the next forecast reflects any newly opened or cut routes. Production, replacements and research still finish the hour. The save comparison covers the active plan, its deployment, isolation counters and cumulative attrition.

## Rules for v5 (multi-country diplomacy)

The multi-country diplomacy campaign (`Three Valleys`, `www-three-valleys-v5.json`) uses a separate version 5 save format (`DiplomaticCampaign`) loaded against a data-driven `Theater`. Earlier `v1`–`v4` formats, save slots (`www-kestrel-v1.json`, `www-kestrel-map-v4.json`, `www-kestrel-region-v4.json`) and Kestrel rules remain unchanged.

In v5, country identity (`CountryId`), alliance membership (`AllianceId`), war participation (`WarId`), formation ownership (`UnitId`), legal province ownership (`owners`), current occupation (`controllers`) and static scenario defaults (`Theater`) are stored separately. All validated commands — movement, industry, staff, political decisions, embargoes, alliances, war declarations, trade offers/agreements and peace treaties — share a single ordered command journal (`orders`).

On replay, the loader starts from the static `Theater`, seed and player country, applies every recorded command for hour `h` in journal order, and ticks until the saved hour. Commands submitted simultaneously in a batch are sorted deterministically by `(action_priority, actor_id, input_index)` before validation so reordered submissions yield identical results. Each v5 tick runs in fixed order:

1. Sort units by `UnitId`.
2. Advance marching units, halting any unit whose next province is closed or no longer legally enterable.
3. Allocate depot deliveries across all countries using own and allied controlled provinces (`are_allied`) and weather-adjusted capacities; a country's own depot must be controlled by that country.
4. Apply isolation counters and attrition (2 strength per hour starting on the 3rd isolated shift).
5. Resolve combat and occupation in ascending `ProvinceId` order with frozen pre-battle occupancy and control; allied units fight together, neutral countries never fight, liberation returns control to the legal owner, and conquest updates `controllers` without changing `owners`.
6. Execute active trade agreements in ascending `AgreementId` order (cancelling on war or embargo, skipping without partial transfer when routes or stocks are unavailable, conserving goods globally).
7. Run per-country industry (full yield on owned+controlled provinces, 50% resources and zero recruits on occupied foreign provinces, zero on lost territory), replacements, staff research, political capital income (+1/h while controlling own depot, capped at 60) and policy cooldowns.
8. Advance `hour` and expire finished truces.

Peace ratification validates every term atomically before applying transfers or returns, relocates a country's depot if transferred, ends hostilities, establishes a truce, and displaces any unit left in now-illegal territory to its nearest friendly or allied province. The loader compares the full reconstructed state to the saved state and rejects tampered ownership, stocks, treaties or counters.

