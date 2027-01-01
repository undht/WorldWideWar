# Step 04 • Headless timing baseline

Run the following command on Linux or Windows. It uses the release profile with graphics disabled and needs no display, GPU or external benchmark library.

```sh
cargo run --locked --release --no-default-features --bin bench
```

## Kestrel Crossing

One game tick covers one simulated hour. The first side stays on rail. The second side evaluates and issues its AI order, then the game advances combat, supplies and the log. Each campaign starts with seed 4 and ends at hour 72. Setup, teardown, saves, reporting and rendering are excluded.

The first measurement times individual ticks. At this scale, clock overhead and resolution materially affect latency. The second measurement times one hour across 512 independent games sequentially, then divides the elapsed time by 512. Its p99 describes **batch means** and cannot estimate a single tick's worst-case latency.

| Run | Single p50 (ns) | Single p99 (ns) | Single ticks/s | Batch mean p50 (ns) | Batch mean p99 (ns) | Batched ticks/s |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 50 | 90 | 19,787,610 | 22.12 | 691.45 | 14,609,056 |
| 2 | 30 | 60 | 29,142,608 | 17.94 | 504.88 | 18,452,146 |
| 3 | 40 | 70 | 25,366,767 | 16.86 | 316.18 | 14,957,884 |

## Synthetic 25,000-node network

One synthetic tick rebuilds an entire distance field by breadth-first search on a 250 × 100 grid with four-way adjacency. A river separates columns 124 and 125 except at one bridge. The bridge moves to row `(4 + 37 × tick) mod 100`. Each pass resets and reuses the distance and queue buffers, starts in the upper-left corner and checks that all 25,000 nodes were reached. The reachability assertion runs outside the timer.

| Run | p50 (ms) | p99 (ms) | Full searches/s |
|---|---:|---:|---:|
| 1 | 0.159 | 4.299 | 2,720 |
| 2 | 0.150 | 3.039 | 2,393 |
| 3 | 0.160 | 8.248 | 1,512 |

These timings cover only the synthetic traversal. A future 25,000-province game will have different data and simulation work. Measure that game directly once available.

## Reproduction and limitations

- Recorded three consecutive runs on a shared Debian 13 x86-64 VM with three visible vCPUs, AMD EPYC 9V74, Rust 1.101.0, Cargo release profile, one benchmark thread. Windows timings remain unmeasured.
- Each workload discards 576 warmup samples and keeps 4,608 timed samples. For Kestrel these are 8 warmup and 64 measured campaigns per game. Each run uses the same deterministic inputs.
- The program sorts elapsed wall-clock nanoseconds from Rust's monotonic clock and reports nearest-rank p50 and p99. Throughput divides total updates by total measured time, including scheduler interruptions.
- The variation between runs, especially the synthetic p99, makes this a noisy reference. Compare repeated measurements on equivalent idle hardware before drawing conclusions about an optimization. These measurements do not cover frame times or input response.
- Run `cargo test --locked --no-default-features --bin bench` to check percentile indexing, reachability and path distances as the bridge changes.
