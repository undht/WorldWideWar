# Intelligence, Fog of War and Coalition Planning (v7)

Launch the Three Valleys campaign with fog of war, reconnaissance and coalition planning directly with:

```sh
cargo run --locked --release -- --intel
```

(Or click **Three Valleys [D]** from Kestrel Crossing, then **Enable Intel & Fog [I]** on the legend bar.)

This mode uses version `7` (`www-three-valleys-intel-v7.json`) while leaving standard `v5` (`Three Valleys`), `v6` (`Skerry Strait`), and `v1`–`v4` Kestrel campaigns unchanged.

## Strict separation of observations from hidden state

Every country maintains a persistent `CountryIntel` ledger inside `IntelState` (`src/diplomacy/intel.rs`). Before deciding orders, `ai::decide_with_intel(theater, &IntelView)` receives only an isolated `IntelView` struct:

- **Included**: own country state/stocks/maritime assets, own and allied brigades/depots, public legal borders/treaties, `visible_provinces`, last observed province controllers, last observed foreign unit sightings (`id`, `owner`, `at`, `strength`, `seen_hour`, `source`), experienced sea-lane interdiction on watched/patrolled lanes, and alliance-only `coalition_focuses`.
- **Omitted by construction**: enemy `path`, `remaining`, `sea_transit`, `supply`, `isolated`, unseen enemy units, enemy depot stocks, enemy policies/research, and unwatched enemy raiders or air missions.

Because those fields do not exist on `IntelView`, hidden enemy movements, secret orders, stocks, and unwatched raiders cannot leak into AI decisions until an observation arrives.

## Observation sources and reconnaissance

- **Own sight (`SightSource::Own`)**: own depot, controlled provinces, living own units, and their immediate land neighbors.
- **Allied shared sight (`SightSource::Ally`)**: all provinces directly visible to any alliance member are legally shared (neutrals never share sightings).
- **Reconnaissance sweep (`DeployRecon`, `2` PC, `3`h)**: reveals the target province and its immediate neighbors until `hour + 3`.
- **Air Recon (`AirMissionKind::Recon` in maritime theaters)**: reveals the target province (and adjacent provinces) or detects interdiction on the target sea lane during `Clear`/`Rain` weather (`0` effect in `Storm`).
- **Combat contact (`SightSource::Combat`)**: any battle reveals participating units at the battle site to allied belligerents.
- **Fog staleness**: unseen provinces render darkened with `[?]`, and previously spotted units outside live vision appear dimmed with `H<hour>*` until re-observed or cleared by returning sight to that province.

## Coalition planning

Open **Intel & Coalition [I]** to deploy recon sweeps, inspect the strictly observed foreign-units ledger, and publish a free **Coalition Focus** (`SetCoalitionFocus`) visible strictly to alliance members (never enemies or neutrals).

- In `ai::decide_with_intel`, allied AI reads legally shared `allied_units` orders and `coalition_focuses`.
- It avoids duplicating marches onto undefended provinces already targeted by an ally, spreading allied brigades across distinct observed fronts (e.g., Alder advancing on `Redvale` while Barrow pushes `Southwall` where `C2` was legally spotted by Barrow and shared with Alder).

## Reproduce the checks

```sh
cargo test --locked --no-default-features --test intel -- --nocapture
cargo test --locked --no-default-features --test exchange -- --nocapture
```
