# Kestrel Crossing opponent

Each hour the desktop opponent can issue the same town movement order as a player. The campaign validates ownership, route, remaining strength and time. The decision uses the map, the visible units, their routes and present combat power, town control, the clock and the country's own losses. It never reads the scenario seed. A change to the seed can alter actual supplies and strength, which both sides can observe.

- **Fixed** sends every idle formation that can reach town by H72.
- **Adaptive** estimates how much friendly and opposing power could reach town by each formation's arrival. It counts a nearby idle enemy as a possible threat and uses the remaining path for an enemy already approaching. If the force would be outmatched, it waits for slower allies. After suffering losses it can also wait for better odds until the last feasible departure. It checks every hour and leaves existing marches intact.

These estimates use current supply. A newly blocked route, changing depot throughput or a human diversion can defeat them. Both policies pursue only the town.

## Reproduce the comparison

```sh
cargo test --locked --no-default-features --test duel
cargo run --locked --release --no-default-features --bin duel > duel.csv
```

The runner plays seeds 0 through 19 once per side assignment, with both policies planning from the same pre-order state. Each match ends at H72. The CSV gives one row per match from Adaptive's perspective. The following totals were identical in debug and release on Linux.

| Adaptive side | Wins | Losses | Draws | Strength lost A/F | Short hours A/F | Orders A/F |
|---|---:|---:|---:|---:|---:|---:|
| Alder | 5 | 15 | 0 | 1,648 / 1,355 | 1,874 / 1,863 | 84 / 77 |
| Veyra | 20 | 0 | 0 | 1,586 / 3,541 | 2,215 / 59 | 40 / 150 |
| Both | 25 | 15 | 0 | 3,234 / 4,896 | 4,089 / 1,922 | 124 / 227 |

A/F means Adaptive followed by Fixed. Losses count points of formation strength. A short hour is one active formation receiving less than five supply units for one hour. Early destruction reduces exposure to shortages, so surviving forces can accumulate more short hours. Orders count all effective commands, including the first departure and returns after retreat.

**Starting position matters.** Veyra can arrive at H2 and H3, while Alder must travel farther. Veyra won both games in 15 pairs. Adaptive won both games on seeds 4, 5, 15, 16 and 17. These runs show a specific advantage against a direct rush on this map. The same seeds were used while developing the policy, so a separate scenario and fresh seeds would be needed to evaluate general performance.

**Regression case.** With seed 0, Adaptive playing Alder loses to Fixed playing Veyra despite making four departures versus two. Alder loses 72 strength and Veyra loses 30. The test `preserve_alder_seed_zero_counterexample` pins the outcome, losses, shortages and orders. If a change improves this result, review the trace and update the expectations deliberately.
