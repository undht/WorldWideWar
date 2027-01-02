# Supply lines and weather

In a v4 campaign, follow **Supply** from the brigade back to its depot. Alder draws from Wren Depot and Veyra from Grey Fell. To keep supplies moving, control the depot and every province between it and the brigade. Supplies can reach a brigade attacking the next hostile or contested province. The brigade must secure that province before supplies can pass through it.

If a route is cut, the depot automatically uses the fastest open alternative through friendly territory. The time shown for a detour is the difference from the fastest unrestricted route. Supplies still arrive within the current shift. The Reed Junction–Stonecut railway closes from H22 through H29. Older campaigns retain their [original supply rules](network.md).

**Encircled** means no supply route exists this hour. An isolated brigade receives zero supplies and uses no depot stock. Recapture a missing link, reopen the depot or move the brigade back to a supplied province. When a shortage names a link and its capacity, the route is open but traffic has reached its limit. Opposing directions share that limit.

## Six-hour forecast

Conditions apply across the map. The seed sets the initial position in a repeating 24-hour cycle. Weather changes freight capacity on each link. It leaves movement times, the ten-unit depot limit and existing stock unchanged. Open links retain at least one unit of capacity and closed links remain closed.

| Hours in the first day at seed 4 | Weather | Reduction per open link | Deliveries to one Veyran brigade at the crossing |
|---|---|---:|---:|
| H0–5 | Clear | 0 | 5 of 5 |
| H6–11 | Rain | 1 | 4 of 5 |
| H12–17 | Storm | 3 | 2 of 5 |
| H18–23 | Clear | 0 | 5 of 5 |

This example uses the initial controllers and a stocked Grey Fell depot. The last link from Orchard Bank to Kestrel Crossing normally carries five units per hour. At H12, the supply panel identifies the storm and the reduced capacity of link 250–300. Holding more steel or producing more equipment cannot restore that link's capacity.

## Regression checks

Run `cargo test --locked --no-default-features --test logistics17` and `cargo test --locked --no-default-features --lib network::`. All six field tests and seven legacy network tests passed locally on Linux. The field suite checks both sides at every regional province at H12, H22 and H30. All 666 one-brigade delivery routes matched their forecasts. The local-map checks cover lost depots, contested front lines, friendly detours, shared capacity, stock conservation and the four weather samples above.
