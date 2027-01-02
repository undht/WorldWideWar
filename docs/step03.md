# Windows and Linux save exchange

Run `cargo test --locked --test exchange -- --nocapture` for the local check. It uses eight seed 4 campaigns. In each, frame zero is the initial state, frame 26 captures a save mid-campaign, and frame 72 is the final state.

| Scenario | Save | Check |
|---|---|---|
| Original Kestrel (v1) | `save.json` | Step 01's fixed route changes include an order at H35. The loader must reject an edited score. |
| Province campaign (v2) | `map-save.json` | Veyra's formation 3 has one hour of travel remaining at H26. Both sides issue further orders and fight for Kestrel Crossing. The loader must reject an edited Veyran stockpile. |
| Regional strategy campaign (v3) | `region-v3.json` | At H26 Alder has a joint march in progress, three rifle factories and three hours of radio research. Reload must preserve all three and reject edited research progress. |
| Local operations (v4) | `front-v4.json` | At H26 the lead at Kestrel has been cut off for four hours and the reserve is waiting. The replay commits the reserve, stops both and rejects an edited isolation count. |
| Three Valleys diplomacy (v5) | `diplomacy-v5.json` | At H26 Alder has enacted War Economy, allied with Barrow, fought Corva and occupies Corva-owned Redvale. Replay settles the transfer at H30, unites all three countries in one alliance at H45, and rejects edited legal ownership. |
| Skerry Strait maritime & air (v6) | `maritime-v6.json` | At H26 Alder holds an amphibious beachhead on Corva-owned Red Shore under naval raiding and air interdiction, with built convoys, naval escorts, air superiority and CAS active. Replay verifies H0–H72 parity through battle and peace settlement and rejects edited escort cost. |
| Three Valleys Intel & Coalition (v7) | `intel-v7.json` | At H26 Alder and Barrow share sight over Southwall with an active recon sweep and coalition focus. Replay verifies H0–H72 parity through settlement and rejects a tampered coalition focus. |
| Narvik 1940 historical (v7) | `narvik-1940-v7.json` | At H26 Norway and Britain operate a merged Allied coalition war against Germany with fjord escorts, Air Recon, CAS, a coalition focus on Bjerkvik and German occupation of Bjerkvik/Ankenes. Replay verifies H0–H72 parity and rejects edited legal ownership or coalition focus. |

Native build jobs set `KESTREL_EXCHANGE=export` and upload all eight saves, `trace.json`, `region-v3-trace.json`, `front-v4-trace.json`, `diplomacy-v5-trace.json`, `maritime-v6-trace.json`, `intel-v7-trace.json` and `narvik-1940-v7-trace.json` in a Replay artifact per OS. The traces contain the producer OS and the campaigns' full canonical states. Two jobs on the same commit download the opposite system's artifact into `target/exchange/` and set `KESTREL_EXCHANGE=verify`. Run the same command with that environment variable to verify a manually downloaded foreign artifact.

Verification checks the producer and commands, simulates all eight campaigns from their seeds, compares every encoded state and checks each resumed state from H26 through H72. Scripted orders keep AI policy changes out of this test. The edits check consistency with recorded orders. They cannot authenticate the origin of a save.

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

## Rules for v6 (air missions, naval routes, convoys and amphibious operations)

Maritime scenarios (`Skerry Strait`, `www-skerry-strait-v6.json`) use version 6 (`DiplomaticCampaign` with `version: 6` and `maritime: Some(MaritimeState)`). Landlocked `v5` (`Three Valleys`, `maritime: None`) and earlier `v1`–`v4` formats remain byte-compatible and untouched.

Naval escort assignments, naval raider assignments, air mission orders (`Interdiction`, `AirSuperiority`, `CloseAirSupport`) and convoy construction share the v6 command journal (`orders`). Each v6 tick executes in fixed order:

1. Sort units by `UnitId`.
2. Pay hourly upkeep and evaluate active naval and air missions in ascending `CountryId` order (escort `4` supply/h, raider `2` supply/h, air wing `3` supply/h; air wings stand down in `Storm` weather at `0` cost and `0` effect; unaffordable wings/flotillas stand down cleanly without negative stock). Compute per-zone net air interdiction, air superiority, close air support and per-lane effective convoy capacity.
3. Advance land marches and amphibious sea crossings; sea crossings require an open embarkation port/coastal endpoint and `convoys > 0`. Heavy unescorted sea interdiction (`net >= 3`) deals transit losses on landing and hostile landings take a `-3` amphibious assault penalty.
4. Allocate land and sea-lane depot supplies fairly across all countries; sea crossings require `convoys > 0` and `effective_sea_capacity > 0`. Record exact interdiction `delivery_lost` against un-interdicted capacity and apply convoy sinkings (`net / 3`) on actively interdicted lanes.
5. Apply isolation counters and attrition (`2` strength/h starting on the 3rd isolated shift).
6. Resolve coalition combat (including net Close Air Support and amphibious landing penalties) and retreats (a retreat across a sea lane requires an open, un-severed sea lane and `convoys > 0`).
7. Execute active trade agreements across land links and open sea lanes.
8. Run per-country industry, replacements, staff research, political capital income and cooldowns, then advance `hour` and expire truces.

## Rules for v7 (intelligence, fog of war and coalition planning)

Campaigns created with `DiplomaticCampaign::new_intel` use version `7` (`intel: Some(IntelState)`), supporting both land theaters (`Three Valleys`, `www-three-valleys-intel-v7.json`) and maritime theaters (`Skerry Strait`, `maritime: Some(...)`). Standard `v5` (`intel: None`), `v6` (`intel: None`) and earlier `v1`–`v4` formats remain byte-compatible and untouched.

In `v7`, every country maintains its own persistent observation record (`CountryIntel`): last observed province controllers, last observed enemy unit positions and strengths (strictly omitting `path`, `remaining`, `sea_transit`, `supply`, and `isolated`), active reconnaissance sweeps (`DeployRecon`, `2` PC, `3`h duration covering the target province and its immediate neighbors), experienced sea-lane interdiction (updated only when a country or ally patrols, uses, or flies non-Storm air over that lane), and a free shared strategic objective (`SetCoalitionFocus`).

An `IntelView` struct strictly separates observable data from the authoritative `DiplomaticCampaign` state. The AI (`ai::decide_with_intel`) receives only `(theater, &IntelView)`, guaranteeing at compile time that hidden enemy movements, secret march orders, unseen stocks, and unwatched naval raiders cannot influence decisions until legally observed via own borders/units, allied shared sight, combat contact, `DeployRecon`, or non-Storm `AirMissionKind::Recon`.

Observations refresh at scenario start, immediately after `DeployRecon`, `AcceptAlliance`, and `LeaveAlliance`, and inside each `v7` tick after movement, after maritime/air operations (including sea-lane encounters and air recon), and after combat (recording `SightSource::Combat`), expiring finished recon sweeps when `hour` advances. The loader replays all `v7` commands deterministically and rejects any tampered `observed_units`, `observed_controllers`, `recon_sweeps`, or `coalition_focus`.
