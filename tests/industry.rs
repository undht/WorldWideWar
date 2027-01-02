use frontier::{
    campaign::{Campaign, Formation},
    industry::{Industry, IndustryOrder, Product, Shortage},
    world::{
        Country::{Alder, Veyra},
        ProvinceId, World,
    },
};
use std::collections::BTreeMap;

fn wounded(world: &World) -> Vec<Formation> {
    let mut units = Campaign::new(world, 4, Alder).units;
    for unit in &mut units {
        unit.strength = 80;
        unit.supply.received = 5;
    }
    units
}

#[test]
fn factories_and_supplies_restore_only_living_friendly_formations() {
    let w = World::kestrel().unwrap();
    let mut line = Industry::default();
    let mut units = wounded(&w);
    let control = Campaign::new(&w, 4, Alder).control;
    units[0].strength = 99;
    units[1].strength = 0;
    line.tick(Alder, &mut units, &control, &w);
    assert_eq!(
        units.iter().map(|u| u.strength).collect::<Vec<_>>(),
        [100, 0, 80, 80]
    );
    assert_eq!(
        (line.rifles, line.kits, line.manpower),
        (1, 1, line.last.recruits - 1)
    );
    assert_eq!(line.steel + 4, line.last.steel);
    assert_eq!(line.cloth + 2, line.last.cloth);
    line.tick(Alder, &mut units, &control, &w);
    assert_eq!(line.total_replaced, 1);
    assert_eq!(units[0].strength, 100);
}

#[test]
fn missing_kit_queue_blocks_replacements_and_reallocation_fixes_it() {
    let w = World::kestrel().unwrap();
    let control = Campaign::new(&w, 4, Alder).control;
    let mut units = wounded(&w);
    let mut line = Industry::default();
    line.apply(IndustryOrder::AllocateRifles(4)).unwrap();
    line.tick(Alder, &mut units, &control, &w);
    assert_eq!(line.last.shortage, Some(Shortage::Unstaffed(Product::Kits)));
    assert_eq!(line.last.replaced, 0);
    assert_eq!(line.rifles, 4);
    assert_eq!(units[0].strength, 80);
    line.apply(IndustryOrder::AllocateRifles(2)).unwrap();
    line.tick(Alder, &mut units, &control, &w);
    assert_eq!(line.last.shortage, None);
    assert_eq!(line.last.replaced, 2);
    assert_eq!(units[0].strength, 81);
    assert_eq!((line.rifles, line.kits), (4, 0));
}

#[test]
fn lost_control_and_priority_decide_which_queue_runs_short() {
    let w = World::kestrel().unwrap();
    let mut control = Campaign::new(&w, 4, Alder).control;
    control.insert(ProvinceId(100), Some(Veyra));
    let mut units = wounded(&w);
    let mut line = Industry::default();
    line.tick(Alder, &mut units, &control, &w);
    assert_eq!(line.last.steel, 3);
    assert_eq!(line.last.shortage, Some(Shortage::Steel(Product::Kits)));
    assert_eq!((line.rifles, line.kits), (1, 0));
    assert_eq!(line.last.replaced, 1);
    assert_eq!(units[0].strength, 81);
    line.apply(IndustryOrder::Prioritize(Product::Kits))
        .unwrap();
    line.tick(Alder, &mut units, &control, &w);
    assert_eq!((line.rifles, line.kits), (0, 0));
    assert_eq!(line.last.replaced, 2);
    assert_eq!(line.last.shortage, None);
}

#[test]
fn shortages_preserve_stock_and_are_distinct_from_supply_failures() {
    let w = World::kestrel().unwrap();
    let mut line = Industry::default();
    let mut units = wounded(&w);
    line.tick(Alder, &mut units, &BTreeMap::new(), &w);
    assert_eq!(line.last.replaced, 0);
    assert_eq!(line.last.shortage, Some(Shortage::Manpower));
    let control = Campaign::new(&w, 4, Alder).control;
    units[1].supply.received = 4;
    line.tick(Alder, &mut units, &control, &w);
    assert_eq!(line.last.shortage, Some(Shortage::Supply));
    assert_eq!(line.last.replaced, 1);
    assert_eq!(units[1].strength, 80);
    assert_eq!(line.kits, 1);
}

#[test]
fn bad_order_is_atomic_and_industry_round_trips() {
    let mut line = Industry::default();
    assert!(line.apply(IndustryOrder::AllocateRifles(5)).is_err());
    assert_eq!(line, Industry::default());
    line.apply(IndustryOrder::AllocateRifles(1)).unwrap();
    line.apply(IndustryOrder::Prioritize(Product::Kits))
        .unwrap();
    let save = serde_json::to_string(&line).unwrap();
    assert_eq!(serde_json::from_str::<Industry>(&save).unwrap(), line);
}

#[test]
fn hourly_orders_survive_campaign_reload_and_reject_added_equipment() {
    let w = World::kestrel().unwrap();
    let mut game = Campaign::strategy(&w, 4, Alder);
    let initial = game.units[0].strength;
    game.industry_order(Alder, IndustryOrder::AllocateRifles(4))
        .unwrap();
    game.tick(&w);
    assert_eq!(game.units[0].strength, initial);
    assert_eq!(
        game.strategy.as_ref().unwrap().industry[0].last.shortage,
        Some(Shortage::Unstaffed(Product::Kits))
    );
    game.industry_order(Alder, IndustryOrder::AllocateRifles(2))
        .unwrap();
    game.industry_order(Alder, IndustryOrder::Prioritize(Product::Kits))
        .unwrap();
    let mut loaded = Campaign::load(&w, &game.encode()).expect("orders at H1 must survive a save");
    assert_eq!(game, loaded);
    game.tick(&w);
    loaded.tick(&w);
    assert_eq!(game, loaded);
    assert_eq!(game.units[0].strength, initial + 1);
    loaded.strategy.as_mut().unwrap().industry[0].kits += 1;
    assert!(Campaign::load(&w, &loaded.encode()).is_none());
}

#[test]
fn weakest_first_and_cloth_limit_are_visible() {
    let w = World::kestrel().unwrap();
    let mut units = wounded(&w);
    units[1].strength = 40;
    let control = Campaign::new(&w, 4, Alder).control;
    let mut line = Industry::default();
    line.apply(IndustryOrder::AllocateRifles(3)).unwrap();
    line.tick(Alder, &mut units, &control, &w);
    assert_eq!(units[0].strength, 80);
    assert_eq!(units[1].strength, 41);
    assert_eq!(line.last.shortage, Some(Shortage::Capacity(Product::Kits)));

    // Two hills generate two steel but no cloth. Kits cannot consume steel
    // without cloth, even if they have first priority.
    let mut line = Industry::default();
    line.apply(IndustryOrder::Prioritize(Product::Kits))
        .unwrap();
    let hills = BTreeMap::from([
        (ProvinceId(140), Some(Alder)),
        (ProvinceId(240), Some(Alder)),
    ]);
    line.tick(Alder, &mut units, &hills, &w);
    assert_eq!((line.rifles, line.kits), (2, 0));
    assert_eq!(line.last.shortage, Some(Shortage::Cloth));
}
