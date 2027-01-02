//! Step 20 regression tests: intelligence, fog of war, observation separation,
//! reconnaissance, allied shared sight, coalition planning, and v7 save/replay
//! integrity.
use frontier::diplomacy::{
    CountryId, DiplomacyAction::*, DiplomaticCampaign, IntelView, SightSource, Theater, UnitId, ai,
};
use frontier::world::ProvinceId;

const ALDER: CountryId = CountryId(1);
const BARROW: CountryId = CountryId(2);
const CORVA: CountryId = CountryId(3);

const WESTMARCH: ProvinceId = ProvinceId(130);
const ALDER_RIDGE: ProvinceId = ProvinceId(140);
const TARN_GATE: ProvinceId = ProvinceId(230);
const IRONHOLD: ProvinceId = ProvinceId(300);
const CRAGTOP: ProvinceId = ProvinceId(310);
const SOUTHWALL: ProvinceId = ProvinceId(320);
const HIGHGATE: ProvinceId = ProvinceId(330);
const REDVALE: ProvinceId = ProvinceId(340);

const A1: UnitId = UnitId(10);
const A2: UnitId = UnitId(11);
const B1: UnitId = UnitId(20);
const B2: UnitId = UnitId(21);
const C1: UnitId = UnitId(30);
const C2: UnitId = UnitId(31);

fn start_intel_war(theater: &Theater) -> DiplomaticCampaign {
    let mut game = DiplomaticCampaign::new_intel(theater, 4, ALDER);
    assert_eq!(game.version, 7);
    assert!(game.intel.is_some());
    game.apply(theater, ALDER, DeclareWar { target: CORVA })
        .unwrap();
    game
}

#[test]
fn hidden_enemy_movements_cannot_affect_ai_decisions_until_observed() {
    let theater = Theater::three_valleys().expect("valid Three Valleys theater");
    let base = start_intel_war(&theater);

    // At H0 without Barrow allied, Alder sees its own provinces + adjacent enemy
    // borders (Highgate 330, Redvale 340). Corva's rear provinces (Ironhold 300,
    // Cragtop 310, Southwall 320) are strictly hidden!
    let view_base = IntelView::from_campaign(&theater, &base, ALDER);
    assert!(view_base.visible_provinces.contains(&HIGHGATE));
    assert!(view_base.visible_provinces.contains(&REDVALE));
    assert!(!view_base.visible_provinces.contains(&IRONHOLD));
    assert!(!view_base.visible_provinces.contains(&CRAGTOP));
    assert!(!view_base.visible_provinces.contains(&SOUTHWALL));

    // Mutate UNSEEN enemy state:
    // 1. Order Corva's C1 from Highgate? No — C1 is visible at 330, so advance
    //    first or move C2 into hidden rear, wait: C1's *pending march order*
    //    (path/remaining) is hidden! And if C2 moves unseen from 340 -> 300 -> 320,
    //    any movement strictly between hidden provinces (300/310/320) must be invisible.
    let mut hidden_orders = base.clone();
    // Move C1 secretly toward Ironhold (300) and alter Corva's hidden domestic stock/policy.
    hidden_orders
        .apply(
            &theater,
            CORVA,
            Move {
                unit: C1,
                target: IRONHOLD,
            },
        )
        .unwrap();
    hidden_orders
        .apply(
            &theater,
            CORVA,
            Move {
                unit: C2,
                target: SOUTHWALL,
            },
        )
        .unwrap();
    hidden_orders.countries.get_mut(&CORVA).unwrap().stock = 999;

    // Alder's IntelView must be completely invariant to unseen enemy orders & stocks!
    let view_hidden = IntelView::from_campaign(&theater, &hidden_orders, ALDER);
    assert_eq!(
        view_base, view_hidden,
        "hidden enemy march orders and depot stocks must not leak into IntelView"
    );
    let plan_base = ai::decide_with_intel(&theater, &view_base);
    let plan_hidden = ai::decide_with_intel(&theater, &view_hidden);
    assert_eq!(
        plan_base, plan_hidden,
        "AI orders must remain identical when only unseen enemy orders/stocks change"
    );
    assert_eq!(
        ai::decide(&theater, &base, ALDER),
        ai::decide(&theater, &hidden_orders, ALDER)
    );

    // Now test moving a genuinely UNSEEN enemy unit between two hidden rear provinces
    // (300 <-> 310 <-> 320) while Alder watches its own front.
    let mut rear_a = base.clone();
    let mut rear_b = base.clone();
    // Place C2 secretly in Ironhold (300) vs Southwall (320) — both hidden from Alder!
    rear_a.units.iter_mut().find(|u| u.id == C2).unwrap().at = IRONHOLD;
    rear_b.units.iter_mut().find(|u| u.id == C2).unwrap().at = SOUTHWALL;
    // Refresh intel for Alder: C2 vanished from Redvale (340) in both, and neither
    // Ironhold (300) nor Southwall (320) is visible to Alder.
    rear_a.refresh_intel(&theater);
    rear_b.refresh_intel(&theater);
    let va = IntelView::from_campaign(&theater, &rear_a, ALDER);
    let vb = IntelView::from_campaign(&theater, &rear_b, ALDER);
    assert!(va.observed_enemy_units.iter().all(|u| u.id != C2));
    assert!(vb.observed_enemy_units.iter().all(|u| u.id != C2));
    assert_eq!(va, vb);
    assert_eq!(
        ai::decide_with_intel(&theater, &va),
        ai::decide_with_intel(&theater, &vb),
        "relocating an unseen enemy brigade between hidden provinces must not alter AI orders"
    );

    // Now an OBSERVATION arrives via reconnaissance sweep on Southwall (320)!
    let pc_before = rear_b.country_state(ALDER).unwrap().political;
    rear_b
        .apply(&theater, ALDER, DeployRecon { target: SOUTHWALL })
        .expect("Alder deploys recon sweep on Southwall");
    assert_eq!(
        rear_b.country_state(ALDER).unwrap().political,
        pc_before - 2
    );
    let vb_recon = IntelView::from_campaign(&theater, &rear_b, ALDER);
    assert!(vb_recon.visible_provinces.contains(&SOUTHWALL));
    assert!(vb_recon.visible_provinces.contains(&IRONHOLD));
    let spotted = vb_recon
        .observed_enemy_units
        .iter()
        .find(|u| u.id == C2)
        .expect("recon must spot C2 at Southwall");
    assert_eq!(spotted.at, SOUTHWALL);
    assert_eq!(spotted.source, SightSource::Recon);
    // C2 is now visible in rear_b, so IntelView distinguishes it from rear_a!
    rear_a
        .apply(&theater, ALDER, DeployRecon { target: SOUTHWALL })
        .unwrap();
    let va_recon = IntelView::from_campaign(&theater, &rear_a, ALDER);
    assert_ne!(
        va_recon.observed_enemy_units, vb_recon.observed_enemy_units,
        "once recon covers Southwall, enemy presence becomes observable"
    );

    // Keep unused constants referenced.
    assert_ne!(WESTMARCH, ALDER_RIDGE);
    assert_ne!(TARN_GATE, CRAGTOP);
    assert_ne!(A1, A2);
    assert_ne!(B1, B2);
}

#[test]
fn allies_share_legal_sight_and_coordinate_coalition_targets() {
    let theater = Theater::three_valleys().unwrap();
    let mut game = start_intel_war(&theater);

    // Move C2 into Southwall (320), which borders Barrow's Tarn Gate (230) but NOT Alder.
    game.apply(
        &theater,
        CORVA,
        Move {
            unit: C2,
            target: SOUTHWALL,
        },
    )
    .unwrap();
    for _ in 0..4 {
        game.tick(&theater);
    }
    assert_eq!(game.unit(C2).unwrap().at, SOUTHWALL);

    // While Barrow is neutral, Alder CANNOT see Southwall (320) or C2!
    let pre_ally_alder = IntelView::from_campaign(&theater, &game, ALDER);
    assert!(!pre_ally_alder.visible_provinces.contains(&SOUTHWALL));
    assert!(
        pre_ally_alder
            .observed_enemy_units
            .iter()
            .all(|u| u.id != C2),
        "neutral Barrow must NOT leak Southwall sightings to Alder"
    );
    // Barrow itself CAN see Southwall (320) via its border at Tarn Gate (230).
    let barrow_view = IntelView::from_campaign(&theater, &game, BARROW);
    assert!(barrow_view.visible_provinces.contains(&SOUTHWALL));
    assert!(barrow_view.observed_enemy_units.iter().any(|u| u.id == C2));

    // Form the Alder-Barrow alliance -> Barrow legally shares Southwall + C2 with Alder!
    game.apply(&theater, ALDER, ProposeAlliance { target: BARROW })
        .unwrap();
    let prop = game.alliance_proposals[0].id;
    game.apply(&theater, BARROW, AcceptAlliance { proposal: prop })
        .unwrap();
    let war_id = *game.wars.keys().next().unwrap();
    game.apply(&theater, BARROW, JoinWar { war: war_id })
        .unwrap();

    let allied_alder = IntelView::from_campaign(&theater, &game, ALDER);
    assert!(
        allied_alder.visible_provinces.contains(&SOUTHWALL),
        "ally Barrow must share sight of Southwall with Alder"
    );
    let c2_sight = allied_alder
        .observed_enemy_units
        .iter()
        .find(|u| u.id == C2)
        .expect("Alder must see C2 via Barrow's shared sight");
    assert_eq!(c2_sight.at, SOUTHWALL);
    assert_eq!(c2_sight.source, SightSource::Ally);
    assert!(
        game.intel.as_ref().unwrap().countries[&ALDER].coalition_shares > 0,
        "shared sightings counter must increment"
    );

    // Coalition planning: Alder posts a shared coalition focus on Redvale (340),
    // and A1 marches to Redvale (340). Neutral/enemy Corva must NOT see Alder's focus,
    // while ally Barrow DOES see it and coordinates its own brigades legally without
    // blindly piling every unit onto an already-covered undefended province.
    game.apply(
        &theater,
        ALDER,
        SetCoalitionFocus {
            target: Some(REDVALE),
        },
    )
    .expect("Alder sets coalition focus");
    game.apply(
        &theater,
        ALDER,
        Move {
            unit: A1,
            target: REDVALE,
        },
    )
    .unwrap();
    let barrow_coalition = IntelView::from_campaign(&theater, &game, BARROW);
    let corva_view = IntelView::from_campaign(&theater, &game, CORVA);
    assert_eq!(
        barrow_coalition.coalition_focuses.get(&ALDER),
        Some(&REDVALE),
        "ally Barrow must receive Alder's coalition focus"
    );
    assert!(
        !corva_view.coalition_focuses.contains_key(&ALDER),
        "enemy Corva must NEVER see Alder's secret coalition focus"
    );

    let barrow_plan = ai::decide_with_intel(&theater, &barrow_coalition);
    let barrow_targets: Vec<ProvinceId> = barrow_plan
        .iter()
        .filter_map(|act| match act {
            Move { target, .. } => Some(*target),
            _ => None,
        })
        .collect();
    assert!(
        !barrow_targets.is_empty(),
        "ally Barrow should issue coordinated military orders"
    );
    // Since Redvale is undefended and Alder A1 is already marching there, Barrow
    // coordinates onto another hostile target (like Southwall 320 where C2 was spotted).
    assert!(
        barrow_targets.contains(&SOUTHWALL),
        "Barrow should coordinate onto Southwall (320) instead of duplicating undefended Redvale: {barrow_targets:?}"
    );
    for act in barrow_plan {
        game.apply(&theater, BARROW, act).unwrap();
    }
    assert_eq!(
        DiplomaticCampaign::load(&theater, &game.encode()),
        Some(game)
    );
}

#[test]
fn v7_intel_state_replays_cleanly_and_rejects_tampered_observations_and_recon() {
    let theater = Theater::three_valleys().unwrap();
    let mut game = start_intel_war(&theater);
    // Atomically reject recon with invalid province or insufficient PC.
    let before = game.clone();
    assert!(
        game.apply(
            &theater,
            ALDER,
            DeployRecon {
                target: ProvinceId(999),
            },
        )
        .is_err()
    );
    assert_eq!(game, before);

    // Deploy recon, set coalition focus, advance across expiry window (3 hours).
    game.apply(&theater, ALDER, DeployRecon { target: IRONHOLD })
        .unwrap();
    game.apply(
        &theater,
        ALDER,
        SetCoalitionFocus {
            target: Some(HIGHGATE),
        },
    )
    .unwrap();
    let saved_h0 = game.encode();
    let mut resumed =
        DiplomaticCampaign::load(&theater, &saved_h0).expect("v7 save must load cleanly");
    assert_eq!(game, resumed);

    // Tampered observed unit or recon sweep must be rejected on load.
    let mut tampered = game.clone();
    tampered
        .intel
        .as_mut()
        .unwrap()
        .countries
        .get_mut(&ALDER)
        .unwrap()
        .coalition_focus = Some(SOUTHWALL);
    assert!(
        DiplomaticCampaign::load(&theater, &tampered.encode()).is_none(),
        "tampered coalition focus must be rejected"
    );

    let mut tampered_obs = game.clone();
    tampered_obs
        .intel
        .as_mut()
        .unwrap()
        .countries
        .get_mut(&ALDER)
        .unwrap()
        .observed_units
        .clear();
    assert!(
        DiplomaticCampaign::load(&theater, &tampered_obs.encode()).is_none(),
        "tampered observed_units must be rejected"
    );

    // Recon expires cleanly after 3 hours.
    assert!(
        IntelView::from_campaign(&theater, &game, ALDER)
            .visible_provinces
            .contains(&IRONHOLD)
    );
    for _ in 0..3 {
        game.tick(&theater);
        resumed.tick(&theater);
        assert_eq!(game, resumed);
    }
    assert!(
        !IntelView::from_campaign(&theater, &game, ALDER)
            .visible_provinces
            .contains(&IRONHOLD),
        "recon visibility must expire after 3 hours"
    );
}

#[test]
fn maritime_fog_hides_unwatched_enemy_raiders_until_lane_encountered_or_recon_flown() {
    let theater = Theater::skerry_strait().unwrap();
    let game = DiplomaticCampaign::new_intel(&theater, 4, ALDER);
    assert_eq!(game.version, 7);
    assert!(game.maritime.is_some());
    assert!(game.intel.is_some());

    const LANE_SOUTH: frontier::diplomacy::SeaLaneId = frontier::diplomacy::SeaLaneId(3);
    const LANE_NORTH: frontier::diplomacy::SeaLaneId = frontier::diplomacy::SeaLaneId(1);
    const IRONHOLD_S: ProvinceId = ProvinceId(300);

    // Without active recon or escorts/shipping on Lane North, Corva's hidden raider
    // orders on Lane North must NOT leak into Alder's IntelView!
    let base_view = IntelView::from_campaign(&theater, &game, ALDER);
    let mut raided = game.clone();
    raided
        .apply(
            &theater,
            CORVA,
            AssignRaiders {
                lane: LANE_NORTH,
                count: 2,
            },
        )
        .unwrap();
    let raided_view = IntelView::from_campaign(&theater, &raided, ALDER);
    assert_eq!(
        base_view.observed_lane_threat, raided_view.observed_lane_threat,
        "unwatched enemy raiders on an idle sea lane must not leak into IntelView"
    );
    assert_eq!(
        ai::decide_with_intel(&theater, &base_view),
        ai::decide_with_intel(&theater, &raided_view),
        "maritime AI must ignore unseen enemy raiders until observed"
    );

    // Once Alder sends an escort patrol onto Lane North, Alder encounters the raiders
    // on the next tick and records the lane threat legally!
    raided
        .apply(
            &theater,
            ALDER,
            AssignEscorts {
                lane: LANE_NORTH,
                count: 1,
            },
        )
        .unwrap();
    raided.tick(&theater);
    let patrol_view = IntelView::from_campaign(&theater, &raided, ALDER);
    assert!(
        patrol_view.observed_lane_threat.contains_key(&LANE_NORTH),
        "active escort patrol must detect enemy interdiction on its lane"
    );

    // Also verify air Recon mission reveals a rear island province on Skerry Strait!
    let pre_air = IntelView::from_campaign(&theater, &raided, ALDER);
    assert!(!pre_air.visible_provinces.contains(&IRONHOLD_S));
    assert_ne!(LANE_SOUTH, LANE_NORTH);
    raided
        .apply(
            &theater,
            ALDER,
            AssignAirMission {
                zone: frontier::diplomacy::AirZone::Province(IRONHOLD_S),
                kind: frontier::diplomacy::AirMissionKind::Recon,
                wings: 1,
            },
        )
        .unwrap();
    raided.tick(&theater);
    let post_air = IntelView::from_campaign(&theater, &raided, ALDER);
    assert!(
        post_air.visible_provinces.contains(&IRONHOLD_S),
        "active Air Recon mission must reveal target rear province in Clear/Rain weather"
    );
    assert_eq!(
        DiplomaticCampaign::load(&theater, &raided.encode()),
        Some(raided)
    );
}
