//! CI exchanges the two Kestrel save formats and full replays between native
//! platforms. Plain cargo test runs the same checks locally.
use frontier::Game;
use frontier::campaign::Campaign;
use frontier::world::{
    Country::{Alder, Veyra},
    ProvinceId, World,
};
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
    map_states: Vec<String>,
}

fn step(game: &mut Game, orders: &[Order]) {
    for &(hour, side, route) in orders {
        if hour == game.hour {
            game.order(side, route);
        }
    }
    game.tick();
}

// Both sides follow fixed orders. H26 captures unit 3 mid-move during the cut.
// Orders after the reload converge on Kestrel Crossing and trigger combat.
fn step_map(world: &World, game: &mut Campaign) {
    let order = match game.hour {
        0 => Some((Veyra, 2, 150)),
        3 => Some((Alder, 0, 120)),
        24 => Some((Veyra, 3, 300)),
        28 => Some((Veyra, 2, 300)),
        35 => Some((Alder, 0, 300)),
        36 => Some((Alder, 1, 300)),
        _ => None,
    };
    if let Some((side, unit, target)) = order {
        game.order(world, side, unit, ProvinceId(target))
            .expect("scripted map order");
    }
    game.tick(world);
}

fn reference() -> Trace {
    let mut game = Game::new(SEED);
    let world = World::kestrel().unwrap();
    let mut map = Campaign::new(&world, SEED, Veyra);
    let mut states = vec![game.encode()];
    let mut map_states = vec![map.encode()];
    for _ in 0..HOURS {
        step(&mut game, &ORDERS);
        states.push(game.encode());
        step_map(&world, &mut map);
        map_states.push(map.encode());
    }
    assert_eq!(game.points, [48, 24]);
    assert!(!map.battles.is_empty(), "map trace must include combat");
    Trace {
        producer: OS.into(),
        seed: SEED,
        orders: game.orders,
        states,
        map_states,
    }
}

fn verify(trace: Trace, save: &str, map_save: &str, expected_os: &str) {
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

    let world = World::kestrel().unwrap();
    assert_eq!(trace.map_states.len(), HOURS + 1);
    assert_eq!(
        map_save, trace.map_states[SAVE_AT],
        "map save differs from H26 trace"
    );
    let mut map_resumed = Campaign::load(&world, map_save).expect("H26 map save rejected");
    assert_eq!(map_resumed.hour, SAVE_AT as u32);
    assert_eq!(map_resumed.player, Veyra);
    assert_eq!(map_resumed.unit(3).unwrap().remaining, 1);
    let mut edited = map_resumed.clone();
    edited.stock[1] += 1;
    assert!(
        Campaign::load(&world, &edited.encode()).is_none(),
        "accepted edited map stock"
    );

    // Rebuild every state on this machine independently of the imported save.
    let mut local = Game::new(trace.seed);
    let mut map_local = Campaign::new(&world, trace.seed, Veyra);
    for (hour, expected) in trace.states.iter().enumerate() {
        if hour > 0 {
            step(&mut local, &trace.orders);
            step_map(&world, &mut map_local);
        }
        assert_eq!(&local.encode(), expected, "replay differs at H{hour}");
        assert_eq!(
            map_local.encode(),
            trace.map_states[hour],
            "map replay differs at H{hour}"
        );
        if hour >= SAVE_AT {
            if hour > SAVE_AT {
                step(&mut resumed, &trace.orders);
                step_map(&world, &mut map_resumed);
            }
            assert_eq!(resumed, local, "resumed state differs at H{hour}");
            assert_eq!(map_resumed, map_local, "resumed map differs at H{hour}");
        }
    }
    println!(
        "{expected_os} -> {OS}: v1 and v2 replay H0–H72, reload H26–H72 and edited score/stock checked"
    );
}

#[test]
fn save_and_replay_exchange() {
    let dir = Path::new("target/exchange");
    let save_path = dir.join("save.json");
    let trace_path = dir.join("trace.json");
    let map_path = dir.join("map-save.json");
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
            let map_save = fs::read_to_string(map_path).expect("missing foreign map save");
            verify(trace, &save, &map_save, source);
        }
        Ok(mode) if mode == "export" => {
            let trace = reference();
            fs::create_dir_all(dir).unwrap();
            fs::write(&save_path, &trace.states[SAVE_AT]).unwrap();
            fs::write(&map_path, &trace.map_states[SAVE_AT]).unwrap();
            fs::write(&trace_path, serde_json::to_vec(&trace).unwrap()).unwrap();
            let saved = fs::read_to_string(save_path).unwrap();
            let recorded = serde_json::from_slice(&fs::read(trace_path).unwrap()).unwrap();
            let map_save = fs::read_to_string(map_path).unwrap();
            verify(recorded, &saved, &map_save, OS);
        }
        Err(env::VarError::NotPresent) => {
            let trace = reference();
            let save = trace.states[SAVE_AT].clone();
            let map_save = trace.map_states[SAVE_AT].clone();
            verify(trace, &save, &map_save, OS);
        }
        other => panic!("unexpected KESTREL_EXCHANGE mode {other:?}"),
    }
}
