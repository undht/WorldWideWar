# Staff office

In a new province campaign, open **Staff office** to compare attack and hold power. The map clock pauses while the office is open. Changes take effect immediately except research. Close the office and resume play to advance a project.

**Hold** applies if your country controls the province when combat begins. **Attack** applies elsewhere, including contested territory. Each brigade adds the bonuses shown in its ATK and HOLD columns to the ordinary strength, supply and defensive calculation. Battle reports show the combined staff contribution for each side.

| Choice | Attack | Hold | Who receives it |
|---|---:|---:|---|
| Field radios | +3 | 0 | Both brigades after 6 hours |
| Field works | 0 | +4 | Both brigades after 8 hours |
| Balanced doctrine | +1 | +1 | Both brigades |
| Maneuver doctrine | +2 | 0 | Both brigades |
| Entrench doctrine | 0 | +2 | Both brigades |
| Rifles | +1 | +1 | Selected brigade |
| Assault | +2 | 0 | Selected brigade |
| Sappers | 0 | +2 | Selected brigade |

Choose one research project for the campaign. Research finishes after combat, so radios started at H0 are ready at H6 and affect the H7 battle. The office disables choices that would finish too late to matter. Doctrine and brigade designs can be changed again. For instance, Maneuver, Assault and completed radios give +7 on attack and no additional hold power.

**Link both brigades** sends future move and stop orders to all surviving members. Each follows its own route and can arrive separately. If any member lacks a route or would arrive after H72, the whole move is rejected. Unlinking leaves existing marches intact.

## Regression check

Run `cargo test --locked --no-default-features --test staff`. The seed 5 test starts with default doctrine and equipment and saves at H3. Alder orders its first brigade from Reed Junction to Stonecut at H6. Without radios, Veyra keeps Stonecut. With radios, Alder gains three attack power and takes the province at H7 with identical deliveries. The test reloads the completed battle and rejects an edited research counter. Other checks cover the second project, command groups, cancellation, blocked routes, the deadline and legacy campaigns.
