use frontier::{
    campaign::Campaign,
    opponent::{Policy, duel, plan},
    world::{
        Country::{Alder, Veyra},
        World,
    },
};

#[test]
fn plans_only_move_idle_living_units_of_the_ordering_country() {
    let world = World::kestrel().unwrap();
    for policy in [Policy::Adaptive, Policy::Fixed] {
        let mut game = Campaign::new(&world, 4, Alder);
        game.units[0].strength = 0;
        let orders = plan(&world, &game, Alder, policy);
        assert_eq!(orders, vec![(1, world.objective())]);
        for (id, dest) in orders {
            game.order(&world, Alder, id, dest).unwrap();
        }
        assert!(plan(&world, &game, Alder, policy).is_empty());
    }
}

#[test]
fn adaptive_coordinates_arrivals_against_a_stronger_garrison() {
    let world = World::kestrel().unwrap();
    let mut game = Campaign::new(&world, 4, Alder);
    game.units[0].at = world.depot();
    game.units[1].at = world.neighbors(world.objective()).unwrap()[0];
    game.units[1].strength = 10;
    for enemy in &mut game.units[2..] {
        enemy.at = world.objective();
    }
    game.control.insert(world.objective(), Some(Veyra));
    let orders = plan(&world, &game, Alder, Policy::Adaptive);
    assert_eq!(orders, vec![(0, world.objective())]);
    assert_eq!(plan(&world, &game, Alder, Policy::Fixed).len(), 2);
    // Without a garrison the same nearby unit should take the town immediately.
    for enemy in &mut game.units[2..] {
        enemy.strength = 0;
    }
    assert_eq!(plan(&world, &game, Alder, Policy::Adaptive).len(), 2);
}

#[test]
fn visible_state_alone_determines_orders() {
    let world = World::kestrel().unwrap();
    let mut game = Campaign::new(&world, 8, Veyra);
    let orders = plan(&world, &game, Alder, Policy::Adaptive);
    game.seed = 123456;
    game.player = Alder;
    game.units.reverse();
    assert_eq!(plan(&world, &game, Alder, Policy::Adaptive), orders);
}

#[test]
fn paired_duels_issue_legal_orders_and_replay() {
    let world = World::kestrel().unwrap();
    for side in [Alder, Veyra] {
        let game = duel(&world, 0, side).unwrap();
        assert_eq!(game.hour, 72);
        assert!(game.changes.iter().all(|changes| *changes > 0));
        assert!(plan(&world, &game, side, Policy::Adaptive).is_empty());
        assert_eq!(Campaign::load(&world, &game.encode()), Some(game));
    }
}

#[test]
fn a_weakened_force_commits_on_its_last_feasible_departure() {
    let world = World::kestrel().unwrap();
    let mut game = Campaign::new(&world, 4, Alder);
    game.units[0].strength = 0;
    game.units[1].strength = 10;
    game.losses[0] = 100;
    for enemy in &mut game.units[2..] {
        enemy.at = world.objective();
    }
    game.control.insert(world.objective(), Some(Veyra));
    let (_, eta) = game.preview(&world, Alder, 1, world.objective()).unwrap();
    game.hour = 72 - eta - 1;
    assert!(plan(&world, &game, Alder, Policy::Adaptive).is_empty());
    game.hour += 1;
    assert_eq!(
        plan(&world, &game, Alder, Policy::Adaptive),
        [(1, world.objective())]
    );
    game.hour += 1;
    assert!(plan(&world, &game, Alder, Policy::Adaptive).is_empty());
}

#[test]
fn preserve_alder_seed_zero_counterexample() {
    // Revisit this losing trace explicitly when changing the policy or scenario.
    let world = World::kestrel().unwrap();
    let game = duel(&world, 0, Alder).unwrap();
    assert_eq!(game.winner(), Some(Veyra));
    assert_eq!(game.losses, [72, 30]);
    assert_eq!(game.shortages, [133, 140]);
    assert_eq!(game.changes, [4, 2]);
}
