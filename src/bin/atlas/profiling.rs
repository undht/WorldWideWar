//! --profile-map is driven by tools/map_timing.py. A layer click is
//! handled after drawing the map. Acknowledge it after the *next* render.
use std::io::{self, Write};
use std::time::Instant;

pub(super) struct Profile {
    start: Instant,
    intervals: Vec<u128>,
    previous: bool,
    pending: bool,
    samples: usize,
}
impl Profile {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            intervals: Vec::new(),
            previous: false,
            pending: false,
            samples: 0,
        }
    }
    pub fn sample(&mut self, terrain: bool) -> bool {
        const WARM: usize = 24;
        let now = Instant::now();
        self.intervals
            .push(now.duration_since(self.start).as_micros());
        self.start = now;
        if self.intervals.len() == WARM {
            println!("READY");
            io::stdout().flush().unwrap();
        }
        if self.pending {
            self.samples += 1;
            println!("UPDATED {}", self.samples);
            io::stdout().flush().unwrap();
        }
        self.pending = terrain != self.previous;
        self.previous = terrain;
        if self.samples == 100 {
            let frames = &mut self.intervals[WARM..];
            frames.sort_unstable();
            println!(
                "FRAMES {} p50_us={} p99_us={}",
                frames.len(),
                frames[frames.len().div_ceil(2) - 1],
                frames[(99 * frames.len()).div_ceil(100) - 1]
            );
            return true;
        }
        false
    }
}
