# WorldWideWar development plan

First objective: command either side on a small, readable map and win a 72-hour campaign by keeping the front supplied. Keep Kestrel Crossing playable as a regression scenario. Scale up only after the small game works.

## Session protocol

1. Read CURRENT_STATUS.md, check git status and inspect the active task below. Open only relevant code, tests and selected references. Preserve unrelated edits.
2. Choose one observable result. Identify the main failure case and write its test or reproduction first. For high-risk decisions such as save formats or simulation order, compare alternatives and record the decision in a few lines.
3. Implement the smallest runnable change. Keep simulation independent of graphics. Avoid mixing a refactor, dependency upgrade and feature in one change.
4. Save full diagnostic logs outside the conversation. Inspect the first actionable error and short excerpts. After two failed approaches, isolate a smaller reproduction and checkpoint the findings.
5. Reserve roughly the final quarter of available context for verification and handoff. If remaining space is uncertain, checkpoint after each passing test group. Split large steps into lettered tasks before starting. Never rely on a new chat remembering this one.
6. Verify, review the diff and record evidence. Commit a coherent passing change when authorized. Never mark partial work complete. A session can resume a step without restarting it.

## First playable map

| ID | Change | Evidence required to advance |
|---|---|---|
| 01 ✓ | Preserve Kestrel with a fixed command trace for both routes, a switch, the closure and a restart. | Assert points, stocks and shortages at H22, H30 and H72 against independently calculated expectations. Reload during closure and compare every remaining tick. |
| 02 ✓ | Run the existing desktop build and inspect the controls and save flow. | Record OS, resolution, clipping, pause behavior and whether displayed arrivals agree with results. Track unavailable platforms separately. |
| 03 ✓ | Exchange a midgame save and replay trace between Windows and Linux CI jobs. | Both directions finish with matching canonical state. A tampered save is rejected. |
| 04 ✓ | Add a repeatable headless benchmark and a separate 25,000-node synthetic workload. | Record CPU, build, seed, workload, median and p99 tick times. Keep synthetic results separate from gameplay. |
| 05 ✓ | Define stable province IDs, terrain, neighbors, ownership and control in a small original scenario. | Validate 12 provinces. Reject duplicate IDs, broken links and unreachable objectives. Preserve legacy saves. |
| 06 ✓ | Draw province boundaries and labels. Add camera pan, cursor-centered zoom and reset. | Verify screen-to-map round trips and inspect at 1280×720 and 1920×1080. |
| 07 ✓ | Add hover, click selection and a province inspector. | Boundary clicks resolve consistently. UI clicks never issue map orders. Check labels without color. |
| 08 ✓ | Let players choose either country. Display formations, owner and current controller. | Swap sides, restart and reload. Reject commands to enemy units. |
| 09 ✓ | Add deterministic paths, movement previews and cancellation. | Tie paths resolve by ID. Test blocked paths and agreement between preview and arrival on unchanged terrain. |
| 10 ✓ | Move depot capacity and delivery onto the graph. Show shortages and detour costs. | Cut and restore a junction. Verify conservation, fair allocation and a visible explanation. |
| 11 ✓ | Resolve simultaneous arrivals, combat, retreat and town control. | Reverse unit iteration and compare outcomes. Explain each result from the combat log. |
| 12 ✓ | Give the AI the same legal orders and visible information as the player. | Compare adaptive and fixed policies on paired seeds with sides swapped. Track losses, shortages and order churn. Preserve a losing case as a regression. |
| 13 | [Tutorial and campaign summary](docs/step13.md) implemented. Observation pending. | Test whether a first-time player can diagnose and resolve a shortage within five minutes. Record observed results separately from developer tests. |

## Expansion sequence

Break each row into individually testable tasks when it becomes active. Keep AI, saves, explanation panels and performance checks current at every step.

| ID | Ordered work | Exit test |
|---|---|---|
| 14 ✓ | [Regional map, map modes, unit clustering and graph stress tests](docs/region.md) | Compare input latency and frame p99 during fast-forward against the small map on both platforms. Profile before optimizing. |
| 15 ✓ | [Resources, factories, queues, equipment and manpower](docs/industry.md) | A shortage reduces replacements and the UI traces it to the responsible queue. |
| 16 ✓ | [Research, doctrines, formation design and command groups](docs/staff.md) | A researched upgrade changes a battle through documented modifiers and survives reload. |
| 17 ✓ | [Front planning, reserves, encirclement and weather](docs/operations.md) | [Adaptive relief](docs/relief.md) restores supply in 24 of 24 trials with one order each. |
| 18 | [Politics, trade, diplomacy, occupation and peace](docs/diplomacy.md) implemented on Linux. Windows CI verification pending. | Three countries form an alliance, fight and settle territory with consistent ownership. |
| 19 | [Air missions, naval routes, convoys and amphibious operations](docs/maritime.md) implemented on Linux. Windows CI verification pending. | Interdiction changes deliveries. Escorts mitigate it at a measurable cost. |
| 20 | [Intelligence, uncertainty and coalition planning](docs/intel.md) implemented on Linux. Windows CI verification pending. | Hidden enemy movements cannot affect AI decisions without an observation. |
| 21 | [Original historical scenarios, localization and mod validation](docs/content.md) implemented on Linux. Windows CI verification pending. | Document source licenses. Validate an example scenario and report bad content with file locations. |
| 22 | [Network commands, synchronization, reconnect and dedicated servers](docs/multiplayer.md) implemented on Linux. Mixed Windows/Linux session & Windows CI pending. | Windows and Linux complete a mixed session and recover from a disconnect with identical state. |
| 23 | [Accessibility, onboarding, long campaigns and release packages](docs/release.md) implemented on Linux. Windows release package, mixed-OS session & human player observation pending. | Record native launch, save migration, stability, usability and performance results on named hardware. |

## Verification and handoff

For code changes run the focused test first, then cargo fmt --check, cargo clippy --locked --all-targets -- -D warnings, cargo test --locked and cargo build --locked --release. Check native CI results. Record pending visual or hardware checks explicitly. Compare speed on identical workloads. A weak baseline cannot establish superiority over another game.

Keep CURRENT_STATUS.md short. Replace stale summaries and put detailed evidence in tests or linked reports. Include active ID, last verified revision, changed files, test commands and results, unresolved risks and the exact next action. Use Git history for older work.
