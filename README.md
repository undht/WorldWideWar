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
- Select a lead brigade and target, then press **P** for [Front orders](docs/operations.md). Hold or automatically deploy the other brigade as a reserve. Check the [weather forecast](docs/logistics17.md) and reclaim missing supply links before encirclement causes losses.
- Click **Three Valleys** or press **D** (or launch with `cargo run --locked --release -- --diplomacy`) for the three-country [diplomacy, trade, politics, occupation and peace campaign](docs/diplomacy.md) with Alder, Barrow and Corva.
- Click **Skerry Strait** from Three Valleys (or launch with `cargo run --locked --release -- --maritime`) for the [maritime, convoy, air mission and amphibious campaign](docs/maritime.md). Press **N** for **Air & Naval** command (escorts, raiders, air superiority, interdiction, CAS, Recon and convoy building).
- Click **Enable Intel & Fog [I]** inside Three Valleys (or launch with `cargo run --locked --release -- --intel`) for [fog of war, reconnaissance sweeps and coalition planning](docs/intel.md) (`v7`).
- Click **Scenarios [M]** / **Mods [M]** (or press **M**) to browse [original historical scenarios, external mods, language switching and license provenance](docs/content.md), or press **L** to toggle **English / Español**. Launch directly with `--narvik`, `--meuse`, `--lang es`, `--locale <file>`, `--mod mods/example_baltic_1939`, or `--scenario <file>`. Validate assets and mods headlessly with `cargo run --locked --no-default-features --bin validate`.
- Run the headless dedicated server with `cargo run --locked --release --no-default-features --bin server -- --bind 127.0.0.1:7878 --scenario narvik_1940` and connect with `cargo run --locked --release -- --connect 127.0.0.1:7878 --country 1` for [multiplayer synchronization and reconnect](docs/multiplayer.md). Verify multi-process loopback sessions with `python3 tools/mixed_mp.py --role local --bin-dir target/release`.
- Press **A** or **F2** for **Accessibility & Controls** (`100%` / `115%` / `130%` text scale, high contrast, non-color hatching/pin shapes/tags, keyboard guide and **F1** drill), toggle **Duration: 72h / 336h** inside **Scenarios [M]** (or pass `--long`, `--hours <N>`, `--ui-scale 130`, `--high-contrast`, `--non-color`, `--a11y`, `--window WxH`), and build verified native bundles with `python3 tools/package_release.py --verify`. See [release & stability notes](docs/release.md).

New map campaigns save to `www-kestrel-map-v4.json`, `www-kestrel-region-v4.json`, `www-three-valleys-v5.json`, `www-skerry-strait-v6.json`, `www-three-valleys-intel-v7.json`, `www-narvik-1940-v7.json`, `www-meuse-scheldt-1940-v7.json`, or `www-mod-<id>-v7.json` (plus `www-<slug>-336h-v<ver>.json` for long campaigns and `www-accessibility.json` for preferences) in your home directory. Each Kestrel map loads its newest available format. If the v4 file is absent, Load looks for v3 and then v2. Earlier campaigns keep their own rules and save slot. Choose **Restart** to use the new systems. For the original two-route scenario with its own v1 save, run `cargo run --locked --release -- --classic`.

## Development and verification

Follow the [roadmap](ROADMAP.md), [current handoff](CURRENT_STATUS.md) and [third-party notices](THIRD_PARTY_NOTICES.md).

- [Desktop playtest](docs/step02.md) covers controls, arrival times and the closure.
- [Windows and Linux replay exchange](docs/step03.md) checks native saves in both directions.
- [Benchmark notes](docs/step04.md) explain the two workloads. Run `cargo run --locked --release --no-default-features --bin bench` to measure this machine.
- [Kestrel province data](docs/step05.md) defines the validated 12-province graph. See [orders and logistics](docs/network.md) and [AI trials](docs/opponent.md).
