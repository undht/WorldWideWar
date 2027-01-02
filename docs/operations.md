# Front orders and reserves

Choose a brigade on the right, then select a province. Click **Front orders** at the bottom of the map or press **P**. The clock pauses. The selected brigade leads and its partner becomes the reserve. Each side can run one plan on either map. The Front layer draws a red line between opposing territories and a gold flag at the plan objective.

| Order | Effect |
|---|---|
| Hold reserve | The lead marches immediately. The other brigade stops at its current province and waits for you. |
| Auto reserve | The lead marches immediately. Its partner can deploy once to restore the lead's supply route or reinforce the objective. |
| Commit reserve | Send the waiting brigade to the existing plan objective, even if you have since selected a different province. |
| Stop both | Cancel both marches and remove the plan. |

Close the panel and press **Play**. A new plan replaces the previous one. It requires two living brigades, and the lead must be able to arrive by H72. Auto also checks that the reserve could get there if sent now. Its estimate assumes the reserve starts a new march. Link status from the staff office is suspended during a plan. An ordinary move or cancellation ends the plan and leaves the other brigade's march intact.

## When the reserve moves

Before movement each hour, a waiting automatic reserve checks whether the lead can receive a shipment. If the route is broken, the reserve tries to recapture the first missing province along the [relief corridor](relief.md). Otherwise it reinforces the planned objective when the lead arrives, stops after a battle, is lost or when the reserve reaches its last feasible departure. It will keep its assignment even if conditions change. If a second cut occurs or a route closes unexpectedly, issue a new plan or a manual order. The arrival estimate uses current routes and cannot guarantee passage through later battles or closures.

## Reading the supply map

The [six-hour forecast](logistics17.md) shows how the weather affects available freight capacity. The **Supply** layer displays the current capacity. A red outline around a formation means it has no route to a friendly depot. Select it to see which province to reclaim. If several provinces block the route, check again after retaking each one.

An encircled brigade gets no supplies or replacements. It can survive two supply shifts without attrition. Starting on its third consecutive isolated shift, it loses two strength points each hour until resupplied or destroyed. Those losses appear in the final report as part of total strength lost. A low-capacity but connected route resets the count even if the depot is empty. A defeated brigade needs both an open supply path and a safe friendly neighbor to retreat. Otherwise it is captured.

## A quick drill

Start a local campaign as Veyra. Select Supply and inspect the 1st Lancers at Stonecut. Kestrel Crossing is contested and lies between the Lancers and their depot. Keep Kestrel as the target and choose Auto reserve. Advance one hour. The 2nd Rifles leave Grey Fell to reconnect the line. Watch Grey Fell after that. An enemy brigade can cut the line again by occupying the depot.

## Reproduce the checks

```sh
cargo test --locked --test operations --test logistics17 --test relief -- --nocapture
cargo test --locked --test exchange -- --nocapture
```

These scenarios cover reserve orders, automatic reinforcement, capture without retreat, rail closure, attrition and recovery, weather, the opponent's response, saves and tamper rejection. See [save rules](step03.md) for replay ordering.
