//! CI exchanges all four Kestrel save formats and full replays between native
//! platforms. Plain cargo test runs the same checks locally.
use frontier::Game;
use frontier::campaign::{Campaign, FrontOrder};
use frontier::industry::{IndustryOrder, Product};
use frontier::staff::{StaffOrder, Technology};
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

fn foreign_os() -> &'static str {
    match OS {
        "linux" => "windows",
        "windows" => "linux",
        _ => panic!("unsupported verification platform {OS}"),
    }
}

#[test]
fn save_and_replay_exchange() {
    let dir = Path::new("target/exchange");
    let save_path = dir.join("save.json");
    let trace_path = dir.join("trace.json");
    let map_path = dir.join("map-save.json");
    match env::var("KESTREL_EXCHANGE") {
        Ok(mode) if mode == "verify" => {
            let source = foreign_os();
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

// Save while research and a joint march to a regional-only province are in progress.
fn step_region(world: &World, game: &mut Campaign) {
    match game.hour {
        0 => game
            .industry_order(Alder, IndustryOrder::AllocateRifles(3))
            .unwrap(),
        23 => game
            .staff_order(Alder, StaffOrder::Research(Technology::Radios))
            .unwrap(),
        24 => {
            game.staff_order(Alder, StaffOrder::Group(true)).unwrap();
            game.group_order(world, Alder, ProvinceId(1104)).unwrap();
        }
        27 => game
            .industry_order(Alder, IndustryOrder::Prioritize(Product::Kits))
            .unwrap(),
        30 => {
            game.staff_order(Veyra, StaffOrder::Group(true)).unwrap();
            game.group_order(world, Veyra, world.objective()).unwrap();
        }
        33 => game.group_order(world, Alder, world.objective()).unwrap(),
        _ => {}
    }
    game.tick(world);
}

#[test]
fn regional_strategy_exchange() {
    let w = World::regional().unwrap();
    let mut game = Campaign::strategy(&w, SEED, Alder);
    let mut resumed = exchange_map(&w, &mut game, "region-v3", step_region);
    let strategy = resumed.strategy.as_ref().unwrap();
    assert_eq!(strategy.staff[0].progress, 3);
    assert_eq!(strategy.industry[0].rifle_factories, 3);
    assert!(resumed.grouped(Alder));
    assert_eq!(
        resumed.unit(0).unwrap().path.last(),
        Some(&ProvinceId(1104))
    );
    resumed.strategy.as_mut().unwrap().staff[0].progress += 1;
    assert!(
        Campaign::load(&w, &resumed.encode()).is_none(),
        "accepted edited research"
    );
}

fn step_front(w: &World, game: &mut Campaign) {
    match game.hour {
        0 => game.order(w, Alder, 0, ProvinceId(140)).unwrap(),
        1 => game
            .front_order(w, Alder, 0, w.objective(), FrontOrder::Hold)
            .unwrap(),
        26 => game
            .front_order(w, Alder, 0, w.objective(), FrontOrder::Commit)
            .unwrap(),
        35 => game
            .front_order(w, Alder, 0, w.objective(), FrontOrder::Stop)
            .unwrap(),
        _ => {}
    }
    game.tick(w);
}

#[test]
fn front_and_encirclement_exchange() {
    let w = World::kestrel().unwrap();
    let mut game = Campaign::operations(&w, SEED, Alder);
    let mut resumed = exchange_map(&w, &mut game, "front-v4", step_front);
    assert_eq!(resumed.front(Alder).unwrap().sent_to, None);
    let ops = resumed.operations.as_mut().unwrap();
    assert_eq!(ops.isolated[0], 4);
    assert_eq!(ops.attrition[0], 4);
    ops.isolated[0] = 0;
    assert!(
        Campaign::load(&w, &resumed.encode()).is_none(),
        "accepted edited isolation"
    );
}

fn exchange_map(
    world: &World,
    game: &mut Campaign,
    label: &str,
    step: fn(&World, &mut Campaign),
) -> Campaign {
    let dir = Path::new("target/exchange");
    let save_path = dir.join(format!("{label}.json"));
    let trace_path = dir.join(format!("{label}-trace.json"));
    let mut states = vec![game.encode()];
    for _ in 0..HOURS {
        step(world, game);
        states.push(game.encode());
    }
    assert!(!game.battles.is_empty());
    let (source, save) = match env::var("KESTREL_EXCHANGE") {
        Ok(mode) if mode == "verify" => {
            let (producer, recorded): (String, Vec<String>) =
                serde_json::from_slice(&fs::read(trace_path).unwrap()).unwrap();
            assert_eq!(producer, foreign_os());
            assert_eq!(recorded.len(), states.len());
            for (hour, (local, foreign)) in states.iter().zip(recorded).enumerate() {
                assert_eq!(*local, foreign, "{label} replay differs at H{hour}");
            }
            (foreign_os(), fs::read_to_string(save_path).unwrap())
        }
        Ok(mode) if mode == "export" => {
            fs::create_dir_all(dir).unwrap();
            fs::write(&save_path, &states[SAVE_AT]).unwrap();
            fs::write(trace_path, serde_json::to_vec(&(OS, &states)).unwrap()).unwrap();
            (OS, fs::read_to_string(save_path).unwrap())
        }
        Err(env::VarError::NotPresent) => (OS, states[SAVE_AT].clone()),
        other => panic!("unexpected KESTREL_EXCHANGE mode {other:?}"),
    };
    assert_eq!(save, states[SAVE_AT], "{label} H26 save mismatch");
    let saved = Campaign::load(world, &save).expect("H26 map save rejected");
    let mut resumed = saved.clone();
    for (hour, expected) in states.iter().enumerate().skip(SAVE_AT) {
        if hour > SAVE_AT {
            step(world, &mut resumed);
        }
        assert_eq!(
            &resumed.encode(),
            expected,
            "{label} reload differs at H{hour}"
        );
    }
    println!("{source} -> {OS}: {label} replay H0–H72 and reload H26–H72 checked");
    saved
}

fn step_diplomacy(
    theater: &frontier::diplomacy::Theater,
    game: &mut frontier::diplomacy::DiplomaticCampaign,
) {
    use frontier::diplomacy::{
        CountryId, DiplomacyAction::*, PolicyKind, TerritoryTerm, TradeGood, UnitId,
    };
    const ALDER: CountryId = CountryId(1);
    const BARROW: CountryId = CountryId(2);
    const CORVA: CountryId = CountryId(3);
    const REDVALE: ProvinceId = ProvinceId(340);

    match game.hour {
        0 => {
            game.apply(theater, ALDER, ProposeAlliance { target: BARROW })
                .unwrap();
            let prop = game.alliance_proposals[0].id;
            game.apply(theater, BARROW, AcceptAlliance { proposal: prop })
                .unwrap();
            game.apply(
                theater,
                BARROW,
                ProposeTrade {
                    to: CORVA,
                    give_good: TradeGood::Cloth,
                    give_amount: 1,
                    want_good: TradeGood::Steel,
                    want_amount: 1,
                },
            )
            .unwrap();
            let offer = game.trade_offers[0].id;
            game.apply(theater, CORVA, AcceptTrade { offer }).unwrap();
            // War cancels the Barrow-Corva trade and brings ally Barrow against Corva.
            game.apply(theater, ALDER, DeclareWar { target: CORVA })
                .unwrap();
            game.apply(
                theater,
                ALDER,
                Move {
                    unit: UnitId(10),
                    target: REDVALE,
                },
            )
            .unwrap();
            game.apply(
                theater,
                BARROW,
                Move {
                    unit: UnitId(21),
                    target: REDVALE,
                },
            )
            .unwrap();
        }
        4 => {
            game.apply(theater, ALDER, EnactPolicy(PolicyKind::WarEconomy))
                .unwrap();
        }
        30 => {
            let war = *game.wars.keys().next().unwrap();
            game.apply(
                theater,
                ALDER,
                ProposePeace {
                    war,
                    to: CORVA,
                    terms: vec![TerritoryTerm::Transfer {
                        province: REDVALE,
                        to: ALDER,
                    }],
                    truce_hours: 12,
                },
            )
            .unwrap();
            let prop = game.peace_proposals[0].id;
            game.apply(theater, CORVA, AcceptPeace { proposal: prop })
                .unwrap();
        }
        45 => {
            // After peace, all three countries join one alliance.
            game.apply(theater, ALDER, ProposeAlliance { target: CORVA })
                .unwrap();
            let prop = game.alliance_proposals[0].id;
            game.apply(theater, CORVA, AcceptAlliance { proposal: prop })
                .unwrap();
        }
        _ => {}
    }
    game.tick(theater);
}

#[test]
fn diplomacy_occupation_and_peace_exchange() {
    use frontier::diplomacy::{CountryId, DiplomaticCampaign, Theater};
    const ALDER: CountryId = CountryId(1);
    const BARROW: CountryId = CountryId(2);
    const CORVA: CountryId = CountryId(3);
    const REDVALE: ProvinceId = ProvinceId(340);

    let theater = Theater::three_valleys().unwrap();
    let mut game = DiplomaticCampaign::new(&theater, SEED, ALDER);
    let label = "diplomacy-v5";
    let dir = Path::new("target/exchange");
    let save_path = dir.join(format!("{label}.json"));
    let trace_path = dir.join(format!("{label}-trace.json"));

    let mut states = vec![game.encode()];
    for _ in 0..HOURS {
        step_diplomacy(&theater, &mut game);
        states.push(game.encode());
    }
    assert!(!game.battles.is_empty());
    assert_eq!(game.owner(REDVALE), ALDER);
    assert_eq!(game.controller(REDVALE), Some(ALDER));
    assert!(game.are_allied(ALDER, BARROW) && game.are_allied(ALDER, CORVA));
    assert_eq!(game.alliances.len(), 1);
    assert!(game.wars.is_empty());

    let (source, save) = match env::var("KESTREL_EXCHANGE") {
        Ok(mode) if mode == "verify" => {
            let (producer, recorded): (String, Vec<String>) =
                serde_json::from_slice(&fs::read(trace_path).unwrap()).unwrap();
            assert_eq!(producer, foreign_os());
            assert_eq!(recorded.len(), states.len());
            for (hour, (local, foreign)) in states.iter().zip(recorded).enumerate() {
                assert_eq!(*local, foreign, "{label} replay differs at H{hour}");
            }
            (foreign_os(), fs::read_to_string(save_path).unwrap())
        }
        Ok(mode) if mode == "export" => {
            fs::create_dir_all(dir).unwrap();
            fs::write(&save_path, &states[SAVE_AT]).unwrap();
            fs::write(trace_path, serde_json::to_vec(&(OS, &states)).unwrap()).unwrap();
            (OS, fs::read_to_string(save_path).unwrap())
        }
        Err(env::VarError::NotPresent) => (OS, states[SAVE_AT].clone()),
        other => panic!("unexpected KESTREL_EXCHANGE mode {other:?}"),
    };
    assert_eq!(save, states[SAVE_AT], "{label} H26 save mismatch");
    let mut saved = DiplomaticCampaign::load(&theater, &save).expect("H26 v5 save rejected");
    // H26 is captured during active occupation: Corva still owns Redvale while Alder occupies it.
    assert_eq!(saved.owner(REDVALE), CORVA);
    assert_eq!(saved.controller(REDVALE), Some(ALDER));
    assert_eq!(saved.wars.len(), 1);
    assert!(saved.country_state(ALDER).unwrap().war_economy);

    let mut resumed = saved.clone();
    for (hour, expected) in states.iter().enumerate().skip(SAVE_AT) {
        if hour > SAVE_AT {
            step_diplomacy(&theater, &mut resumed);
        }
        assert_eq!(
            &resumed.encode(),
            expected,
            "{label} reload differs at H{hour}"
        );
    }
    println!("{source} -> {OS}: {label} replay H0–H72 and reload H26–H72 checked");

    // Tampered legal ownership at H26 must be rejected.
    saved.owners.insert(REDVALE, ALDER);
    assert!(
        DiplomaticCampaign::load(&theater, &saved.encode()).is_none(),
        "accepted edited v5 legal ownership"
    );
}

fn step_maritime(
    theater: &frontier::diplomacy::Theater,
    game: &mut frontier::diplomacy::DiplomaticCampaign,
) {
    use frontier::diplomacy::{
        AirMissionKind, AirZone, CountryId, DiplomacyAction::*, PolicyKind, SeaLaneId,
        TerritoryTerm, UnitId,
    };
    const ALDER: CountryId = CountryId(1);
    const CORVA: CountryId = CountryId(3);
    const RED_SHORE: ProvinceId = ProvinceId(340);
    const LANE_SOUTH: SeaLaneId = SeaLaneId(3);

    match game.hour {
        0 => {
            game.apply(
                theater,
                ALDER,
                Move {
                    unit: UnitId(10),
                    target: RED_SHORE,
                },
            )
            .unwrap();
            game.apply(
                theater,
                ALDER,
                Move {
                    unit: UnitId(11),
                    target: RED_SHORE,
                },
            )
            .unwrap();
        }
        18 => {
            game.apply(
                theater,
                CORVA,
                AssignRaiders {
                    lane: LANE_SOUTH,
                    count: 1,
                },
            )
            .unwrap();
            game.apply(
                theater,
                CORVA,
                AssignAirMission {
                    zone: AirZone::SeaLane(LANE_SOUTH),
                    kind: AirMissionKind::Interdiction,
                    wings: 1,
                },
            )
            .unwrap();
        }
        22 => {
            game.apply(theater, ALDER, EnactPolicy(PolicyKind::RequisitionSupplies))
                .unwrap();
            game.apply(theater, ALDER, BuildConvoys).unwrap();
            game.apply(
                theater,
                ALDER,
                AssignEscorts {
                    lane: LANE_SOUTH,
                    count: 2,
                },
            )
            .unwrap();
            game.apply(
                theater,
                ALDER,
                AssignAirMission {
                    zone: AirZone::SeaLane(LANE_SOUTH),
                    kind: AirMissionKind::AirSuperiority,
                    wings: 1,
                },
            )
            .unwrap();
        }
        24 => {
            game.apply(
                theater,
                CORVA,
                AssignRaiders {
                    lane: LANE_SOUTH,
                    count: 2,
                },
            )
            .unwrap();
            game.apply(
                theater,
                ALDER,
                AssignAirMission {
                    zone: AirZone::Province(RED_SHORE),
                    kind: AirMissionKind::CloseAirSupport,
                    wings: 1,
                },
            )
            .unwrap();
            game.apply(
                theater,
                CORVA,
                Move {
                    unit: UnitId(30),
                    target: RED_SHORE,
                },
            )
            .unwrap();
        }
        32 => {
            if let Some(&war) = game.wars.keys().next() {
                let terms = if game.controller(RED_SHORE) == Some(ALDER) {
                    vec![TerritoryTerm::Transfer {
                        province: RED_SHORE,
                        to: ALDER,
                    }]
                } else {
                    vec![TerritoryTerm::Return(RED_SHORE)]
                };
                game.apply(
                    theater,
                    ALDER,
                    ProposePeace {
                        war,
                        to: CORVA,
                        terms,
                        truce_hours: 12,
                    },
                )
                .unwrap();
                let prop = game.peace_proposals[0].id;
                game.apply(theater, CORVA, AcceptPeace { proposal: prop })
                    .unwrap();
            }
        }
        _ => {}
    }
    game.tick(theater);
}

#[test]
fn maritime_convoy_and_landing_exchange() {
    use frontier::diplomacy::{CountryId, DiplomaticCampaign, Theater};
    const ALDER: CountryId = CountryId(1);
    const CORVA: CountryId = CountryId(3);
    const RED_SHORE: ProvinceId = ProvinceId(340);

    let theater = Theater::skerry_strait().unwrap();
    let mut game = DiplomaticCampaign::new(&theater, SEED, ALDER);
    let label = "maritime-v6";
    let dir = Path::new("target/exchange");
    let save_path = dir.join(format!("{label}.json"));
    let trace_path = dir.join(format!("{label}-trace.json"));

    let mut states = vec![game.encode()];
    for _ in 0..HOURS {
        step_maritime(&theater, &mut game);
        states.push(game.encode());
    }
    assert!(
        !game.battles.is_empty(),
        "maritime trace must include combat"
    );
    assert!(
        game.wars.is_empty(),
        "maritime trace must conclude via peace"
    );

    let (source, save) = match env::var("KESTREL_EXCHANGE") {
        Ok(mode) if mode == "verify" => {
            let (producer, recorded): (String, Vec<String>) =
                serde_json::from_slice(&fs::read(trace_path).unwrap()).unwrap();
            assert_eq!(producer, foreign_os());
            assert_eq!(recorded.len(), states.len());
            for (hour, (local, foreign)) in states.iter().zip(recorded).enumerate() {
                assert_eq!(*local, foreign, "{label} replay differs at H{hour}");
            }
            (foreign_os(), fs::read_to_string(save_path).unwrap())
        }
        Ok(mode) if mode == "export" => {
            fs::create_dir_all(dir).unwrap();
            fs::write(&save_path, &states[SAVE_AT]).unwrap();
            fs::write(trace_path, serde_json::to_vec(&(OS, &states)).unwrap()).unwrap();
            (OS, fs::read_to_string(save_path).unwrap())
        }
        Err(env::VarError::NotPresent) => (OS, states[SAVE_AT].clone()),
        other => panic!("unexpected KESTREL_EXCHANGE mode {other:?}"),
    };
    assert_eq!(save, states[SAVE_AT], "{label} H26 save mismatch");
    let mut saved = DiplomaticCampaign::load(&theater, &save).expect("H26 v6 save rejected");
    assert_eq!(saved.version, 6);
    assert_eq!(saved.owner(RED_SHORE), CORVA);
    let mc = saved.maritime_country(ALDER).unwrap();
    assert!(mc.delivery_lost > 0);
    assert!(mc.convoys_lost > 0);
    assert!(mc.escort_cost_stock > 0);
    assert!(mc.interceptions > 0);

    let mut resumed = saved.clone();
    for (hour, expected) in states.iter().enumerate().skip(SAVE_AT) {
        if hour > SAVE_AT {
            step_maritime(&theater, &mut resumed);
        }
        assert_eq!(
            &resumed.encode(),
            expected,
            "{label} reload differs at H{hour}"
        );
    }
    println!("{source} -> {OS}: {label} replay H0–H72 and reload H26–H72 checked");

    // Tampered maritime convoy or escort accounting at H26 must be rejected.
    saved
        .maritime
        .as_mut()
        .unwrap()
        .countries
        .get_mut(&ALDER)
        .unwrap()
        .escort_cost_stock = 0;
    assert!(
        DiplomaticCampaign::load(&theater, &saved.encode()).is_none(),
        "accepted edited v6 escort cost"
    );
}

fn step_intel(
    theater: &frontier::diplomacy::Theater,
    game: &mut frontier::diplomacy::DiplomaticCampaign,
) {
    use frontier::diplomacy::{CountryId, DiplomacyAction::*, TerritoryTerm, UnitId};
    const ALDER: CountryId = CountryId(1);
    const BARROW: CountryId = CountryId(2);
    const CORVA: CountryId = CountryId(3);
    const SOUTHWALL: ProvinceId = ProvinceId(320);
    const REDVALE: ProvinceId = ProvinceId(340);

    match game.hour {
        0 => {
            game.apply(theater, ALDER, DeclareWar { target: CORVA })
                .unwrap();
            game.apply(
                theater,
                CORVA,
                Move {
                    unit: UnitId(31),
                    target: SOUTHWALL,
                },
            )
            .unwrap();
            game.apply(
                theater,
                ALDER,
                SetCoalitionFocus {
                    target: Some(REDVALE),
                },
            )
            .unwrap();
            game.apply(
                theater,
                ALDER,
                Move {
                    unit: UnitId(10),
                    target: REDVALE,
                },
            )
            .unwrap();
        }
        6 => {
            game.apply(theater, ALDER, ProposeAlliance { target: BARROW })
                .unwrap();
            let prop = game.alliance_proposals[0].id;
            game.apply(theater, BARROW, AcceptAlliance { proposal: prop })
                .unwrap();
            let war = *game.wars.keys().next().unwrap();
            game.apply(theater, BARROW, JoinWar { war }).unwrap();
        }
        24 => {
            game.apply(theater, ALDER, DeployRecon { target: SOUTHWALL })
                .unwrap();
            game.apply(
                theater,
                BARROW,
                Move {
                    unit: UnitId(20),
                    target: SOUTHWALL,
                },
            )
            .unwrap();
        }
        34 => {
            if let Some(&war) = game.wars.keys().next() {
                let terms = if game.controller(REDVALE) == Some(ALDER) {
                    vec![TerritoryTerm::Transfer {
                        province: REDVALE,
                        to: ALDER,
                    }]
                } else {
                    vec![TerritoryTerm::Return(REDVALE)]
                };
                game.apply(
                    theater,
                    ALDER,
                    ProposePeace {
                        war,
                        to: CORVA,
                        terms,
                        truce_hours: 12,
                    },
                )
                .unwrap();
                let prop = game.peace_proposals[0].id;
                game.apply(theater, CORVA, AcceptPeace { proposal: prop })
                    .unwrap();
            }
        }
        _ => {}
    }
    game.tick(theater);
}

#[test]
fn intel_fog_recon_and_coalition_exchange() {
    use frontier::diplomacy::{CountryId, DiplomaticCampaign, Theater};
    const ALDER: CountryId = CountryId(1);
    const BARROW: CountryId = CountryId(2);
    const SOUTHWALL: ProvinceId = ProvinceId(320);

    let theater = Theater::three_valleys().unwrap();
    let mut game = DiplomaticCampaign::new_intel(&theater, SEED, ALDER);
    let label = "intel-v7";
    let dir = Path::new("target/exchange");
    let save_path = dir.join(format!("{label}.json"));
    let trace_path = dir.join(format!("{label}-trace.json"));

    let mut states = vec![game.encode()];
    for _ in 0..HOURS {
        step_intel(&theater, &mut game);
        states.push(game.encode());
    }
    assert!(game.are_allied(ALDER, BARROW));
    assert!(game.wars.is_empty(), "intel trace must settle via peace");

    let (source, save) = match env::var("KESTREL_EXCHANGE") {
        Ok(mode) if mode == "verify" => {
            let (producer, recorded): (String, Vec<String>) =
                serde_json::from_slice(&fs::read(trace_path).unwrap()).unwrap();
            assert_eq!(producer, foreign_os());
            assert_eq!(recorded.len(), states.len());
            for (hour, (local, foreign)) in states.iter().zip(recorded).enumerate() {
                assert_eq!(*local, foreign, "{label} replay differs at H{hour}");
            }
            (foreign_os(), fs::read_to_string(save_path).unwrap())
        }
        Ok(mode) if mode == "export" => {
            fs::create_dir_all(dir).unwrap();
            fs::write(&save_path, &states[SAVE_AT]).unwrap();
            fs::write(trace_path, serde_json::to_vec(&(OS, &states)).unwrap()).unwrap();
            (OS, fs::read_to_string(save_path).unwrap())
        }
        Err(env::VarError::NotPresent) => (OS, states[SAVE_AT].clone()),
        other => panic!("unexpected KESTREL_EXCHANGE mode {other:?}"),
    };
    assert_eq!(save, states[SAVE_AT], "{label} H26 save mismatch");
    let mut saved = DiplomaticCampaign::load(&theater, &save).expect("H26 v7 save rejected");
    assert_eq!(saved.version, 7);
    let ci = saved.intel_country(ALDER).unwrap();
    assert!(ci.coalition_shares > 0);
    assert_eq!(ci.recon_sweeps_run, 1);

    let mut resumed = saved.clone();
    for (hour, expected) in states.iter().enumerate().skip(SAVE_AT) {
        if hour > SAVE_AT {
            step_intel(&theater, &mut resumed);
        }
        assert_eq!(
            &resumed.encode(),
            expected,
            "{label} reload differs at H{hour}"
        );
    }
    println!("{source} -> {OS}: {label} replay H0–H72 and reload H26–H72 checked");

    // Tampered intel coalition focus at H26 must be rejected.
    saved
        .intel
        .as_mut()
        .unwrap()
        .countries
        .get_mut(&ALDER)
        .unwrap()
        .coalition_focus = Some(SOUTHWALL);
    assert!(
        DiplomaticCampaign::load(&theater, &saved.encode()).is_none(),
        "accepted edited v7 coalition focus"
    );
}

fn step_narvik(
    theater: &frontier::diplomacy::Theater,
    game: &mut frontier::diplomacy::DiplomaticCampaign,
) {
    use frontier::diplomacy::{
        AirMissionKind, AirZone, CountryId, DiplomacyAction::*, SeaLaneId, UnitId,
    };
    const NORWAY: CountryId = CountryId(1);
    const BRITAIN: CountryId = CountryId(2);
    const GERMANY: CountryId = CountryId(3);
    const NARVIK: ProvinceId = ProvinceId(300);
    const BJERKVIK: ProvinceId = ProvinceId(310);
    const LANE_TJELDSUND: SeaLaneId = SeaLaneId(2);
    const LANE_APPROACH: SeaLaneId = SeaLaneId(5);

    match game.hour {
        0 => {
            game.apply(
                theater,
                NORWAY,
                SetCoalitionFocus {
                    target: Some(BJERKVIK),
                },
            )
            .unwrap();
            game.apply(theater, NORWAY, DeployRecon { target: NARVIK })
                .unwrap();
            game.apply(
                theater,
                BRITAIN,
                AssignEscorts {
                    lane: LANE_TJELDSUND,
                    count: 2,
                },
            )
            .unwrap();
            game.apply(
                theater,
                BRITAIN,
                AssignAirMission {
                    zone: AirZone::SeaLane(LANE_TJELDSUND),
                    kind: AirMissionKind::Recon,
                    wings: 1,
                },
            )
            .unwrap();
            game.apply(
                theater,
                GERMANY,
                AssignRaiders {
                    lane: LANE_APPROACH,
                    count: 1,
                },
            )
            .unwrap();
        }
        2 => {
            game.apply(
                theater,
                NORWAY,
                Move {
                    unit: UnitId(10),
                    target: BJERKVIK,
                },
            )
            .unwrap();
            game.apply(
                theater,
                BRITAIN,
                Move {
                    unit: UnitId(21),
                    target: BJERKVIK,
                },
            )
            .unwrap();
        }
        16 => {
            game.apply(
                theater,
                BRITAIN,
                AssignAirMission {
                    zone: AirZone::Province(NARVIK),
                    kind: AirMissionKind::CloseAirSupport,
                    wings: 1,
                },
            )
            .unwrap();
        }
        _ => {}
    }
    game.tick(theater);
}

#[test]
fn narvik_1940_historical_exchange() {
    use frontier::diplomacy::{CountryId, DiplomaticCampaign, Theater};
    const NORWAY: CountryId = CountryId(1);
    const BRITAIN: CountryId = CountryId(2);
    const GERMANY: CountryId = CountryId(3);
    const NARVIK: ProvinceId = ProvinceId(300);
    const BJERKVIK: ProvinceId = ProvinceId(310);

    let theater = Theater::narvik_1940().unwrap();
    let mut game = DiplomaticCampaign::new_intel(&theater, SEED, NORWAY);
    let label = "narvik-1940-v7";
    let dir = Path::new("target/exchange");
    let save_path = dir.join(format!("{label}.json"));
    let trace_path = dir.join(format!("{label}-trace.json"));

    let mut states = vec![game.encode()];
    for _ in 0..HOURS {
        step_narvik(&theater, &mut game);
        states.push(game.encode());
    }
    assert!(game.are_allied(NORWAY, BRITAIN));
    assert!(game.at_war(GERMANY, NORWAY));
    assert!(game.at_war(GERMANY, BRITAIN));

    let (source, save) = match env::var("KESTREL_EXCHANGE") {
        Ok(mode) if mode == "verify" => {
            let (producer, recorded): (String, Vec<String>) =
                serde_json::from_slice(&fs::read(trace_path).unwrap()).unwrap();
            assert_eq!(producer, foreign_os());
            assert_eq!(recorded.len(), states.len());
            for (hour, (local, foreign)) in states.iter().zip(recorded).enumerate() {
                assert_eq!(*local, foreign, "{label} replay differs at H{hour}");
            }
            (foreign_os(), fs::read_to_string(save_path).unwrap())
        }
        Ok(mode) if mode == "export" => {
            fs::create_dir_all(dir).unwrap();
            fs::write(&save_path, &states[SAVE_AT]).unwrap();
            fs::write(trace_path, serde_json::to_vec(&(OS, &states)).unwrap()).unwrap();
            (OS, fs::read_to_string(save_path).unwrap())
        }
        Err(env::VarError::NotPresent) => (OS, states[SAVE_AT].clone()),
        other => panic!("unexpected KESTREL_EXCHANGE mode {other:?}"),
    };
    assert_eq!(save, states[SAVE_AT], "{label} H26 save mismatch");
    let mut saved = DiplomaticCampaign::load(&theater, &save).expect("H26 narvik v7 save rejected");
    assert_eq!(saved.version, 7);
    assert!(saved.maritime.is_some() && saved.intel.is_some());
    assert_eq!(
        saved.intel_country(NORWAY).unwrap().coalition_focus,
        Some(BJERKVIK)
    );

    let mut resumed = saved.clone();
    for (hour, expected) in states.iter().enumerate().skip(SAVE_AT) {
        if hour > SAVE_AT {
            step_narvik(&theater, &mut resumed);
        }
        assert_eq!(
            &resumed.encode(),
            expected,
            "{label} reload differs at H{hour}"
        );
    }
    println!("{source} -> {OS}: {label} replay H0–H72 and reload H26–H72 checked");

    // Reject tampered legal ownership and tampered coalition focus.
    saved.owners.insert(BJERKVIK, GERMANY);
    assert!(
        DiplomaticCampaign::load(&theater, &saved.encode()).is_none(),
        "accepted edited Narvik legal owner"
    );
    let mut bad_focus = DiplomaticCampaign::load(&theater, &save).unwrap();
    bad_focus
        .intel
        .as_mut()
        .unwrap()
        .countries
        .get_mut(&NORWAY)
        .unwrap()
        .coalition_focus = Some(NARVIK);
    assert!(
        DiplomaticCampaign::load(&theater, &bad_focus.encode()).is_none(),
        "accepted edited Narvik coalition focus"
    );
}
