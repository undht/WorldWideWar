use frontier::{
    campaign::{Campaign, FrontOrder::*},
    network,
    staff::StaffOrder,
    world::{
        Country::{Alder, Veyra},
        ProvinceId as Id, World,
    },
};

#[test]
fn the_rail_cut_strands_the_lead_until_the_road_is_reopened() {
    let w = World::kestrel().unwrap();
    let mut g = Campaign::operations(&w, 4, Alder);
    g.order(&w, Alder, 0, Id(140)).unwrap();
    g.tick(&w);
    g.order(&w, Alder, 0, w.objective()).unwrap();
    for _ in 1..22 {
        g.tick(&w)
    }
    // The enemy still controls Grey Fell. Neither corridor reaches the town.
    assert_eq!(g.unit(0).unwrap().at, w.objective());
    assert_eq!(g.forecast(&w)[0].received, 0);
    assert!(g.forecast(&w)[0].path.is_empty());
    let losses = g.losses[0];
    let strength = g.unit(0).unwrap().strength;
    for _ in 0..2 {
        g.tick(&w)
    }
    assert_eq!(g.unit(0).unwrap().strength, strength);
    g.tick(&w);
    assert_eq!(g.unit(0).unwrap().strength, strength - 2);
    assert_eq!(g.operations.as_ref().unwrap().isolated[0], 3);
    assert_eq!(g.losses[0] - losses, 2);
    for _ in 25..30 {
        g.tick(&w)
    }
    assert_eq!(g.forecast(&w)[0].received, 5);
    g.tick(&w);
    assert_eq!(g.operations.as_ref().unwrap().isolated[0], 0);
    assert_eq!(Campaign::load(&w, &g.encode()), Some(g));
}

#[test]
fn auto_reserve_opens_a_corridor_and_avoids_repeated_orders() {
    let w = World::kestrel().unwrap();
    let mut g = Campaign::operations(&w, 4, Veyra);
    assert!(g.unit(2).unwrap().supply.path.is_empty());
    g.front_order(&w, Veyra, 2, Id(140), Auto).unwrap();
    let mut replay = Campaign::load(&w, &g.encode()).unwrap();
    for _ in 0..9 {
        g.tick(&w);
        replay.tick(&w);
        assert_eq!(g, replay);
    }
    assert_eq!(g.front(Veyra).unwrap().sent_to, Some(w.objective()));
    assert_eq!(g.control[&w.objective()], Some(Veyra));
    assert_eq!(g.unit(3).unwrap().at, w.objective());
    // Both brigades now share the rainy Orchard Bank link.
    assert_eq!(g.unit(2).unwrap().supply.received, 2);
    assert_eq!(g.operations.as_ref().unwrap().isolated[2], 0);
    assert_eq!(g.changes[1], 1);
}

#[test]
fn hold_and_manual_commit_survive_pause_and_replay() {
    let w = World::kestrel().unwrap();
    let mut g = Campaign::operations(&w, 4, Alder);
    let goal = Id(140);
    g.staff_order(Alder, StaffOrder::Group(true)).unwrap();
    g.order(&w, Alder, 1, Id(230)).unwrap();
    g.front_order(&w, Alder, 0, goal, Hold).unwrap();
    assert!(!g.grouped(Alder));
    assert!(g.unit(1).unwrap().path.is_empty());
    for _ in 0..4 {
        g.tick(&w)
    }
    assert_eq!(g.unit(1).unwrap().at, Id(220));
    assert_eq!(g.front(Alder).unwrap().sent_to, None);
    g.front_order(&w, Alder, 0, goal, Commit).unwrap();
    assert!(g.front_order(&w, Alder, 0, goal, Commit).is_err());
    assert_eq!(g.unit(1).unwrap().path.last(), Some(&goal));
    assert_eq!(Campaign::load(&w, &g.encode()).unwrap(), g);
    g.front_order(&w, Alder, 0, goal, Stop).unwrap();
    assert!(g.front(Alder).is_none());
    assert!(g.grouped(Alder));
    assert!(g.units[..2].iter().all(|u| u.path.is_empty()));
    assert_eq!(Campaign::load(&w, &g.encode()), Some(g));
}

#[test]
fn rejected_plans_are_atomic_and_ordinary_orders_override_plans() {
    let w = World::kestrel().unwrap();
    let mut g = Campaign::operations(&w, 4, Alder);
    let goal = w.objective();
    let initial = g.clone();
    for (id, to) in [(2, goal), (999, goal), (0, Id(999))] {
        assert!(g.front_order(&w, Alder, id, to, Auto).is_err());
        assert_eq!(g, initial);
    }
    g.front_order(&w, Alder, 0, goal, Auto).unwrap();
    g.order(&w, Alder, 1, Id(230)).unwrap();
    assert!(g.front(Alder).is_none());
    assert_eq!(Campaign::load(&w, &g.encode()).unwrap(), g);
    for _ in 0..71 {
        g.tick(&w)
    }
    let prior = g.clone();
    assert!(g.front_order(&w, Alder, 0, goal, Auto).is_err());
    assert_eq!(g, prior);
    let mut old = Campaign::strategy(&w, 4, Alder);
    assert!(old.front_order(&w, Alder, 0, goal, Auto).is_err());
    assert_eq!(old.forecast(&w)[2].received, network::DEMAND);
    assert_eq!(Campaign::load(&w, &old.encode()), Some(old));
}

#[test]
fn ordinary_capacity_shortages_do_not_cause_encirclement() {
    let w = World::kestrel().unwrap();
    let mut g = Campaign::operations(&w, 4, Veyra);
    g.stock[0] = 0;
    for _ in 0..8 {
        g.tick(&w)
    }
    assert_eq!(g.operations.unwrap().isolated[..2], [0, 0]);
    assert_eq!(g.losses[0], 0);
}

#[test]
fn isolated_defenders_cannot_retreat_through_a_cut() {
    let w = World::kestrel().unwrap();
    let mut game = Campaign::operations(&w, 4, Alder);
    game.order(&w, Alder, 0, Id(140)).unwrap();
    game.tick(&w);
    assert_eq!(game.battles[0].control, Some(Alder));
    assert!(game.battles[0].retreats.is_empty());
    assert_eq!(game.unit(2).unwrap().strength, 0);
    assert_eq!(Campaign::load(&w, &game.encode()), Some(game));
}

#[test]
fn automatic_reserve_reinforces_on_halt_and_cannot_be_forged_in_save() {
    let w = World::kestrel().unwrap();
    let mut game = Campaign::operations(&w, 4, Alder);
    game.front_order(&w, Alder, 0, w.objective(), Auto).unwrap();
    game.tick(&w);
    assert_eq!(game.front(Alder).unwrap().sent_to, None);
    assert!(game.unit(0).unwrap().path.is_empty());
    game.tick(&w);
    assert_eq!(game.front(Alder).unwrap().sent_to, Some(w.objective()));
    assert_eq!(game.unit(1).unwrap().path.last(), Some(&w.objective()));
    assert_eq!(Campaign::load(&w, &game.encode()), Some(game.clone()));
    game.operations.as_mut().unwrap().fronts[0]
        .as_mut()
        .unwrap()
        .sent_to = Some(Id(110));
    assert!(Campaign::load(&w, &game.encode()).is_none());
}
