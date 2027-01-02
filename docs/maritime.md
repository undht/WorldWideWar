# Skerry Strait · Air Missions, Naval Routes, Convoys and Amphibious Operations

Launch the three-country maritime and air campaign directly with:

```sh
cargo run --locked --release -- --maritime
```

(Or click **Three Valleys [D]** from Kestrel Crossing, then **Skerry Strait** at the bottom-right.)

Three countries — **Alder** (west mainland), **Barrow** (south coast, initially neutral) and **Corva** (east island, separated by sea lanes with no land bridge) — contest 14 provinces, 7 ports and 5 sea lanes. Alder and Corva start at war. Skerry Strait uses its own version 6 save slot (`www-skerry-strait-v6.json`) while keeping `v1`–`v5` saves and maps unchanged.

## Sea lanes, convoys and measurable costs

Open **Air & Naval [N]** to inspect every sea lane's live weather capacity, enemy interdiction, escort mitigation and effective capacity, assign naval escorts, raiders and air wings, or build merchant convoys.

| Asset / Mission | Cost | Effect |
|---|---:|---|
| Build Convoys | 2 Steel + 2 PC | Adds `+3` merchant convoys (requires holding own depot or a controlled port). |
| Naval Escort | `4` supply stock / h | Mitigates `2` interdiction pressure on its assigned sea lane for own and allied traffic. |
| Naval Raider | `2` supply stock / h | Inflicts `3` interdiction pressure on its assigned sea lane against enemies at war. |
| Air Superiority | `3` supply stock / h (`0` in Storm) | Counters `2` enemy air interdiction or Close Air Support in Clear/Rain (`0` in Storm). |
| Air Interdiction | `3` supply stock / h (`0` in Storm) | Inflicts `3` (Clear) / `2` (Rain) / `0` (Storm) interdiction on a sea lane or land province's links. |
| Close Air Support | `3` supply stock / h (`0` in Storm) | Adds `+3` (Clear) / `+1` (Rain) / `0` (Storm) combat power in battles at a target province. |

- **Exact accounting**: Unaffordable escorts, raiders or air wings stand down cleanly without negative depot stock. All air missions stand down automatically during **Storm** weather at `0` supply cost and `0` effect.
- **Effective sea capacity**: `weather_capacity.saturating_sub(net_interdiction)` (drops to `0` if `convoys == 0` or `net_interdiction >= weather_capacity`).
- **Convoy sinkings & delivery loss**: Crossing an active sea lane while `net_interdiction >= 3` sinks `net_interdiction / 3` convoys per hour and inflicts `net_interdiction / 3` transit losses on landing brigades. Each country's maritime ledger tracks cumulative `escort_cost_stock`, `mission_cost_stock`, `delivery_lost` (measured against the identical un-interdicted route counterfactual), `convoys_lost` and `interceptions`.

## Amphibious landings and interrupted supply routes

- **Embarkation**: Crossing a sea lane requires `convoys > 0`, a friendly or allied embarkation coast, and `effective_capacity > 0`.
- **Landing penalty**: Arriving across a sea lane into a hostile or contested shore imposes `-3` combat power on the landing battle (`AMPHIBIOUS_PENALTY`), which Close Air Support can offset.
- **Interrupted supply & retreat capture**: When enemy raiders and air interdiction cut a beachhead's sea lane to `effective_capacity == 0` (or exhaust convoys), supply is severed (`Encircled · sea lane cut`), triggering isolation attrition (`2` strength/h starting on the 3rd isolated shift). A defeated beachhead brigade with no friendly land neighbor and a severed sea lane cannot evacuate and is captured. Committing escorts and Air Superiority restores lane capacity and reconnects supply.

## Identical-route comparison (verified in `tests/maritime.rs`)

Across 4 consecutive `Clear` hours (`H18`–`H22`, seed 4) supplying two Alder brigades on `Red Shore` across `Southern Passage` (base/weather capacity `8`, demand `10`):

| Regime | Naval / Air Orders on Lane 3 | 4h Supply Delivered | Delivery Lost | Convoys Lost | Escort Cost (Stock) |
|---|---|---:|---:|---:|---:|
| Normal | None | `32` (`8/h`) | `0` | `0` | `0` |
| Interdicted | Corva: 1 raider (`3`) + 1 air interdiction (`3`) → net `6` | `8` (`2/h`) | `24` | `8` | `0` |
| Escorted | Same interdiction + Alder: 2 escorts (`4`) + 1 Air Superiority (`2`) → net `0` | `32` (`8/h`) | `0` | `0` | `44` (`11/h`) |

## Reproduce the checks

```sh
cargo test --locked --no-default-features --test maritime -- --nocapture
cargo test --locked --no-default-features --test exchange -- --nocapture
```
