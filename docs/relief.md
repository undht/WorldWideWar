# Relief of a cut supply line

In a new campaign, the adaptive opponent checks the [depot route](logistics17.md) before planning its next attack on Kestrel Crossing. Low capacity in bad weather can leave a brigade short of supplies even when its route remains open. This alone does not trigger a relief order.

If a brigade is cut off, the opponent looks for a corridor requiring the fewest provinces to recapture. Ties favor less travel time and then the lower ID of the first blocked province. Closed links cannot be used. The first missing province from the depot is the relief target. On the local map, the contested crossing itself blocks Veyra's northern route at H0, so its ordinary opening attack already serves both goals.

The opponent prioritizes an isolated town garrison, then the lower formation ID. When assigning relief it avoids pulling troops out of the town if another brigade can act. It prefers a connected brigade, then an idle one, then the earliest arrival. A march already passing through the target can continue. A relief march keeps its destination until completion or interruption. The opponent allows four hours between orders to the same brigade, except on the last feasible departure before H72. The player's automatic reserve uses the same corridor search.

## Reproduce the cut

Run `cargo test --locked --no-default-features --test relief`. The seed 4 test uses legal movements on the 12-province map. At H0, Alder's 1st Rifles move into Stonecut while Veyra's 1st Lancers cross the same link in reverse and take Reed Junction. At H1 the Rifles lose their supply line. Veyra holds position for the rest of the exercise. The two Alder policies start from the same state.

| Result | Adaptive | Fixed town rush |
|---|---:|---:|
| New movement orders from H1 to just before H8 | 1 | 3 |
| Reed Junction controller at H8 | Alder | Veyra |
| Alder strength lost through H8 | 16 | 31 |
| Rifles supply forecast at H8 | 4/5 | 0/5 |
| Actual delivery to the Rifles in the next shift | 3/5 | 0/5 |

At H1, Adaptive sends the 2nd Guard from Fern Hollow to Reed Junction. The test saves at H4 and verifies that the relief force follows the same orders after reload. The Guard takes the junction at H8. Rain limits the initial forecast because the brigades share the line from Wren Depot. Once both advance, they split the six units of capacity across the rail link into Stonecut. Fixed captures the town earlier but leaves the Rifles cut off. These figures measure relief under a specific interruption and do not establish an overall win rate.

A second test starts the Guard marching toward town at H0. The order changes once, at H4. The Guard then stays on course and recaptures Reed Junction at H13. Other checks cover the H22 closure, reduced capacity during storms and Veyra's opening attack. The [earlier paired duels](opponent.md) still use the original province rules.

## Across 24 seeds

The test `the_same_cut_across_weather_and_strength_rolls` repeats the H1 rail swap with seeds 0 through 23. This varies initial strength, weather phase and link capacity while keeping the map and enemy orders fixed. At H8, Adaptive had reconnected the Rifles in 24 of 24 runs. Fixed had reconnected them in 0 of 24. Across the 24 runs, Adaptive issued 24 follow-up orders and lost 393 strength points. Fixed issued 74 and lost 728. Each adaptive run issued a single relief order and never reversed it.
