//! CI exports a real mid-game save and the complete replay from one OS, then
//! consumes them on the other. Plain cargo test runs the same checks locally.
use frontier::Game;
use serde::{Deserialize, Serialize};
use std::env::{self, consts::OS};
use std::fs;
use std::path::Path;

type Order = (u32, usize, usize);
const ORDERS: [Order; 3] = [(0, 1, 1), (15, 1, 0), (35, 0, 1)];
const SEED: u32 = 4;
const SAVE_AT: usize = 26;
const HOURS: usize = 72;

#[derive(Serialize, Deserialize)]
struct Trace {
    producer: String,
    seed: u32,
    orders: Vec<Order>,
    // Index zero is the starting position, before any orders.
    states: Vec<String>,
}

fn step(game: &mut Game, orders: &[Order]) {
    for &(hour, side, route) in orders {
        if hour == game.hour {
            game.order(side, route);
        }
    }
    game.tick();
}

fn reference() -> Trace {
    let mut game = Game::new(SEED);
    let mut states = vec![game.encode()];
    for _ in 0..HOURS {
        step(&mut game, &ORDERS);
        states.push(game.encode());
    }
    assert_eq!(game.points, [48, 24]);
    Trace {
        producer: OS.into(),
        seed: SEED,
        orders: game.orders,
        states,
    }
}

fn verify(trace: Trace, save: &str, expected_os: &str) {
    assert_eq!(trace.producer, expected_os, "wrong source artifact");
    assert_eq!(trace.seed, SEED);
    assert_eq!(trace.orders, ORDERS, "unexpected replay commands");
    assert_eq!(trace.states.len(), HOURS + 1);
    assert_eq!(save, trace.states[SAVE_AT], "save differs from H26 trace");
    let mut resumed = Game::load(save).expect("H26 save rejected");
    assert_eq!(resumed.hour, SAVE_AT as u32);

    // Alter a derived field while preserving valid JSON and the command log.
    let mut edited = resumed.clone();
    edited.points[0] += 1;
    assert!(
        Game::load(&edited.encode()).is_none(),
        "accepted edited score"
    );

    // Rebuild every state on this machine independently of the imported save.
    let mut local = Game::new(trace.seed);
    for (hour, expected) in trace.states.iter().enumerate() {
        if hour > 0 {
            step(&mut local, &trace.orders);
        }
        assert_eq!(&local.encode(), expected, "replay differs at H{hour}");
        if hour >= SAVE_AT {
            if hour > SAVE_AT {
                step(&mut resumed, &trace.orders);
            }
            assert_eq!(resumed, local, "resumed state differs at H{hour}");
        }
    }
    println!("{expected_os} -> {OS}: replay H0–H72, reload H26–H72 and edited score checked");
}

#[test]
fn save_and_replay_exchange() {
    let dir = Path::new("target/exchange");
    let save_path = dir.join("save.json");
    let trace_path = dir.join("trace.json");
    match env::var("KESTREL_EXCHANGE") {
        Ok(mode) if mode == "verify" => {
            let source = match OS {
                "linux" => "windows",
                "windows" => "linux",
                _ => panic!("unsupported verification platform {OS}"),
            };
            let save = fs::read_to_string(save_path).expect("missing foreign save");
            let data = fs::read(trace_path).expect("missing foreign trace");
            let trace = serde_json::from_slice(&data).expect("invalid foreign trace");
            verify(trace, &save, source);
        }
        Ok(mode) if mode == "export" => {
            let trace = reference();
            fs::create_dir_all(dir).unwrap();
            fs::write(&save_path, &trace.states[SAVE_AT]).unwrap();
            fs::write(&trace_path, serde_json::to_vec(&trace).unwrap()).unwrap();
            let saved = fs::read_to_string(save_path).unwrap();
            let recorded = serde_json::from_slice(&fs::read(trace_path).unwrap()).unwrap();
            verify(recorded, &saved, OS);
        }
        Err(env::VarError::NotPresent) => {
            let trace = reference();
            let save = trace.states[SAVE_AT].clone();
            verify(trace, &save, OS);
        }
        other => panic!("unexpected KESTREL_EXCHANGE mode {other:?}"),
    }
}
