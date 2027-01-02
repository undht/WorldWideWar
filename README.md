# WorldWideWar

An original WWII grand strategy game planned for native Windows and Linux, written in Rust.

## Play Kestrel Crossing

Install stable Rust with Cargo and run `cargo run --locked --release` from this directory. Linux requires X11 or XWayland and OpenGL. The map starts paused. Choose Alder or Veyra, select a formation and a destination, issue orders and press Play. Hold the town at H72 to win.

Open **Tutorial** or press **F1** to practice solving a supply shortage without changing your campaign. At H72 use **Battle reports** to review the fighting or **View summary** to reopen the result. [Tutorial and test notes](docs/step13.md)

## Campaign controls

- Switch to **Regional campaign** to explore [111 provinces](docs/region.md), or start there with `cargo run --locked --release -- --region`. Switch back to **Local campaign** to resume the 12-province map. Both campaigns pause on switching. Save each one separately before quitting.
- Choose **Front**, **Supply** or **Terrain**. Zoom in to separate friendly units in a stack.
- Open [Industry](docs/industry.md) to shift factories between rifles and field kits. If replacements fall short, check the last shift for the cause.
- Open [Staff office](docs/staff.md) to research an upgrade, choose doctrine, equip each brigade and link their orders. Close the office and press Play to advance research.

The two map saves in your home directory are `www-kestrel-map-v3.json` and `www-kestrel-region-v3.json`. If no local v3 file exists, **Load** on the local map can resume `www-kestrel-map-v2.json` under its original rules. Start a new campaign with **Restart** to use factories and staff orders. For the original two-route scenario with its own v1 save, run `cargo run --locked --release -- --classic`.

## Development and verification

Follow the [roadmap](ROADMAP.md) and [current handoff](CURRENT_STATUS.md).

- [Desktop playtest](docs/step02.md) covers controls, arrival times and the closure.
- [Windows and Linux replay exchange](docs/step03.md) checks native saves in both directions.
- [Benchmark notes](docs/step04.md) explain the two workloads. Run `cargo run --locked --release --no-default-features --bin bench` to measure this machine.
- [Kestrel province data](docs/step05.md) defines the validated 12-province graph. See [orders and logistics](docs/network.md) and [AI trials](docs/opponent.md).
