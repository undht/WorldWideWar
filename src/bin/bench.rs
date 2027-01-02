//! Run with cargo run --locked --release --no-default-features --bin bench.
//! See docs/step04.md for the workloads and timing boundaries.
use frontier::Game;
use std::hint::black_box;
use std::time::Instant;

const SEED: u32 = 4;
const HOURS: usize = 72;
const WARMUP: usize = 8 * HOURS;
const SAMPLES: usize = 64 * HOURS;
const WIDTH: usize = 250;
const HEIGHT: usize = 100;
const NODES: usize = WIDTH * HEIGHT;

fn percentile(sorted: &[u128], p: usize) -> u128 {
    sorted[(p * sorted.len()).div_ceil(100) - 1]
}

fn latency(ns: u128, batch: usize) -> String {
    if ns == 0 {
        return "below timer resolution".into();
    }
    format!("{:.2} ns/tick", ns as f64 / batch as f64)
}

fn report(name: &str, batch: usize, samples: &mut [u128]) {
    let measured = &mut samples[WARMUP..];
    measured.sort_unstable();
    let time = |p| latency(percentile(measured, p), batch);
    let seconds = measured.iter().sum::<u128>() as f64 / 1e9;
    println!("{name}: batch={batch} p50={} p99={}", time(50), time(99));
    if seconds > 0.0 {
        println!(
            "  timed throughput: {:.0} ticks/s",
            (batch * measured.len()) as f64 / seconds
        );
    }
}

fn kestrel(batch: usize) {
    let mut samples = Vec::with_capacity(WARMUP + SAMPLES);
    for _ in 0..(WARMUP + SAMPLES) / HOURS {
        // Reset outside the timer. Every timed call advances an active game.
        let mut games = vec![Game::new(SEED); batch];
        for _ in 0..HOURS {
            let start = Instant::now();
            for game in &mut games {
                game.order(1, game.ai(1));
                game.tick();
            }
            black_box(&games);
            samples.push(start.elapsed().as_nanos());
        }
        assert!(games.iter().all(|game| game.hour == HOURS as u32));
    }
    let label = if batch == 1 {
        "Kestrel"
    } else {
        "Kestrel (per-game batch means)"
    };
    report(label, batch, &mut samples);
}

// Synthetic four-neighbor grid with a single bridge across a vertical river.
// Rebuild the shortest-path field from the top-left depot in one BFS.
fn flood(bridge: usize, distances: &mut [usize], queue: &mut Vec<usize>) {
    distances.fill(usize::MAX);
    distances[0] = 0;
    queue.clear();
    queue.push(0);
    let mut head = 0;
    while head < queue.len() {
        let node = queue[head];
        head += 1;
        let x = node % WIDTH;
        let y = node / WIDTH;
        let cost = distances[node] + 1;
        let mut visit = |next: usize| {
            if distances[next] == usize::MAX {
                distances[next] = cost;
                queue.push(next);
            }
        };
        if x > 0 && (x != WIDTH / 2 || y == bridge) {
            visit(node - 1);
        }
        if x + 1 < WIDTH && (x + 1 != WIDTH / 2 || y == bridge) {
            visit(node + 1);
        }
        if y > 0 {
            visit(node - WIDTH);
        }
        if y + 1 < HEIGHT {
            visit(node + WIDTH);
        }
    }
}

fn synthetic() {
    let mut samples = Vec::with_capacity(WARMUP + SAMPLES);
    let mut distances = vec![0; NODES];
    let mut queue = Vec::with_capacity(NODES);
    for tick in 0..WARMUP + SAMPLES {
        let bridge = (SEED as usize + 37 * tick) % HEIGHT;
        let start = Instant::now();
        flood(bridge, &mut distances, &mut queue);
        black_box(&distances);
        samples.push(start.elapsed().as_nanos());
        assert_eq!(queue.len(), NODES);
    }
    report("Synthetic 25,000-node BFS", 1, &mut samples);
}

fn long_campaign() {
    use frontier::diplomacy::{DiplomaticCampaign, LONG_END, Theater, ai};
    let theater = Theater::narvik_1940().expect("narvik 1940");
    let countries: Vec<_> = theater.countries().iter().map(|c| c.id).collect();
    let p0 = countries[0];
    let mut samples = Vec::with_capacity(LONG_END as usize * 3);
    for run in 0..3 {
        let mut game =
            DiplomaticCampaign::new_with_duration(&theater, SEED + run, p0, true, LONG_END);
        for _ in 0..LONG_END {
            let start = Instant::now();
            for &cid in &countries {
                for act in ai::decide(&theater, &game, cid) {
                    let _ = game.apply(&theater, cid, act);
                }
            }
            game.tick(&theater);
            black_box(&game);
            samples.push(start.elapsed().as_nanos());
        }
        assert_eq!(game.hour, LONG_END);
    }
    let measured = &mut samples[LONG_END as usize..];
    measured.sort_unstable();
    let seconds = measured.iter().sum::<u128>() as f64 / 1e9;
    println!(
        "Long Narvik 1940 (v7, 3 AI, 336h): runs=2 ticks={} p50={:.2} us/tick p99={:.2} us/tick",
        measured.len(),
        percentile(measured, 50) as f64 / 1000.0,
        percentile(measured, 99) as f64 / 1000.0,
    );
    if seconds > 0.0 {
        println!(
            "  timed throughput: {:.0} ticks/s",
            measured.len() as f64 / seconds
        );
    }
}

fn main() {
    let cpu = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|line| line.starts_with("model name"))
                .and_then(|line| line.split_once(':'))
                .map(|(_, model)| model.trim().to_owned())
        })
        .or_else(|| std::env::var("PROCESSOR_IDENTIFIER").ok())
        .unwrap_or_else(|| "unknown".into());
    println!(
        "{}-{} CPU={cpu} debug_assertions={}",
        std::env::consts::ARCH,
        std::env::consts::OS,
        cfg!(debug_assertions)
    );
    if std::env::args().any(|a| a == "--long-campaign") {
        long_campaign();
        return;
    }
    println!("seed={SEED} warmup={WARMUP} samples={SAMPLES} per run");
    kestrel(1);
    // Amortize clock overhead. Quantiles here describe per-game batch means.
    kestrel(512);
    synthetic();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_rounding_does_not_imply_zero_cost() {
        assert_eq!(latency(0, 1), "below timer resolution");
        assert_eq!(latency(7000, 500), "14.00 ns/tick");
    }

    #[test]
    fn percentile_uses_nearest_rank() {
        let sorted: Vec<u128> = (1..=101).collect();
        assert_eq!(percentile(&sorted, 50), 51);
        assert_eq!(percentile(&sorted, 99), 100);
    }

    #[test]
    fn changing_bridge_recomputes_all_distances() {
        let mut distances = vec![0; NODES];
        let mut queue = Vec::with_capacity(NODES);
        for bridge in [0, HEIGHT - 1, 4] {
            flood(bridge, &mut distances, &mut queue);
            assert_eq!(queue.len(), 25_000);
            assert_eq!(distances[0], 0);
            assert_eq!(distances[WIDTH - 1], WIDTH - 1 + 2 * bridge);
            assert_eq!(distances[NODES - 1], WIDTH + HEIGHT - 2);
        }
    }
}
