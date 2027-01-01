# Kestrel Crossing map data

[The scenario](../scenarios/kestrel.json) describes the opening positions. Wren Depot (100) connects to Kestrel Crossing (300) via the northern rail junction (110–150) and the southern valley (210–250). Alder holds Reed Junction on Veyran soil. The town starts contested.

Load once using `frontier::world::World::kestrel()`. The scenario ships inside the executable. For alternate data, pass JSON to `World::from_json`. The loader accepts arbitrary map sizes. The Kestrel test specifically requires twelve provinces.

- Keep province IDs stable through renames and reordering. Read `world.provinces()` and `world.neighbors(id)` in ascending ID order. Both return borrowed slices, with an absent ID yielding `None` on lookup.
- Each `center` is a distinct integer coordinate with east to the right and south down. Treat it as a label anchor. A link defines two-way travel adjacency regardless of how close the centers are. List each pair only once.
- `owner` describes territory and `controller` describes initial control. A null controller means contested. The loader checks for distinct, existing depot and objective IDs, then traverses the graph to verify reachability.

The map is separate from the version 1 save. The existing rail closure, travel times and combat remain in the Kestrel simulation. Rendering, movement orders and supply on this graph are later steps.

Run `cargo test --locked --test world` to validate the map and legacy save fixture.
