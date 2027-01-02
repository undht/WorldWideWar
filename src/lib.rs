pub mod accessibility;
pub mod campaign;
pub mod content;
pub mod diplomacy;
pub mod industry;
pub mod locale;
pub mod net;
pub mod network;
pub mod opponent;
pub mod staff;
pub mod world;

use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Game {
    pub version: u8,
    pub seed: u32,
    pub hour: u32,
    pub route: [usize; 2],
    pub eta: [u32; 2],
    pub stock: [u32; 2],
    pub points: [u32; 2],
    pub shortage: [u32; 2],
    pub orders: Vec<(u32, usize, usize)>,
    pub log: Vec<[u32; 2]>,
}
impl Game {
    pub fn new(seed: u32) -> Self {
        Self {
            version: 1,
            seed,
            hour: 0,
            route: [0; 2],
            eta: [6; 2],
            stock: [500; 2],
            points: [0; 2],
            shortage: [0; 2],
            orders: vec![],
            log: vec![],
        }
    }
    pub fn capacity(&self, r: usize) -> u32 {
        if r == 0 {
            if (22..30).contains(&self.hour) {
                0
            } else {
                3 + self.seed % 10
            }
        } else {
            10
        }
    }
    pub fn supply(&self, i: usize, r: usize) -> u32 {
        let cap = self.capacity(r);
        let share = if self.route[1 - i] == r {
            cap / 2 + u32::from(self.hour % 2 == i as u32) * (cap % 2)
        } else {
            cap
        };
        share.min(5).min(self.stock[i])
    }
    pub fn order(&mut self, i: usize, r: usize) {
        if self.hour < 72 && r != self.route[i] {
            self.route[i] = r;
            self.eta[i] = if self.hour == 0 {
                [6, 12][r]
            } else {
                self.hour + 4
            };
            self.orders.push((self.hour, i, r))
        }
    }
    pub fn ai(&self, i: usize) -> usize {
        let score = |r| {
            let delay = if self.hour == 0 {
                [6, 12][r]
            } else if self.route[i] == r {
                self.eta[i].saturating_sub(self.hour)
            } else {
                4
            };
            self.supply(i, r) * (24.min(72 - self.hour).saturating_sub(delay))
        };
        let current = self.route[i];
        if score(1 - current) > score(current) {
            1 - current
        } else {
            current
        }
    }
    pub fn tick(&mut self) {
        if self.hour >= 72 {
            return;
        }
        let mut power = [0; 2];
        for (i, p) in power.iter_mut().enumerate() {
            let n = self.supply(i, self.route[i]);
            self.stock[i] -= n;
            self.shortage[i] += u32::from(n < 5);
            if self.hour >= self.eta[i] {
                *p = n
            }
        }
        for i in 0..2 {
            self.points[i] += power[i].saturating_sub(power[1 - i])
        }
        self.log.push(power);
        self.hour += 1;
    }
    pub fn encode(&self) -> String {
        serde_json::to_string(self).unwrap()
    }
    pub fn load(s: &str) -> Option<Self> {
        let g: Self = serde_json::from_str(s).ok()?;
        if g.version != 1 || g.hour > 72 {
            return None;
        }
        let mut replay = Self::new(g.seed);
        for &(h, i, r) in &g.orders {
            if h > g.hour || i > 1 || r > 1 {
                return None;
            }
            while replay.hour < h {
                replay.tick()
            }
            replay.order(i, r)
        }
        while replay.hour < g.hour {
            replay.tick()
        }
        (replay == g).then_some(g)
    }
}
#[test]
fn shared() {
    let mut g = Game::new(0);
    for h in 0..72 {
        let a = g.supply(0, 0);
        let b = g.supply(1, 0);
        assert_eq!(a + b, g.capacity(0));
        assert_eq!(a + b == 0, (22..30).contains(&h));
        g.tick()
    }
    g.stock[0] = 0;
    assert_eq!(g.supply(0, 1), 0)
}
#[test]
fn replay() {
    let mut g = Game::new(9);
    assert_eq!(g.ai(0), 0);
    assert_eq!(Game::new(0).ai(0), 1);
    for h in 0..72 {
        if h == 15 {
            g.order(0, 1)
        }
        g.tick();
        assert_eq!(Some(g.clone()), Game::load(&g.encode()));
        if h == 6 {
            assert_eq!(g.points, [0, 0])
        }
    }
}
