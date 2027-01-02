# Industry and replacements

Open **Industry** in a new strategy campaign. Four factories start evenly split between rifles and field kits. Use **+** and **−** to shift one factory between the queues. **Set first** gives a queue first claim on steel. Orders change the next shift. The previous hour's output and shortage stay visible until the next tick.

## Run a shortage drill

1. Start the seed 4 campaign as Alder. Before advancing, open Industry and click **+** twice beside Rifles. The allocation should read four rifles and zero kits.
2. Close the panel, advance one hour and pause. Reopen Industry. The kit queue has no factories, so no replacements can be sent even though rifles accumulated.
3. Click **+** twice beside Field kits. Close the panel and advance one more hour. With full supply, each surviving damaged brigade now receives one replacement. A save taken between these shifts retains the allocation.

## How a shift works

After combat, each controlled plain yields one steel and one cloth, each hill yields one steel, and each forest yields one cloth. Every two controlled provinces, including towns, provide one recruit. Contested provinces yield nothing.

| Queue | Cost per item | Output |
|---|---|---|
| Rifles | 1 steel | Up to one rifle per assigned factory per hour |
| Field kits | 1 steel and 1 cloth | Up to one kit per assigned factory per hour |

Unused materials, equipment and manpower carry over. The stock cards show balances after spending, with gross hourly production in green. If three steel arrive and each queue has two factories, rifles first produces two rifles and one kit. Reversing priority the next hour lets the extra rifle pair with a new kit, provided cloth and recruits are available.

Each surviving damaged brigade requests one strength point per hour. The weakest gets first access, with ties decided by formation ID. Receiving a replacement requires full field supply and consumes one rifle, one kit and one recruit. An undersupplied brigade keeps its equipment in reserve. Destroyed formations stay destroyed, and strength cannot exceed 100.

Run `cargo test --locked --test industry` for the shortage, recovery, control, ordering and replay tests.
