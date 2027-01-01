# Kestrel movement and supply

In the province campaign, select a formation and a destination. The preview uses the fastest route open at the current hour. The northern railway takes six hours from Wren Depot to Kestrel Crossing. The valley road takes twelve. Each rail link costs one hour. Entering a town by road costs one hour, plains and forests cost two, and hills cost three. Equal-cost paths choose the lower ID at the first differing province.

Reed Junction to Stonecut (130–140) closes in both directions for ticks 22 through 29. A movement order that reaches the closed link stops. Issue a new order to take an open alternative. Supply automatically follows the fastest open route from the formation's depot each hour. The displayed detour cost compares the open route with the route before the closure. It describes travel time, while supplies settle in the current tick. No convoy transit is simulated.

## Reading a shortage

Each formation needs five units per hour. Alder draws up to ten per hour from Wren Depot and Veyra draws up to ten from Grey Fell. Both sides use the same infrastructure, regardless of controller. Two-way traffic shares a single budget on each link.

| Link | Hourly limit |
|---|---|
| 130–140 | 3–12 by seed, zero during closure |
| 150–300 and 250–300 | 5–10 by seed |
| 210–220 and 230–240 | 5–10 by seed |
| All other links | 10 |

For example, at seed 4 an open 130–140 carries seven. Two formations crossing that supply link in opposite directions receive four and three units. The next hour the extra unit switches sides. If the panel reports `130-140 cap 7`, moving one formation off that supply route can free capacity. If the depot itself runs out, rerouting cannot restore stock.

Every hour the allocator issues one unit per eligible formation per round, up to five rounds. It orders formations by stable ID, rotates every two hours and reverses the order on odd hours. Each unit consumes one stock item, one depot slot and one slot on every traversed link. A blocked request spends nothing. The allocator keeps each formation on its fastest route even when another route has spare capacity.

Run `cargo test --locked --lib network::` for routing, detours, limits, allocation and supply conservation checks.
