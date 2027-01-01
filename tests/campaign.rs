use frontier::{
    campaign::Campaign,
    world::{Country::*, ProvinceId as P, World},
};
#[test]
fn legal_orders_preview_progress_and_cancel() {
    let w = World::kestrel().unwrap();
    let mut g = Campaign::new(&w, 2, Alder);
    let initial = g.clone();
    assert!(g.order(&w, Alder, 2, P(120)).is_err());
    assert!(g.order(&w, Alder, 1, P(555)).is_err());
    assert!(g.cancel(Veyra, 0).is_err());
    assert_eq!(g, initial);
    let (path, time) = g.preview(&w, Alder, 1, P(210)).unwrap();
    assert_eq!(path, vec![P(220), P(210)]);
    assert_eq!(time, 2);
    g.order(&w, Alder, 1, P(210)).unwrap();
    g.tick(&w);
    assert_eq!(g.preview(&w, Alder, 1, P(210)).unwrap().1, 1);
    let midway = Campaign::load(&w, &g.encode()).unwrap();
    g.cancel(Alder, 1).unwrap();
    g.tick(&w);
    assert_eq!(g.units[1].at, P(220));
    assert_eq!(g.units[1].remaining, 0);
    let mut march = midway;
    march.tick(&w);
    assert_eq!(march.units[1].at, P(210));
    assert_eq!(march.hour, time);
    assert!(march.units[1].path.is_empty());
    assert_eq!(Campaign::load(&w, &g.encode()), Some(g));
}
#[test]
fn reopening_and_closure_change_a_march() {
    let w = World::kestrel().unwrap();
    let mut g = Campaign::new(&w, 6, Alder);
    for _ in 0..21 {
        g.tick(&w)
    }
    g.order(&w, Alder, 0, P(120)).unwrap();
    g.order(&w, Veyra, 2, P(120)).unwrap();
    g.tick(&w);
    assert_eq!(g.units[2].at, P(130));
    assert!(g.preview(&w, Veyra, 2, P(140)).unwrap().1 > 1);
    // An order queued before the cut and reaching the blocked edge at H22 halts.
    let mut f = Campaign::new(&w, 2, Alder);
    f.units[0].at = P(120);
    f.hour = 21;
    f.order(&w, Alder, 0, P(150)).unwrap();
    f.tick(&w);
    f.tick(&w);
    assert!(f.units[0].path.is_empty());
    assert_eq!(f.units[0].at, P(130));
    assert!(f.messages.last().unwrap().contains("halted"));
    assert!(g.forecast(&w)[2].extra_hours > 0);
    for _ in 23..30 {
        f.tick(&w)
    }
    assert_eq!(f.preview(&w, Alder, 0, P(140)).unwrap().1, 1);
}
#[test]
fn simultaneous_arrivals_and_retreat_are_order_independent() {
    let w = World::kestrel().unwrap();
    let mut g = Campaign::new(&w, 5, Alder);
    g.units[0].at = P(150);
    g.units[2].at = P(250);
    g.units[0].strength = 100;
    g.units[2].strength = 55;
    for (i, c) in [(0, Alder), (2, Veyra)] {
        g.order(&w, c, i, w.objective()).unwrap()
    }
    let mut reversed = g.clone();
    reversed.units.reverse();
    g.tick(&w);
    reversed.tick(&w);
    assert_eq!(g, reversed);
    assert_eq!(g.winner(), Some(Alder));
    let fight = &g.battles[0];
    assert_eq!(fight.control, g.winner());
    assert_eq!(fight.retreats, [(2, P(250))]);
    assert_eq!(fight.losses, g.losses);
    assert_eq!(fight.power, [25, 21]);
    assert_eq!(g.units[2].at, P(250));
    assert!(g.units[2].path.is_empty());
}
#[test]
fn tie_is_contested_and_no_one_fights_after_the_deadline() {
    let w = World::kestrel().unwrap();
    let mut g = Campaign::new(&w, 4, Veyra);
    g.hour = 71;
    for i in [0, 2] {
        g.units[i].at = P(300);
        g.units[i].strength = 100;
    }
    g.tick(&w);
    assert_eq!(g.winner(), None);
    assert_eq!(g.battles.len(), 1);
    assert!(g.battles[0].retreats.is_empty());
    let finished = g.clone();
    g.tick(&w);
    assert!(g.order(&w, Alder, 0, P(150)).is_err());
    assert_eq!(g, finished);
}
#[test]
fn both_sides_roundtrip_and_restart() {
    let w = World::kestrel().unwrap();
    for player in [Veyra, Alder] {
        let mut g = Campaign::new(&w, 4, player);
        let id = g.units.iter().find(|u| u.side == player).unwrap().id;
        g.order(&w, player, id, w.objective()).unwrap();
        for _ in 0..72 {
            g.tick(&w)
        }
        assert_eq!(g.player, player);
        assert_eq!(Campaign::load(&w, &g.encode()), Some(g.clone()));
        g.stock[0] += 1;
        assert!(Campaign::load(&w, &g.encode()).is_none());
        let next = Campaign::new(&w, g.seed, g.player);
        assert_eq!(next.player, player);
        assert_eq!(next.hour, 0);
        assert_eq!(next.stock, [660; 2]);
    }
}
