use frontier::{
    campaign::Campaign,
    staff::{Doctrine, Kit, Staff, StaffOrder, Technology},
    world::{
        Country::{Alder, Veyra},
        ProvinceId, World,
    },
};

#[test]
fn research_requires_time_and_excludes_the_other_project() {
    let mut staff = Staff::default();
    let attack = staff.bonus(0, false);
    let hold = staff.bonus(0, true);
    staff
        .apply(StaffOrder::Research(Technology::Works))
        .unwrap();
    for _ in 0..7 {
        staff.tick();
        assert_eq!(staff.bonus(0, true), hold);
    }
    let before = staff;
    assert!(
        staff
            .apply(StaffOrder::Research(Technology::Radios))
            .is_err()
    );
    assert_eq!(staff, before);
    staff.tick();
    assert_eq!(staff.bonus(0, true), hold + 4);
    assert_eq!(staff.bonus(0, false), attack);
    assert!(
        staff
            .apply(StaffOrder::Research(Technology::Radios))
            .is_err()
    );
    let finished = staff;
    staff.tick();
    assert_eq!(staff, finished);
}

#[test]
fn doctrine_is_shared_but_design_is_local_and_grouping_only_changes_orders() {
    let mut staff = Staff::default();
    staff
        .apply(StaffOrder::Doctrine(Doctrine::Maneuver))
        .unwrap();
    staff.apply(StaffOrder::Design(1, Kit::Sappers)).unwrap();
    staff.apply(StaffOrder::Group(true)).unwrap();
    assert!(staff.grouped);
    assert_eq!((staff.bonus(0, false), staff.bonus(0, true)), (3, 1));
    assert_eq!((staff.bonus(1, false), staff.bonus(1, true)), (2, 2));
    let before = staff;
    assert!(staff.apply(StaffOrder::Design(2, Kit::Assault)).is_err());
    assert_eq!(staff, before);
}

#[test]
fn completed_radios_turn_a_replayed_defeat_into_a_capture() {
    let world = World::kestrel().unwrap();
    let mut control = Campaign::strategy(&world, 5, Alder);
    let mut upgraded = control.clone();
    upgraded
        .staff_order(Alder, StaffOrder::Research(Technology::Radios))
        .unwrap();

    // Save halfway through research, then play both campaigns to the same battle.
    for _ in 0..3 {
        control.tick(&world);
        upgraded.tick(&world);
    }
    upgraded = Campaign::load(&world, &upgraded.encode()).unwrap();
    for game in [&mut control, &mut upgraded] {
        for _ in 3..6 {
            game.tick(&world);
        }
        game.order(&world, Alder, 0, ProvinceId(140)).unwrap();
        game.tick(&world);
    }
    let without = &control.battles[0];
    let with = &upgraded.battles[0];
    assert_eq!(with.site, ProvinceId(140));
    assert_eq!(with.hour, 7);
    assert_eq!(without.supplied, with.supplied);
    assert_eq!(without.bonuses, [2, 2]);
    assert_eq!(with.bonuses, [5, 2]);
    assert_eq!(with.power, [without.power[0] + 3, without.power[1]]);
    assert_eq!(without.control, Some(Veyra));
    assert_eq!(with.control, Some(Alder));
    let save = upgraded.encode();
    assert_eq!(Campaign::load(&world, &save), Some(upgraded));
    let mut tampered: serde_json::Value = serde_json::from_str(&save).unwrap();
    tampered["strategy"]["staff"][0]["progress"] = 5.into();
    assert!(Campaign::load(&world, &tampered.to_string()).is_none());
}

#[test]
fn command_group_reloads_moves_and_cancels_only_its_own_marches() {
    let world = World::kestrel().unwrap();
    let mut game = Campaign::strategy(&world, 5, Veyra);
    let town = world.objective();
    assert!(game.group_order(&world, Veyra, town).is_err());
    game.staff_order(Veyra, StaffOrder::Group(true)).unwrap();
    game.order(&world, Alder, 0, town).unwrap();
    assert_eq!(
        game.group_plan(&world, Veyra, town).unwrap().arrivals,
        [(2, 2), (3, 3)]
    );
    game.group_order(&world, Veyra, town).unwrap();
    game.tick(&world);
    let mut restored = Campaign::load(&world, &game.encode()).unwrap();
    assert_eq!(restored, game);
    for id in [2, 3] {
        assert_eq!(restored.unit(id).unwrap().path.last(), Some(&town));
    }
    restored.cancel_group(Veyra).unwrap();
    assert!(restored.cancel_group(Veyra).is_err());
    assert_eq!(restored.unit(0).unwrap().path.last(), Some(&town));
    for id in [2, 3] {
        assert!(restored.unit(id).unwrap().path.is_empty());
    }
    restored
        .staff_order(Veyra, StaffOrder::Group(false))
        .unwrap();
    assert!(!restored.grouped(Veyra));
    assert_eq!(Campaign::load(&world, &restored.encode()), Some(restored));
}

#[test]
fn a_blocked_group_move_and_a_partial_deadline_miss_leave_no_orders() {
    let mut scenario: serde_json::Value =
        serde_json::from_str(include_str!("../scenarios/kestrel.json")).unwrap();
    scenario["links"]
        .as_array_mut()
        .unwrap()
        .retain(|edge| *edge != serde_json::json!([250, 300]));
    let world = World::from_json(&scenario.to_string()).unwrap();
    let mut game = Campaign::strategy(&world, 5, Alder);
    game.staff_order(Alder, StaffOrder::Group(true)).unwrap();
    for _ in 0..22 {
        game.tick(&world);
    }
    let before = game.clone();
    assert!(game.group_order(&world, Alder, world.objective()).is_err());
    assert_eq!(game, before);
    for _ in 22..70 {
        game.tick(&world);
    }
    let destination = ProvinceId(140);
    assert_eq!(game.preview(&world, Alder, 0, destination).unwrap().1, 1);
    assert!(game.preview(&world, Alder, 1, destination).unwrap().1 > 2);
    let before = game.clone();
    assert!(game.group_order(&world, Alder, destination).is_err());
    assert_eq!(game, before);
}

#[test]
fn legacy_and_completed_campaigns_reject_staff_changes() {
    let world = World::kestrel().unwrap();
    let mut legacy = Campaign::new(&world, 5, Alder);
    let link = StaffOrder::Group(true);
    assert!(legacy.staff_order(Alder, link).is_err());
    assert_eq!(Campaign::load(&world, &legacy.encode()), Some(legacy));
    let mut completed = Campaign::strategy(&world, 5, Alder);
    for _ in 0..frontier::campaign::END {
        completed.tick(&world);
    }
    assert!(completed.staff_order(Alder, link).is_err());
    assert!(!completed.grouped(Alder));
}

#[test]
fn linked_brigades_can_switch_to_reopened_rail_without_changing_their_destination() {
    let world = World::kestrel().unwrap();
    let mut game = Campaign::strategy(&world, 4, Alder);
    let town = world.objective();
    game.staff_order(Alder, StaffOrder::Group(true)).unwrap();
    for _ in 0..29 {
        game.tick(&world);
    }
    game.group_order(&world, Alder, town).unwrap();
    assert!(game.group_plan(&world, Alder, town).unwrap().assigned);
    game.tick(&world);
    let preview = game.group_plan(&world, Alder, town).unwrap();
    assert!(!preview.assigned);
    assert_eq!(preview.arrivals[0], (0, 4));
    let before = game.unit(0).unwrap().path.clone();
    game.group_order(&world, Alder, town).unwrap();
    assert_ne!(before, game.unit(0).unwrap().path);
    assert!(game.group_plan(&world, Alder, town).unwrap().assigned);
    assert_eq!(Campaign::load(&world, &game.encode()), Some(game));
}
