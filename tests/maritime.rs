//! Step 19 regression tests: air missions, naval routes, convoys, interdiction,
//! escort cost & mitigation, amphibious landings with interrupted supply routes,
//! AI maritime orders, and v6 replay/tamper integrity.
use frontier::diplomacy::{
    AirMissionKind, AirZone, CountryId, DiplomacyAction::*, DiplomaticCampaign, SeaLaneId, Theater,
    UnitId, ai,
};
use frontier::world::ProvinceId;

const ALDER: CountryId = CountryId(1);
const BARROW: CountryId = CountryId(2);
const CORVA: CountryId = CountryId(3);

const WREN_DEPOT: ProvinceId = ProvinceId(100);
const NORTH_QUAY: ProvinceId = ProvinceId(110);
const WEST_HARBOR: ProvinceId = ProvinceId(120);
const SKERRY_PORT: ProvinceId = ProvinceId(320);
const RED_SHORE: ProvinceId = ProvinceId(340);

const LANE_NORTH: SeaLaneId = SeaLaneId(1);
const LANE_CENTRAL: SeaLaneId = SeaLaneId(2);
const LANE_SOUTH: SeaLaneId = SeaLaneId(3);

const A1: UnitId = UnitId(10);
const A2: UnitId = UnitId(11);
const C1: UnitId = UnitId(30);

/// Land Alder's A1 and A2 on Red Shore (340) across Southern Passage (Lane 3)
/// so both draw supply across the same sea lane (demand = 10, base cap = 8).
fn establish_beachhead(theater: &Theater) -> DiplomaticCampaign {
    let mut game = DiplomaticCampaign::new(theater, 4, ALDER);
    assert_eq!(game.version, 6);
    assert!(game.maritime.is_some());
    assert!(
        game.at_war(ALDER, CORVA),
        "Skerry Strait starts with Alder and Corva at war"
    );
    assert!(!game.at_war(ALDER, BARROW));

    // Order A1 (at West Harbor 120) and A2 (at North Quay 110 -> West Harbor -> Red Shore)
    // across Southern Passage (Lane 3) to undefended beachhead Red Shore (340).
    game.apply(
        theater,
        ALDER,
        Move {
            unit: A1,
            target: RED_SHORE,
        },
    )
    .expect("A1 can launch amphibious landing across Lane 3");
    game.apply(
        theater,
        ALDER,
        Move {
            unit: A2,
            target: RED_SHORE,
        },
    )
    .expect("A2 can cross to Red Shore");

    for _ in 0..5 {
        game.tick(theater);
    }
    assert_eq!(game.unit(A1).unwrap().at, RED_SHORE);
    assert_eq!(game.unit(A2).unwrap().at, RED_SHORE);
    assert_eq!(game.owner(RED_SHORE), CORVA);
    assert_eq!(game.controller(RED_SHORE), Some(ALDER));
    game
}

#[test]
fn identical_route_comparison_normal_interdiction_and_escort() {
    let theater = Theater::skerry_strait().expect("valid Skerry Strait maritime scenario");
    // Use seed 4 where H0..H5 are Clear weather (H6..H11 Rain, H12..H17 Storm, H18..H23 Clear).
    // Establish beachhead by H5, then run 4 Clear/Rain hours comparing identical routes!
    // Even cleaner: run from H18..H22 (4 consecutive Clear hours, weather=Clear for all 4!)
    // so weather is 100% identical and constant across all three runs.
    let mut base = establish_beachhead(&theater);
    while base.hour < 18 {
        base.tick(&theater);
    }
    assert_eq!(base.hour, 18);

    // 1. NORMAL: no raiders, no air interdiction, no escorts.
    let mut normal = base.clone();
    let mut normal_delivered = 0u32;
    for _ in 0..4 {
        normal.tick(&theater);
        normal_delivered +=
            normal.unit(A1).unwrap().supply.received + normal.unit(A2).unwrap().supply.received;
    }
    let normal_m = normal.maritime.as_ref().unwrap();
    let normal_alder = &normal_m.countries[&ALDER];
    assert_eq!(normal_alder.escort_cost_stock, 0);
    assert_eq!(normal_alder.convoys_lost, 0);
    assert_eq!(normal_alder.delivery_lost, 0);
    // Lane 3 Clear capacity is 8 -> 8 units/hour * 4 hours = 32 delivered across A1+A2.
    assert_eq!(normal_delivered, 32);

    // 2. INTERDICTION: Corva assigns 1 naval raider (3 pressure) + 1 air interdiction wing (3 pressure)
    // on Lane 3 -> net interdiction 6, reducing Lane 3 effective capacity from 8 to 2!
    let mut interdicted = base.clone();
    interdicted
        .apply(
            &theater,
            CORVA,
            AssignRaiders {
                lane: LANE_SOUTH,
                count: 1,
            },
        )
        .expect("Corva assigns raider to Lane 3");
    interdicted
        .apply(
            &theater,
            CORVA,
            AssignAirMission {
                zone: AirZone::SeaLane(LANE_SOUTH),
                kind: AirMissionKind::Interdiction,
                wings: 1,
            },
        )
        .expect("Corva assigns air interdiction to Lane 3");
    let mut interdicted_delivered = 0u32;
    for _ in 0..4 {
        interdicted.tick(&theater);
        interdicted_delivered += interdicted.unit(A1).unwrap().supply.received
            + interdicted.unit(A2).unwrap().supply.received;
    }
    let inter_alder = &interdicted.maritime.as_ref().unwrap().countries[&ALDER];
    assert_eq!(
        interdicted_delivered, 8,
        "interdiction must cut delivery from 8/h to 2/h over 4 hours"
    );
    assert!(interdicted_delivered < normal_delivered);
    assert_eq!(
        inter_alder.delivery_lost,
        normal_delivered - interdicted_delivered
    );
    assert!(
        inter_alder.convoys_lost > 0,
        "unescorted interdiction must sink convoys"
    );
    assert_eq!(inter_alder.escort_cost_stock, 0);

    // 3. ESCORT: identical interdiction, plus Alder assigns 2 naval escorts (4 mitigation, 8 supply/h)
    // and 1 Air Superiority wing over Lane 3 (2 air mitigation, 3 supply/h) -> full mitigation (6)!
    let mut escorted = base;
    escorted
        .apply(
            &theater,
            CORVA,
            AssignRaiders {
                lane: LANE_SOUTH,
                count: 1,
            },
        )
        .unwrap();
    escorted
        .apply(
            &theater,
            CORVA,
            AssignAirMission {
                zone: AirZone::SeaLane(LANE_SOUTH),
                kind: AirMissionKind::Interdiction,
                wings: 1,
            },
        )
        .unwrap();
    escorted
        .apply(
            &theater,
            ALDER,
            AssignEscorts {
                lane: LANE_SOUTH,
                count: 2,
            },
        )
        .expect("Alder assigns escorts to Lane 3");
    escorted
        .apply(
            &theater,
            ALDER,
            AssignAirMission {
                zone: AirZone::SeaLane(LANE_SOUTH),
                kind: AirMissionKind::AirSuperiority,
                wings: 1,
            },
        )
        .expect("Alder assigns air cover over Lane 3");

    let stock_before = escorted.country_state(ALDER).unwrap().stock;
    let mut escorted_delivered = 0u32;
    for _ in 0..4 {
        escorted.tick(&theater);
        escorted_delivered +=
            escorted.unit(A1).unwrap().supply.received + escorted.unit(A2).unwrap().supply.received;
    }
    let esc_alder = &escorted.maritime.as_ref().unwrap().countries[&ALDER];
    assert_eq!(
        escorted_delivered, 32,
        "escorts + air superiority must recover full 8/h delivery"
    );
    assert!(escorted_delivered > interdicted_delivered);
    assert_eq!(
        esc_alder.convoys_lost, 0,
        "full escort prevents convoy sinkings"
    );
    // Measurable escort cost: (2 escorts * 4 + 1 air superiority * 3) = 11 supply/h * 4h = 44 stock!
    assert_eq!(esc_alder.escort_cost_stock, 44);
    assert_eq!(
        stock_before - escorted.country_state(ALDER).unwrap().stock,
        escorted_delivered + esc_alder.escort_cost_stock,
        "depot stock accounting must exactly conserve deliveries + escort upkeep"
    );
    assert!(esc_alder.interceptions > 0);
    assert_eq!(
        DiplomaticCampaign::load(&theater, &escorted.encode()),
        Some(escorted)
    );
}

#[test]
fn amphibious_landing_with_interrupted_supply_route_attrition_capture_and_recovery() {
    let theater = Theater::skerry_strait().unwrap();
    let mut game = establish_beachhead(&theater);
    // Keep only A1 at Red Shore for a clean single-brigade isolation check.
    // Advance to H18 (Clear weather).
    while game.hour < 18 {
        game.tick(&theater);
    }

    // Corva overwhelms Lane 3 with 2 naval raiders (6) + 1 air interdiction (3) = 9 >= 8 capacity ->
    // effective sea lane capacity drops to 0: sea supply route is INTERRUPTED!
    game.apply(
        &theater,
        CORVA,
        AssignRaiders {
            lane: LANE_SOUTH,
            count: 2,
        },
    )
    .unwrap();
    game.apply(
        &theater,
        CORVA,
        AssignAirMission {
            zone: AirZone::SeaLane(LANE_SOUTH),
            kind: AirMissionKind::Interdiction,
            wings: 1,
        },
    )
    .unwrap();

    // Save mid-interruption to verify exact reload parity across isolation and recovery.
    let saved_json = game.encode();
    let mut resumed = DiplomaticCampaign::load(&theater, &saved_json)
        .expect("v6 save during amphibious beachhead must load");
    assert_eq!(game, resumed);

    // Tampered maritime convoy count must be rejected!
    let mut tampered = game.clone();
    tampered
        .maritime
        .as_mut()
        .unwrap()
        .countries
        .get_mut(&ALDER)
        .unwrap()
        .convoys += 5;
    assert!(
        DiplomaticCampaign::load(&theater, &tampered.encode()).is_none(),
        "tampered convoy count must be rejected"
    );

    let str_before = game.unit(A1).unwrap().strength;
    for _ in 0..3 {
        game.tick(&theater);
        resumed.tick(&theater);
        assert_eq!(game, resumed);
    }
    // Sea route severed for 3 shifts -> 0 received, isolated == 3, 2 strength attrition applied!
    assert_eq!(game.unit(A1).unwrap().supply.received, 0);
    assert!(game.unit(A1).unwrap().supply.path.is_empty());
    assert!(
        game.unit(A1).unwrap().supply.reason.contains("sea")
            || game.unit(A1).unwrap().supply.reason.contains("Encircled")
    );
    assert_eq!(game.unit(A1).unwrap().isolated, 3);
    assert_eq!(game.unit(A1).unwrap().strength, str_before - 2);

    // Recovery: Alder commits 3 escorts (6) + 1 Air Superiority (2) -> net interdiction drops from 9 to 1,
    // restoring Lane 3 capacity to 7 and reconnecting supply!
    for g in [&mut game, &mut resumed] {
        g.apply(
            &theater,
            ALDER,
            AssignEscorts {
                lane: LANE_SOUTH,
                count: 3,
            },
        )
        .unwrap();
        g.apply(
            &theater,
            ALDER,
            AssignAirMission {
                zone: AirZone::SeaLane(LANE_SOUTH),
                kind: AirMissionKind::AirSuperiority,
                wings: 1,
            },
        )
        .unwrap();
        g.tick(&theater);
    }
    assert_eq!(game, resumed);
    assert!(
        game.unit(A1).unwrap().supply.received > 0,
        "escorts must reconnect the interrupted beachhead supply line"
    );
    assert_eq!(game.unit(A1).unwrap().isolated, 0);
    assert_eq!(
        DiplomaticCampaign::load(&theater, &game.encode()),
        Some(game)
    );
}

#[test]
fn amphibious_assault_penalty_cas_support_storm_grounding_and_cut_retreat_capture() {
    let theater = Theater::skerry_strait().unwrap();

    // Compare an amphibious assault by A1 on Corva's defended Skerry Port (320) via Central Strait (Lane 2)
    // WITHOUT Close Air Support vs WITH Close Air Support (and countered by enemy Air Superiority).
    let mut plain = DiplomaticCampaign::new(&theater, 4, ALDER);
    plain
        .apply(
            &theater,
            ALDER,
            Move {
                unit: A1,
                target: SKERRY_PORT,
            },
        )
        .unwrap();

    let mut with_cas = plain.clone();
    with_cas
        .apply(
            &theater,
            ALDER,
            AssignAirMission {
                zone: AirZone::Province(SKERRY_PORT),
                kind: AirMissionKind::CloseAirSupport,
                wings: 2,
            },
        )
        .unwrap();

    let mut cas_contested = with_cas.clone();
    cas_contested
        .apply(
            &theater,
            CORVA,
            AssignAirMission {
                zone: AirZone::Province(SKERRY_PORT),
                kind: AirMissionKind::AirSuperiority,
                wings: 1,
            },
        )
        .unwrap();

    // Lane 2 travel time is 2 hours -> battle occurs at H2 (Clear weather on seed 4).
    for _ in 0..2 {
        plain.tick(&theater);
        with_cas.tick(&theater);
        cas_contested.tick(&theater);
    }
    assert_eq!(plain.battles.len(), 1);
    assert_eq!(with_cas.battles.len(), 1);
    assert_eq!(cas_contested.battles.len(), 1);

    let p_plain = plain.battles[0].power[&ALDER];
    let p_cas = with_cas.battles[0].power[&ALDER];
    let p_contested = cas_contested.battles[0].power[&ALDER];
    // 2 CAS wings add +6 power in Clear; 1 enemy Air Superiority reduces CAS by 2 (+4 net).
    assert_eq!(p_cas, p_plain + 6);
    assert_eq!(p_contested, p_plain + 4);

    // Storm grounding check: on seed 4, H12..H17 is Storm weather; air missions spend 0 stock and have 0 effect.
    let mut storm_game = DiplomaticCampaign::new(&theater, 4, ALDER);
    for _ in 0..12 {
        storm_game.tick(&theater);
    }
    storm_game
        .apply(
            &theater,
            CORVA,
            AssignAirMission {
                zone: AirZone::SeaLane(LANE_SOUTH),
                kind: AirMissionKind::Interdiction,
                wings: 2,
            },
        )
        .unwrap();
    let corva_mission_before =
        storm_game.maritime.as_ref().unwrap().countries[&CORVA].mission_cost_stock;
    storm_game.tick(&theater);
    assert_eq!(
        storm_game.maritime.as_ref().unwrap().countries[&CORVA].mission_cost_stock,
        corva_mission_before,
        "air wings must stand down during Storm weather at zero upkeep"
    );

    // Cut sea-lane retreat capture: if A1 loses a battle on Red Shore while Lane 3 is severed
    // (no open sea lane and no friendly land neighbor), A1 cannot retreat and is captured (strength 0).
    let mut trapped = establish_beachhead(&theater);
    while trapped.hour < 18 {
        trapped.tick(&theater);
    }
    // Move A2 back to West Harbor so A1 holds Red Shore alone, sever Lane 3, and have C1 attack Red Shore.
    trapped
        .apply(
            &theater,
            ALDER,
            Move {
                unit: A2,
                target: WEST_HARBOR,
            },
        )
        .unwrap();
    for _ in 0..3 {
        trapped.tick(&theater);
    }
    assert_eq!(trapped.unit(A2).unwrap().at, WEST_HARBOR);
    trapped
        .apply(
            &theater,
            CORVA,
            AssignRaiders {
                lane: LANE_SOUTH,
                count: 2,
            },
        )
        .unwrap();
    trapped
        .apply(
            &theater,
            CORVA,
            AssignAirMission {
                zone: AirZone::SeaLane(LANE_SOUTH),
                kind: AirMissionKind::Interdiction,
                wings: 1,
            },
        )
        .unwrap();
    trapped
        .apply(
            &theater,
            CORVA,
            Move {
                unit: C1,
                target: RED_SHORE,
            },
        )
        .unwrap();
    for _ in 0..3 {
        trapped.tick(&theater);
    }
    assert_eq!(
        trapped.unit(A1).unwrap().strength,
        0,
        "defeated brigade with severed sea lane and no land escape must be captured"
    );
    assert_eq!(trapped.controller(RED_SHORE), Some(CORVA));

    // Keep unused constants referenced.
    assert_ne!(WREN_DEPOT, NORTH_QUAY);
    assert_ne!(LANE_NORTH, LANE_CENTRAL);
}

#[test]
fn validation_asset_limits_convoy_building_and_ai_maritime_participation() {
    let theater = Theater::skerry_strait().unwrap();
    let mut game = DiplomaticCampaign::new(&theater, 4, ALDER);
    let before = game.clone();

    // Cannot assign more escorts/raiders/wings than owned; rejected atomically.
    assert!(
        game.apply(
            &theater,
            ALDER,
            AssignEscorts {
                lane: LANE_SOUTH,
                count: 99,
            },
        )
        .is_err()
    );
    assert!(
        game.apply(
            &theater,
            ALDER,
            AssignRaiders {
                lane: LANE_SOUTH,
                count: 99,
            },
        )
        .is_err()
    );
    assert!(
        game.apply(
            &theater,
            ALDER,
            AssignAirMission {
                zone: AirZone::SeaLane(LANE_SOUTH),
                kind: AirMissionKind::AirSuperiority,
                wings: 99,
            },
        )
        .is_err()
    );
    assert_eq!(game, before);

    // Building convoys consumes steel + PC and increases convoy pool cleanly.
    let convoys_before = game.maritime.as_ref().unwrap().countries[&ALDER].convoys;
    let steel_before = game.country_state(ALDER).unwrap().industry.steel;
    let pc_before = game.country_state(ALDER).unwrap().political;
    game.apply(&theater, ALDER, BuildConvoys)
        .expect("build convoys");
    assert_eq!(
        game.maritime.as_ref().unwrap().countries[&ALDER].convoys,
        convoys_before + 3
    );
    assert_eq!(
        game.country_state(ALDER).unwrap().industry.steel,
        steel_before - 2
    );
    assert_eq!(game.country_state(ALDER).unwrap().political, pc_before - 2);

    // AI participates legally in naval raiding, escorts and air missions using only visible state.
    let mut ai_game = establish_beachhead(&theater);
    while ai_game.hour < 18 {
        ai_game.tick(&theater);
    }
    let corva_plan = ai::decide(&theater, &ai_game, CORVA);
    let mut altered = ai_game.clone();
    altered.units.reverse();
    altered.seed = 777_777;
    assert_eq!(
        ai::decide(&theater, &altered, CORVA),
        corva_plan,
        "maritime AI must rely only on visible state"
    );
    for act in corva_plan {
        ai_game.apply(&theater, CORVA, act).unwrap();
    }
    let corva_m = &ai_game.maritime.as_ref().unwrap().countries[&CORVA];
    let corva_active_raiders: u32 = corva_m.raider_orders.values().sum();
    let corva_active_air: u32 = corva_m.air_missions.values().map(|m| m.wings).sum();
    assert!(
        corva_active_raiders > 0 || corva_active_air > 0,
        "AI Corva should deploy raiders or air missions against Alder's active sea supply line"
    );
    assert_eq!(
        DiplomaticCampaign::load(&theater, &ai_game.encode()),
        Some(ai_game)
    );
}
