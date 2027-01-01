# WorldWideWar — first coding session

Build a runnable prototype of an original WWII-era strategy game in stable Rust for native Windows and Linux. Treat the architecture PDF as background. This brief sets the scope for this session. Use original data and presentation. Inspect the repository, preserve existing work, then implement and test the following milestone.

## One decision the player can understand

Create a fictional 12-province map with two opposing forces, a depot, a rail junction and two routes to a contested town. The short route has limited capacity. The longer route can sustain a larger force. Show which side holds the town after 72 simulated hours. Allow restart with the same seed.

Let the player select a formation, preview arrival time and supply along each route, issue an order, pause and change speed. Show a clear objective at startup. When a force runs short, highlight the bottleneck, show demand and delivery in the same units, and offer a reroute with its time cost. Explain victory or defeat using the actual simulation log. Use labels and symbols alongside colors.

## Implementation order

1. Verify installed stable Rust and compatible dependencies. Commit a lockfile if working in version control. Start with a simulation library, a headless CLI and a desktop client. Keep graphics out of the simulation. Prefer a simple 2D renderer and UI that build on both systems.
2. Implement hourly ticks, integer supply, movement, simple deterministic combat, and tick-stamped commands. Specify update order, shared route capacity, rounding, tie breaks and simultaneous arrivals in tests. Use stable IDs and canonical state serialization. Wall time controls playback speed only.
3. Build a shortest-route opponent as a baseline. Add a supply-aware opponent that scores feasible routes using travel time, expected deliveries and visible threats. Limit planning by number of candidates. Log why it chose a route. Give both policies the same observations and rules.
4. Implement the desktop scenario with independent rendering. Keep input responsive during fast-forward. Save and reload a versioned state including pending commands and random stream state.
5. Add native Windows and Linux CI jobs. Exchange replay digests and saves across jobs and compare results in a dependent job. Document local build, launch, benchmark and test commands.

## Evidence required

- Run formatting, Clippy and workspace tests. Report failures and untested environments explicitly.
- Replay a scripted scenario and compare canonical state after each tick, including after a midgame save and reload. Test a blocked junction, a restored route, and zero available supply. Assert that shipments respect capacity and stock never goes negative.
- Evaluate both policies from both sides across at least 20 paired seeds with varying route capacities. Record outcomes, hours undersupplied and order changes. Include a case where the short route is preferable. Report regressions and avoid claims about commercial-game AI.
- Measure release-mode simulation throughput separately from frame times during fast-forward. Record hardware, build, workload, p50 and p99. Keep a separate synthetic 25,000-node test. Never extrapolate it to full campaign speed.
- Provide a first-player test script. Can a new player identify the bottleneck, reroute and explain the trade-off in five minutes without external help? Leave results pending until observed.

Finish with a playable build where supported, test results, exact commands and remaining gaps. Defer multiplayer transport, historical datasets, advanced shaders and additional crates until the prototype demonstrates a need.
