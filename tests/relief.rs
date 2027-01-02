use frontier::{
    campaign::Campaign,
    opponent::{Policy, manage, plan},
    world::{
        Country::{Alder, Veyra},
        ProvinceId, World,
    },
};

const JUNCTION: ProvinceId = ProvinceId(130);
const STONECUT: ProvinceId = ProvinceId(140);

fn cut(world: &World, seed: u32) -> Campaign {
    let mut game = Campaign::operations(world, seed, Veyra);
    // Opposing brigades pass one another on the rail link. At the end
    // of H1 Veyra holds the junction behind Alder's 1st Rifles.
    game.order(world, Alder, 0, STONECUT).unwrap();
    game.order(world, Veyra, 2, JUNCTION).unwrap();
    game.tick(world);
    assert_eq!(game.control[&JUNCTION], Some(Veyra));
    assert_eq!(game.control[&STONECUT], Some(Alder));
    game
}

#[test]
fn the_guard_turns_to_reopen_the_junction() {
    let world = World::kestrel().unwrap();
    let game = cut(&world, 4);
    assert_eq!(
        plan(&world, &game, Alder, Policy::Adaptive),
        [(1, JUNCTION)]
    );
    assert_eq!(
        plan(&world, &game, Alder, Policy::Fixed),
        [(0, world.objective()), (1, world.objective())]
    );
}

fn run(
    game: &mut Campaign,
    world: &World,
    policy: Policy,
    until: u32,
) -> Vec<(u32, usize, ProvinceId)> {
    let mut trace = Vec::new();
    while game.hour < until {
        manage(game, Alder);
        for (id, target) in plan(world, game, Alder, policy) {
            trace.push((game.hour, id, target));
            game.order(world, Alder, id, target).unwrap();
        }
        game.tick(world);
    }
    trace
}

#[test]
fn the_guard_reconnects_the_rifles_and_replay_preserves_the_response() {
    let world = World::kestrel().unwrap();
    let mut game = cut(&world, 4);
    let mut fixed = game.clone();
    assert!(game.forecast(&world)[0].path.is_empty());

    assert_eq!(
        run(&mut game, &world, Policy::Adaptive, 4),
        [(1, 1, JUNCTION)]
    );
    let mut restored = Campaign::load(&world, &game.encode()).unwrap();
    for state in [&mut game, &mut restored] {
        assert!(run(state, &world, Policy::Adaptive, 8).is_empty());
        assert_eq!(state.control[&JUNCTION], Some(Alder));
        assert_eq!(state.unit(0).unwrap().at, STONECUT);
        // Supplies for the H8 fight were allocated before the victory.
        // On the next shift rain limits the shared trunk to nine units.
        assert_eq!(state.forecast(&world)[0].received, 4);
        assert_eq!(state.changes[0], 2); // Original advance and one relief order.
    }
    assert_eq!(game, restored);
    let orders = run(&mut fixed, &world, Policy::Fixed, 8);
    assert_eq!(orders.len(), 3);
    assert_eq!((game.losses[0], fixed.losses[0]), (16, 31));
    assert_eq!(fixed.control[&JUNCTION], Some(Veyra));
    assert!(fixed.forecast(&world)[0].path.is_empty());

    run(&mut game, &world, Policy::Adaptive, 9);
    run(&mut fixed, &world, Policy::Fixed, 9);
    // The advance resumes through Reed Junction. Both brigades now
    // share the rain-limited six-unit link into Stonecut.
    assert_eq!(game.unit(0).unwrap().supply.received, 3);
    assert_eq!(fixed.unit(0).unwrap().supply.received, 0);
}

#[test]
fn the_town_is_already_the_missing_link_at_the_veyra_start() {
    let world = World::kestrel().unwrap();
    let mut game = Campaign::operations(&world, 4, Alder);
    let town = world.objective();
    assert!(game.forecast(&world)[2].path.is_empty());
    assert_eq!(
        plan(&world, &game, Veyra, Policy::Adaptive),
        [(2, town), (3, town)]
    );
    for _ in 0..6 {
        manage(&mut game, Veyra);
        for (id, to) in plan(&world, &game, Veyra, Policy::Adaptive) {
            game.order(&world, Veyra, id, to).unwrap();
        }
        game.tick(&world);
    }
    assert_eq!(game.changes[1], 2);
    assert_eq!(game.winner(), Some(Veyra));
    assert!(
        game.units[2..]
            .iter()
            .all(|u| u.at == town && u.supply.received > 0)
    );
}

#[test]
fn an_existing_push_changes_course_only_once_after_the_commitment_window() {
    let world = World::kestrel().unwrap();
    let mut game = Campaign::operations(&world, 4, Veyra);
    game.order(&world, Alder, 0, STONECUT).unwrap();
    game.order(&world, Alder, 1, world.objective()).unwrap();
    game.order(&world, Veyra, 2, JUNCTION).unwrap();
    game.tick(&world);
    let trace = run(&mut game, &world, Policy::Adaptive, 13);
    assert_eq!(trace, [(4, 1, JUNCTION)]);
    assert_eq!(game.control[&JUNCTION], Some(Alder));
}

#[test]
fn the_rail_closure_is_a_cut_but_bad_weather_alone_is_not() {
    let world = World::kestrel().unwrap();
    let mut game = Campaign::operations(&world, 4, Veyra);
    game.order(&world, Alder, 0, STONECUT).unwrap();
    for _ in 0..12 {
        game.tick(&world);
    }
    assert_eq!(game.forecast(&world)[0].received, 4);
    assert!(
        plan(&world, &game, Alder, Policy::Adaptive)
            .iter()
            .all(|(_, p)| *p == world.objective())
    );
    for _ in 12..22 {
        game.tick(&world);
    }
    assert!(game.forecast(&world)[0].path.is_empty());
    let relief = plan(&world, &game, Alder, Policy::Adaptive);
    assert_eq!(relief, [(1, ProvinceId(240))]);
    // The AI must rely on the visible cut, even with units stored out of order.
    game.units.reverse();
    game.seed = 123456;
    assert_eq!(plan(&world, &game, Alder, Policy::Adaptive), relief);
}

#[test]
fn the_same_cut_across_weather_and_strength_rolls() {
    let w = World::kestrel().unwrap();
    let mut restored = [0; 2];
    let mut changes = [0; 2];
    let mut losses = [0; 2];
    for seed in 0..24 {
        let start = cut(&w, seed);
        for (i, strategy) in [Policy::Adaptive, Policy::Fixed].into_iter().enumerate() {
            let mut g = start.clone();
            let trace = run(&mut g, &w, strategy, 8);
            if strategy == Policy::Adaptive {
                assert_eq!(trace, [(1, 1, JUNCTION)], "extra dispatch at seed {seed}");
            }
            changes[i] += trace.len();
            losses[i] += g.losses[0];
            restored[i] += usize::from(g.forecast(&w)[0].received > 0);
        }
    }
    println!(
        "H8 across 24 seeds [Adaptive, Fixed] reconnected {restored:?}, orders {changes:?}, losses {losses:?}"
    );
    assert_eq!(restored[0], 24);
    assert!(restored[0] > restored[1]);
}
