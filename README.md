# WorldWideWar

An original WWII grand strategy game planned for native Windows and Linux, written in Rust.

## First playable scenario

Hold a contested town for 72 simulated hours. Choose between a fast route with limited supply and a longer route that can support a larger force. The prototype will let players compare delivery forecasts, diagnose shortages and see why a battle turned.

## Development

Start with [the first implementation brief](START_HERE.md). The [architecture report](docs/Rust%20WWII%20Strategy%20Game%20Architecture.pdf) provides longer-term design ideas. Verify dependency versions and measure performance locally before adopting its targets.

## Run Kestrel Crossing

Install stable Rust with Cargo. From this directory run `cargo run --locked --release` on Windows or Linux with a graphical session. On Linux use X11 or XWayland and OpenGL. Choose the rail junction or valley road and click Play. You command one brigade. Switching after the clock starts costs four hours. The rail link closes during hours 22–29. The highest cumulative combat score wins at hour 72. Save uses www-kestrel-v1.json in your home directory.

Run `cargo test --locked` for the rules and replay tests. Run `cargo run --locked --no-default-features --bin sim` for a 40-match CSV comparing a forecast policy with always taking rail.

## Development and verification

Follow the [roadmap](ROADMAP.md) and [current handoff](CURRENT_STATUS.md).

- [Desktop playtest](docs/step02.md) covers controls, arrival times and the closure.
- [Windows and Linux replay exchange](docs/step03.md) checks native saves in both directions.
- [Benchmark notes](docs/step04.md) explain the two workloads. Run `cargo run --locked --release --no-default-features --bin bench` to measure this machine.
- [Kestrel province data](docs/step05.md) defines the validated 12-province graph. The client still shows the original route diagram.
