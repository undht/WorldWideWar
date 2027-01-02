# The Kestrel region

Choose **Regional campaign** on the map toolbar to play on 111 provinces. The 12 original locations, depots, formation starts, objective, two main routes and rail closure remain. Another 99 named sites and their roads open detours through forest, hills, fields and towns. Supply and movement use the expanded graph. A regional campaign cannot be resumed against the local map.

- **Front** shows current control. Heavy routes mark the original corridors. Thin lines are feeder roads.
- **Supply** traces the selected formation's route. At overview scale, hover or select a province to inspect its local capacities. At 180% and above, all visible feeder roads show their capacities.
- **Terrain** colors fields wheat, forests green, hills ochre and towns slate. Hover to read a province's terrain even if the colors look similar.
- Zoom in to separate friendly formations stationed in the same province. Below 150% they share a counter with a count. At 160% and above additional province names appear as space permits. Selecting a province prioritizes its label.

## Reproducing the checks

Run these commands from the repository root.

```sh
cargo test --locked --test region
cargo test --locked --bin desktop atlas
cargo test --locked --release --bin desktop profile_picking -- --ignored --nocapture
cargo test --locked --release --no-default-features --test region stress_25000 -- --ignored --nocapture
```

The tests check deterministic IDs, reachability during the rail closure, save isolation, arrival at a new province, exact shared edges and selection, unit stacking, viewport culling and links crossing the viewport. The two explicitly requested workloads run separately from normal unit tests.

## Measurement notes

On Linux with an AMD EPYC 9V74, a preliminary optimized CPU profile at `f323aba` took 89.9 ms for 10,000 local map picks at 1× and 98.9 ms at 4×. The old picker could scan 2,363 triangles for a single point. The new picker first checks each province's bounding rectangle, and drawing skips provinces outside the viewport. The test scans the same deterministic screen positions at both zoom levels.

| Release workload | Triangles | Atlas creation | 10,000 picks at 1× | 10,000 picks at 4× |
|---|---:|---:|---:|---:|
| Local | 2,363 | 0.18 ms | 21.75 ms | 14.33 ms |
| Regional | 6,876 | 2.23 ms | 8.61 ms | 2.43 ms |

The regional cells are smaller. Their bounding rectangles reject most point queries before the triangle test. These are sample CPU timings on a shared host. They exclude input sampling, drawing and display latency.

The separate routing test loads a 250 × 100 grid of plains with 49,650 links through the normal scenario parser. A production route search at H26 from corner to corner returned 348 hops and 696 simulated hours in 7.62 ms in one release run. The timer excludes graph setup. This exercises the 25,000-node graph only. The graph stress test never builds province polygons, simulates a campaign or draws a frame.

## Desktop timings at 6×

The [desktop workflow](../.github/workflows/playtest.yml) measures the release build at 960 × 540 with software OpenGL. The Python driver starts one campaign per map. After 24 warm-up frames, it alternates 100 clicks on Terrain and Front using XTest on a dedicated Linux display or window messages sent to the Windows test process. Fast-forward restarts at the campaign deadline if necessary.

Frame time measures the interval between consecutive returns from the render loop's frame swap. Click time runs from input dispatch until the driver receives acknowledgment after the first frame drawn with the new layer. It includes scheduling and pipe overhead and excludes physical display latency. Each p99 uses the nearest rank. Compare maps on the same host. Software rendering on shared runners cannot predict performance on a player's GPU.

On Linux with Xvfb, XTest and Mesa installed, run the following in a terminal.

```sh
cargo build --locked --release --bin desktop
KESTREL_XVFB=1 LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a python3 tools/map_timing.py target/release/desktop
```

On Windows use `python tools/map_timing.py target/release/desktop.exe` with OpenGL available and other Kestrel windows closed. The hosted runner uses a private Mesa directory.

### Windows and Linux comparison at `3c8f614`

[Desktop run 53296064620](https://github.com/undht/WorldWideWar/actions/runs/53296064620) recorded 300 timed frames and 100 layer changes for each row. Values are milliseconds. Lower is faster.

| Hosted runner | Provinces | Frame median | Frame p99 | Click median | Click p99 |
|---|---:|---:|---:|---:|---:|
| Linux | 12 | 16.36 | 20.07 | 49.07 | 53.55 |
| Linux | 111 | 20.60 | 25.23 | 61.84 | 74.42 |
| Windows | 12 | 42.71 | 50.70 | 128.38 | 139.58 |
| Windows | 111 | 57.63 | 61.80 | 172.99 | 179.97 |

The regional view added 5.16 ms to frame p99 on Linux and 11.11 ms on Windows. The corresponding click increases were 20.87 ms and 40.39 ms. The current frame draws the map before handling the toolbar, so the new layer first appears on the following frame. The timing includes that delay. Retest on hardware graphics before setting targets for player machines.

In [native run 53296064591](https://github.com/undht/WorldWideWar/actions/runs/53296064591), the separate 25,000-node search took 7.69 ms on Linux and 10.01 ms on Windows. Both routes used 348 links.
