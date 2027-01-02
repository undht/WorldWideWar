# Three Valleys · Politics, Trade, Diplomacy, Occupation and Peace

Launch the three-country diplomacy campaign from Kestrel Crossing by clicking **Three Valleys** at the bottom-right (or pressing **D**), or start directly with:

```sh
cargo run --locked --release -- --diplomacy
```

Three fictional countries — **Alder** (west), **Barrow** (south) and **Corva** (east) — start at peace across 15 provinces with distinct depots, resource profiles and brigades. Switching between Kestrel Crossing and Three Valleys pauses the other campaign. Three Valleys uses its own save slot (`www-three-valleys-v5.json`).

## Politics and diplomatic costs

Each country starts with 12 Political Capital (PC) and generates `+1` PC per hour (up to 60) while it controls its own depot. Losing your depot halts political income as well as supply deliveries.

| Action | Cost | Effect |
|---|---:|---|
| War Economy | 8 PC | One-time decree: `+1` permanent factory and `+2` rifles and field kits. |
| Requisition Supplies | 4 PC | `+40` depot supply stock, `+2` steel and `+2` cloth (6h cooldown). |
| Propose Alliance | 3 PC | Invites another country into an alliance (or joins theirs). All three countries can join one alliance. |
| Leave Alliance | 3 PC | Leaves your alliance when not fighting a shared war; displaces any units left on former allied soil. |
| Declare War | 4 PC | Opens hostilities, calls non-truce allies into the war, and cancels enemy trade and alliance offers. |
| Trade Embargo | 2 PC | Immediately cancels trade with the target and blocks new trade until lifted (`0` PC). |
| Propose / Accept Peace | 0 PC | Negotiates territory transfers or returns, ends hostilities, establishes a truce, and withdraws displaced troops. |

## Trade and conservation

Open **Diplomacy [D] → Trade** to offer recurring hourly swaps of **Steel**, **Cloth** or **Depot supplies**.

- Self-deals, zero quantities, same-good swaps, and trades with countries at war or under embargo are refused.
- Every trade requires an open overland path between both depots across provinces not controlled by enemies or embargoing powers, and both countries must control their own depots.
- Accepting an offer performs the first swap immediately and creates an active agreement; subsequent shifts execute in ascending `AgreementId` order.
- If a route is cut or a party lacks stock, that shift is skipped with zero partial transfer. Global totals of Steel, Cloth and Supplies are strictly conserved across every trade.

## Coalition combat, occupation and legal ownership

- **Neutral territory** cannot be entered or used for supply.
- **Allied territory** permits free transit and supply access (your own depot must still be controlled by you). Allied brigades never fight one another; they combine power and share incoming fire in coalition battles.
- **Liberation vs. occupation**: recapturing a province legally owned by an ally returns control to its legal owner. Capturing an enemy province changes `controller` (occupation) while leaving `owner` unchanged.
- **Production impact**: owned and controlled provinces provide 100% steel/cloth and `owned_controlled / 2` recruits. Occupied foreign provinces provide 50% resources and `0` recruits. Lost home provinces provide `0`.
- **Peace settlements**: every province may appear at most once in a peace proposal. Transfers require active occupation by the receiving belligerent and cannot strip a country of its final province. If a country's depot is legally transferred, its depot relocates to its lowest-ID remaining owned province. Ratification ends the war, clears remaining wartime occupation, enforces a truce, and displaces any unit standing on now-illegal territory to its nearest friendly or allied province.

## Reproduce the checks

```sh
cargo test --locked --no-default-features --test diplomacy -- --nocapture
cargo test --locked --no-default-features --test exchange -- --nocapture
```
