//! Step 18A–18D regression tests for three-country alliances, occupation,
//! ownership, politics, trade, combat, peace settlements, AI and v5 replay.
use frontier::diplomacy::{
    CountryId, DiplomacyAction::*, DiplomaticCampaign, PolicyKind, TerritoryTerm, Theater,
    TradeGood, UnitId,
};
use frontier::world::ProvinceId;

const ALDER: CountryId = CountryId(1);
const BARROW: CountryId = CountryId(2);
const CORVA: CountryId = CountryId(3);

const REDVALE: ProvinceId = ProvinceId(340);
const HIGHGATE: ProvinceId = ProvinceId(330);
const SALTFORT: ProvinceId = ProvinceId(240);
const WESTMARCH: ProvinceId = ProvinceId(130);
const IRONHOLD: ProvinceId = ProvinceId(300);

const A1: UnitId = UnitId(10);
const A2: UnitId = UnitId(11);
const B1: UnitId = UnitId(20);
const B2: UnitId = UnitId(21);
const C1: UnitId = UnitId(30);
const C2: UnitId = UnitId(31);

/// Drive a three-country conflict where A allies with B, they fight C, and A
/// captures a province legally owned by C (Redvale), returning the game during
/// active occupation.
fn ally_fight_and_occupy(theater: &Theater) -> DiplomaticCampaign {
    let mut game = DiplomaticCampaign::new(theater, 4, ALDER);
    // Initially all three countries are at peace and unaligned; Redvale belongs to C.
    assert_eq!(game.owner(REDVALE), CORVA);
    assert_eq!(game.controller(REDVALE), Some(CORVA));
    assert!(!game.are_allied(ALDER, BARROW));
    assert!(!game.at_war(ALDER, CORVA));

    // A allies with B.
    game.apply(theater, ALDER, ProposeAlliance { target: BARROW })
        .expect("A proposes alliance to B");
    let alliance_prop = game.alliance_proposals[0].id;
    game.apply(
        theater,
        BARROW,
        AcceptAlliance {
            proposal: alliance_prop,
        },
    )
    .expect("B accepts alliance");
    assert!(game.are_allied(ALDER, BARROW));
    assert_eq!(game.alliance_of(ALDER), game.alliance_of(BARROW));
    assert!(!game.are_allied(ALDER, CORVA));

    // A declares war on C; ally B joins automatically.
    game.apply(theater, ALDER, DeclareWar { target: CORVA })
        .expect("A declares war on C");
    assert!(game.at_war(ALDER, CORVA));
    assert!(game.at_war(BARROW, CORVA));
    assert!(!game.at_war(ALDER, BARROW));
    assert_eq!(game.wars.len(), 1);

    // Move C's Redvale garrison away so A can take Redvale cleanly (or fight with coalition).
    // Here A1 + A2 + B2 converge on Redvale while C2 holds it, ensuring real combat.
    game.apply(
        theater,
        ALDER,
        Move {
            unit: A1,
            target: REDVALE,
        },
    )
    .expect("A1 marches on Redvale");
    game.apply(
        theater,
        ALDER,
        Move {
            unit: A2,
            target: REDVALE,
        },
    )
    .expect("A2 marches on Redvale");
    game.apply(
        theater,
        BARROW,
        Move {
            unit: B2,
            target: REDVALE,
        },
    )
    .expect("B2 supports Redvale assault");

    for _ in 0..10 {
        game.tick(theater);
        if game.controller(REDVALE) == Some(ALDER) {
            break;
        }
    }

    // During occupation: C remains legal owner while A is controller.
    assert_eq!(
        game.owner(REDVALE),
        CORVA,
        "legal owner must remain C during occupation"
    );
    assert_eq!(
        game.controller(REDVALE),
        Some(ALDER),
        "A must occupy Redvale after winning"
    );
    assert!(
        !game.battles.is_empty(),
        "coalition capture should record combat"
    );
    // Static scenario defaults remain unchanged.
    assert_eq!(theater.province(REDVALE).unwrap().owner, CORVA);
    assert_eq!(theater.province(REDVALE).unwrap().controller, Some(CORVA));
    game
}

#[test]
fn occupation_transfer_return_reload_and_settlement_validation() {
    let theater = Theater::three_valleys().expect("valid three-country scenario");
    let occupied = ally_fight_and_occupy(&theater);
    let war_id = *occupied.wars.keys().next().unwrap();

    // Save during occupation and reload.
    let saved_json = occupied.encode();
    let reloaded = DiplomaticCampaign::load(&theater, &saved_json)
        .expect("occupied v5 save must round-trip cleanly");
    assert_eq!(occupied, reloaded);

    // Tampered save (changing legal owner without a peace treaty) must be rejected.
    let mut tampered = occupied.clone();
    tampered.owners.insert(REDVALE, ALDER);
    assert!(
        DiplomaticCampaign::load(&theater, &tampered.encode()).is_none(),
        "tampered ownership must be rejected"
    );

    // Contradictory settlement terms must be rejected with zero partial changes.
    let mut check = occupied.clone();
    let before = check.clone();
    assert!(
        check
            .apply(
                &theater,
                ALDER,
                ProposePeace {
                    war: war_id,
                    to: CORVA,
                    terms: vec![
                        TerritoryTerm::Return(REDVALE),
                        TerritoryTerm::Transfer {
                            province: REDVALE,
                            to: ALDER,
                        },
                    ],
                    truce_hours: 12,
                },
            )
            .is_err(),
        "contradictory return + transfer must fail"
    );
    assert_eq!(check, before, "rejected peace must make no partial changes");

    // Conflicting claim: B cannot claim a province occupied by A.
    assert!(
        check
            .apply(
                &theater,
                BARROW,
                ProposePeace {
                    war: war_id,
                    to: CORVA,
                    terms: vec![TerritoryTerm::Transfer {
                        province: REDVALE,
                        to: BARROW,
                    }],
                    truce_hours: 12,
                },
            )
            .is_err(),
        "B cannot claim A's occupied province"
    );
    assert_eq!(check, before);

    // Branch 1: Settlement with TRANSFER of Redvale to A.
    // Run both the original and the H-occupation reloaded save hour by hour through settlement.
    let mut live_transfer = occupied.clone();
    let mut resumed_transfer = reloaded.clone();
    for g in [&mut live_transfer, &mut resumed_transfer] {
        g.tick(&theater);
        g.apply(
            &theater,
            ALDER,
            ProposePeace {
                war: war_id,
                to: CORVA,
                terms: vec![TerritoryTerm::Transfer {
                    province: REDVALE,
                    to: ALDER,
                }],
                truce_hours: 12,
            },
        )
        .expect("valid transfer peace proposal");
        let prop_id = g.peace_proposals[0].id;
        // Unauthorized country cannot accept.
        let snapshot = g.clone();
        assert!(
            g.apply(&theater, BARROW, AcceptPeace { proposal: prop_id })
                .is_err()
        );
        assert_eq!(*g, snapshot);
        // C ratifies the peace treaty.
        g.apply(&theater, CORVA, AcceptPeace { proposal: prop_id })
            .expect("C accepts transfer treaty");
        // Repeated acceptance must fail with zero state change.
        let settled = g.clone();
        assert!(
            g.apply(&theater, CORVA, AcceptPeace { proposal: prop_id })
                .is_err()
        );
        assert!(
            g.apply(
                &theater,
                ALDER,
                ProposePeace {
                    war: war_id,
                    to: CORVA,
                    terms: vec![TerritoryTerm::Return(REDVALE)],
                    truce_hours: 12,
                },
            )
            .is_err()
        );
        assert_eq!(*g, settled);
    }
    for _ in 0..4 {
        live_transfer.tick(&theater);
        resumed_transfer.tick(&theater);
        assert_eq!(
            live_transfer, resumed_transfer,
            "every resumed hour through and after settlement must match"
        );
    }
    assert_eq!(live_transfer.owner(REDVALE), ALDER);
    assert_eq!(live_transfer.controller(REDVALE), Some(ALDER));
    assert!(!live_transfer.at_war(ALDER, CORVA));
    assert!(!live_transfer.at_war(BARROW, CORVA));
    assert!(live_transfer.wars.is_empty());
    assert!(live_transfer.truce_until(ALDER, CORVA).is_some());
    assert!(live_transfer.all_units_legal());
    assert_eq!(
        DiplomaticCampaign::load(&theater, &live_transfer.encode()),
        Some(live_transfer.clone())
    );

    // Branch 2: Settlement with RETURN of Redvale to C.
    let mut live_return = occupied;
    let mut resumed_return = reloaded;
    for g in [&mut live_return, &mut resumed_return] {
        g.tick(&theater);
        g.apply(
            &theater,
            ALDER,
            ProposePeace {
                war: war_id,
                to: CORVA,
                terms: vec![TerritoryTerm::Return(REDVALE)],
                truce_hours: 12,
            },
        )
        .expect("valid return peace proposal");
        let prop_id = g.peace_proposals[0].id;
        g.apply(&theater, CORVA, AcceptPeace { proposal: prop_id })
            .expect("C accepts return treaty");
    }
    assert_eq!(live_return.owner(REDVALE), CORVA);
    assert_eq!(live_return.controller(REDVALE), Some(CORVA));
    assert!(!live_return.at_war(ALDER, CORVA));
    assert!(!live_return.at_war(BARROW, CORVA));
    assert!(
        live_return.all_units_legal(),
        "A and B units in returned Redvale must displace to legal territory"
    );
    assert_ne!(
        live_return.unit(A1).unwrap().at,
        REDVALE,
        "A1 must withdraw from returned province"
    );
    for _ in 0..4 {
        live_return.tick(&theater);
        resumed_return.tick(&theater);
        assert_eq!(live_return, resumed_return);
    }
    assert_eq!(
        DiplomaticCampaign::load(&theater, &live_return.encode()),
        Some(live_return)
    );
}

#[test]
fn all_three_countries_can_join_one_alliance() {
    let theater = Theater::three_valleys().unwrap();
    let mut game = DiplomaticCampaign::new(&theater, 4, ALDER);

    // A allies with B.
    game.apply(&theater, ALDER, ProposeAlliance { target: BARROW })
        .unwrap();
    let p1 = game.alliance_proposals[0].id;
    game.apply(&theater, BARROW, AcceptAlliance { proposal: p1 })
        .unwrap();
    let alliance = game.alliance_of(ALDER).expect("A-B alliance");
    assert_eq!(game.alliance_of(BARROW), Some(alliance));

    // Now A invites C into the same alliance, and C accepts.
    game.apply(&theater, ALDER, ProposeAlliance { target: CORVA })
        .unwrap();
    let p2 = game.alliance_proposals[0].id;
    game.apply(&theater, CORVA, AcceptAlliance { proposal: p2 })
        .unwrap();

    assert_eq!(game.alliance_of(ALDER), Some(alliance));
    assert_eq!(game.alliance_of(BARROW), Some(alliance));
    assert_eq!(game.alliance_of(CORVA), Some(alliance));
    assert!(game.are_allied(ALDER, CORVA));
    assert!(game.are_allied(BARROW, CORVA));
    assert_eq!(game.alliances.len(), 1);
    assert_eq!(game.alliances[&alliance].members.len(), 3);

    // All three can legally traverse each other's territory and never fight.
    assert!(game.can_enter(ALDER, HIGHGATE));
    assert!(game.can_enter(CORVA, WESTMARCH));
    assert!(game.can_enter(BARROW, IRONHOLD));
    game.apply(
        &theater,
        ALDER,
        Move {
            unit: A1,
            target: HIGHGATE,
        },
    )
    .unwrap();
    for _ in 0..4 {
        game.tick(&theater);
    }
    assert!(game.battles.is_empty(), "allies must never fight");
    assert_eq!(
        game.controller(HIGHGATE),
        Some(CORVA),
        "allied march must not seize control"
    );
    assert_eq!(
        DiplomaticCampaign::load(&theater, &game.encode()),
        Some(game)
    );
}

#[test]
fn politics_trade_conservation_and_restrictions() {
    let theater = Theater::three_valleys().unwrap();
    let mut game = DiplomaticCampaign::new(&theater, 4, ALDER);

    // Advance one hour so countries accumulate initial steel/cloth from home provinces.
    game.tick(&theater);

    // Political decision with visible cost and consequence.
    let pc_before = game.country_state(ALDER).unwrap().political;
    let factories_before = game.country_state(ALDER).unwrap().factories;
    game.apply(&theater, ALDER, EnactPolicy(PolicyKind::WarEconomy))
        .expect("enact war economy");
    assert_eq!(game.country_state(ALDER).unwrap().political, pc_before - 8);
    assert_eq!(
        game.country_state(ALDER).unwrap().factories,
        factories_before + 1
    );
    // Duplicate one-time enactment is rejected atomically.
    let snap = game.clone();
    assert!(
        game.apply(&theater, ALDER, EnactPolicy(PolicyKind::WarEconomy))
            .is_err()
    );
    assert_eq!(game, snap);

    // Reject self-deals and zero-quantity trade.
    assert!(
        game.apply(
            &theater,
            ALDER,
            ProposeTrade {
                to: ALDER,
                give_good: TradeGood::Cloth,
                give_amount: 1,
                want_good: TradeGood::Steel,
                want_amount: 1,
            },
        )
        .is_err()
    );
    assert!(
        game.apply(
            &theater,
            BARROW,
            ProposeTrade {
                to: CORVA,
                give_good: TradeGood::Cloth,
                give_amount: 0,
                want_good: TradeGood::Steel,
                want_amount: 1,
            },
        )
        .is_err()
    );
    assert_eq!(game, snap);

    // Barrow offers 1 Cloth for Corva's 1 Steel; verify exact conservation.
    let total_cloth_before: u32 = game.countries.values().map(|c| c.industry.cloth).sum();
    let total_steel_before: u32 = game.countries.values().map(|c| c.industry.steel).sum();
    game.apply(
        &theater,
        BARROW,
        ProposeTrade {
            to: CORVA,
            give_good: TradeGood::Cloth,
            give_amount: 1,
            want_good: TradeGood::Steel,
            want_amount: 1,
        },
    )
    .expect("valid trade offer");
    let offer_id = game.trade_offers[0].id;

    // Unauthorized country (Alder) cannot accept Barrow->Corva trade.
    let before_accept = game.clone();
    assert!(
        game.apply(&theater, ALDER, AcceptTrade { offer: offer_id })
            .is_err()
    );
    assert_eq!(game, before_accept);

    // Corva accepts; initial exchange conserves steel and cloth globally.
    game.apply(&theater, CORVA, AcceptTrade { offer: offer_id })
        .expect("Corva accepts");
    assert_eq!(
        game.countries
            .values()
            .map(|c| c.industry.cloth)
            .sum::<u32>(),
        total_cloth_before
    );
    assert_eq!(
        game.countries
            .values()
            .map(|c| c.industry.steel)
            .sum::<u32>(),
        total_steel_before
    );
    // Double-accept prevented.
    let after_accept = game.clone();
    assert!(
        game.apply(&theater, CORVA, AcceptTrade { offer: offer_id })
            .is_err()
    );
    assert_eq!(game, after_accept);

    // Embargo interrupts and cancels trade and blocks new offers.
    game.apply(
        &theater,
        CORVA,
        SetEmbargo {
            target: BARROW,
            active: true,
        },
    )
    .expect("Corva embargoes Barrow");
    assert!(game.trade_agreements.is_empty());
    assert!(
        game.apply(
            &theater,
            BARROW,
            ProposeTrade {
                to: CORVA,
                give_good: TradeGood::Cloth,
                give_amount: 1,
                want_good: TradeGood::Steel,
                want_amount: 1,
            },
        )
        .is_err(),
        "embargoed pair cannot trade"
    );

    // Lift embargo, tick a shift for fresh stock, and verify trade can resume cleanly.
    game.apply(
        &theater,
        CORVA,
        SetEmbargo {
            target: BARROW,
            active: false,
        },
    )
    .expect("Corva lifts embargo");
    game.tick(&theater);
    game.apply(
        &theater,
        BARROW,
        ProposeTrade {
            to: CORVA,
            give_good: TradeGood::Cloth,
            give_amount: 1,
            want_good: TradeGood::Steel,
            want_amount: 1,
        },
    )
    .expect("trade resumes after lifting embargo");
    let offer2 = game.trade_offers[0].id;
    game.apply(&theater, CORVA, AcceptTrade { offer: offer2 })
        .unwrap();
    let ag_id = game.trade_agreements[0].id;
    // Unauthorized third party cannot cancel agreement.
    let before_cancel = game.clone();
    assert!(
        game.apply(&theater, ALDER, CancelTrade { agreement: ag_id })
            .is_err()
    );
    assert_eq!(game, before_cancel);
    game.apply(&theater, BARROW, CancelTrade { agreement: ag_id })
        .expect("party cancels agreement");
    assert!(game.trade_agreements.is_empty());
    assert_eq!(
        DiplomaticCampaign::load(&theater, &game.encode()),
        Some(game)
    );
}

#[test]
fn simultaneous_trade_offers_conserve_goods_regardless_of_submission_order() {
    let theater = Theater::three_valleys().unwrap();
    let mut base = DiplomaticCampaign::new(&theater, 4, ALDER);
    // At H0 every country has 2 steel and 2 cloth in reserve; Alder sends two
    // 2-cloth offers (total 4 > 2 available) so only one can succeed.
    assert_eq!(base.good_stock(ALDER, TradeGood::Cloth), 2);
    assert_eq!(base.good_stock(BARROW, TradeGood::Steel), 2);
    assert!(base.good_stock(CORVA, TradeGood::Supplies) >= 10);

    base.apply(
        &theater,
        ALDER,
        ProposeTrade {
            to: BARROW,
            give_good: TradeGood::Cloth,
            give_amount: 2,
            want_good: TradeGood::Steel,
            want_amount: 2,
        },
    )
    .unwrap();
    base.apply(
        &theater,
        ALDER,
        ProposeTrade {
            to: CORVA,
            give_good: TradeGood::Cloth,
            give_amount: 2,
            want_good: TradeGood::Supplies,
            want_amount: 10,
        },
    )
    .unwrap();
    let offer_b = base.trade_offers[0].id;
    let offer_c = base.trade_offers[1].id;

    let total_steel: u32 = base.countries.values().map(|c| c.industry.steel).sum();
    let total_cloth: u32 = base.countries.values().map(|c| c.industry.cloth).sum();
    let total_supplies: u32 = base.countries.values().map(|c| c.stock).sum();

    let mut order_bc = base.clone();
    let res_bc = order_bc.apply_simultaneous(
        &theater,
        &[
            (BARROW, AcceptTrade { offer: offer_b }),
            (CORVA, AcceptTrade { offer: offer_c }),
        ],
    );
    let mut order_cb = base;
    let res_cb = order_cb.apply_simultaneous(
        &theater,
        &[
            (CORVA, AcceptTrade { offer: offer_c }),
            (BARROW, AcceptTrade { offer: offer_b }),
        ],
    );

    assert_eq!(
        order_bc, order_cb,
        "simultaneous resolution must be order-independent"
    );
    // Barrow (CountryId 2) resolves before Corva (CountryId 3), so Barrow succeeds
    // and Corva fails cleanly due to insufficient remaining cloth on Alder.
    assert!(res_bc[0].is_ok());
    assert!(res_bc[1].is_err());
    assert!(res_cb[1].is_ok());
    assert!(res_cb[0].is_err());
    assert_eq!(order_bc.trade_agreements.len(), 1);
    assert_eq!(
        order_bc
            .countries
            .values()
            .map(|c| c.industry.steel)
            .sum::<u32>(),
        total_steel
    );
    assert_eq!(
        order_bc
            .countries
            .values()
            .map(|c| c.industry.cloth)
            .sum::<u32>(),
        total_cloth
    );
    assert_eq!(
        order_bc.countries.values().map(|c| c.stock).sum::<u32>(),
        total_supplies
    );
}

#[test]
fn neutral_territory_allied_supply_captured_depot_and_interrupted_trade() {
    let theater = Theater::three_valleys().unwrap();
    let mut game = DiplomaticCampaign::new(&theater, 4, ALDER);

    // 1. Neutral territory blocks movement and supply.
    assert!(!game.can_enter(ALDER, SALTFORT));
    assert!(
        game.preview_move(&theater, ALDER, A1, SALTFORT).is_err(),
        "cannot enter neutral Barrow territory"
    );

    // 2. Establish an active trade agreement between Barrow and Corva first.
    game.apply(
        &theater,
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
    let trade_id = game.trade_offers[0].id;
    game.apply(&theater, CORVA, AcceptTrade { offer: trade_id })
        .unwrap();
    assert_eq!(game.trade_agreements.len(), 1);

    // 3. Alder declares war on Corva alone (Barrow stays neutral!).
    // Corva's depot is Ironhold (300); Barrow & Corva are still at peace.
    game.apply(&theater, ALDER, DeclareWar { target: CORVA })
        .unwrap();
    assert!(!game.at_war(BARROW, CORVA));

    // C2 leaves Redvale for Highgate (1h Urban) before A1 reaches Redvale (2h)
    // and pushes on to Ironhold Depot via the 1h rail.
    game.apply(
        &theater,
        CORVA,
        Move {
            unit: C2,
            target: HIGHGATE,
        },
    )
    .unwrap();
    game.apply(
        &theater,
        ALDER,
        Move {
            unit: A1,
            target: IRONHOLD,
        },
    )
    .unwrap();
    for _ in 0..6 {
        game.tick(&theater);
        if game.controller(IRONHOLD) == Some(ALDER) {
            break;
        }
    }
    assert_eq!(game.owner(IRONHOLD), CORVA);
    assert_eq!(game.controller(IRONHOLD), Some(ALDER));

    // Captured depot cuts Corva's supply, stops Corva's political income, and
    // interrupts Corva's trade route with neutral Barrow with zero partial transfer.
    let forecast = game.forecast(&theater);
    assert_eq!(forecast[&C1].received, 0);
    assert!(forecast[&C1].reason.contains("depot"));
    assert!(!game.has_trade_route(&theater, BARROW, CORVA));

    let corva_pc_before = game.country_state(CORVA).unwrap().political;
    let c1_strength_before = game.unit(C1).unwrap().strength;
    let transfers_before = game.trade_agreements[0].transfers;
    for _ in 0..3 {
        game.tick(&theater);
    }
    assert_eq!(
        game.country_state(CORVA).unwrap().political,
        corva_pc_before,
        "lost depot must halt political capital generation"
    );
    assert_eq!(
        game.trade_agreements[0].transfers, transfers_before,
        "interrupted trade must perform zero transfers"
    );
    assert!(game.trade_agreements[0].last_status.contains("Interrupted"));
    assert!(
        game.unit(C1).unwrap().strength < c1_strength_before,
        "encircled brigade must suffer isolation attrition after 3 shifts"
    );

    // 4. Allied supply bypass: ally Alder with Barrow and cut Westmarch (130),
    // verifying Alder's A1 at Redvale/Ironhold can draw supply via Barrow's Saltford!
    let mut bypass = DiplomaticCampaign::new(&theater, 4, ALDER);
    bypass
        .apply(&theater, ALDER, ProposeAlliance { target: BARROW })
        .unwrap();
    let ap = bypass.alliance_proposals[0].id;
    bypass
        .apply(&theater, BARROW, AcceptAlliance { proposal: ap })
        .unwrap();
    bypass
        .apply(&theater, ALDER, DeclareWar { target: CORVA })
        .unwrap();
    // Simulate Corva occupying Westmarch (130) & Alder Ridge (140) so Alder's direct
    // corridor is broken, while allied Barrow holds Mossbrook (210)->Low Bridge (220)->Saltford (240).
    bypass.controllers.insert(WESTMARCH, Some(CORVA));
    bypass.controllers.insert(ProvinceId(140), Some(CORVA));
    let route = bypass
        .supply_path(&theater, ALDER, REDVALE)
        .expect("allied Barrow corridor must supply Alder's assault on Redvale");
    assert!(
        route.contains(&SALTFORT),
        "supply detour should transit allied Saltford: {route:?}"
    );
}

#[test]
fn occupied_production_yields_less_than_legal_ownership_and_recapture_invalidates_peace() {
    let theater = Theater::three_valleys().unwrap();
    let mut game = ally_fight_and_occupy(&theater);
    let war_id = *game.wars.keys().next().unwrap();

    // Redvale (340) is Plains (1 steel, 1 cloth). During occupation by Alder:
    // Corva lost Redvale's yield; Alder owns 5 provinces (3 steel, 3 cloth, 2 recruits)
    // plus 1 occupied Plains (1/2 = 0 bonus steel/cloth, 0 extra recruits).
    game.tick(&theater);
    let alder_occupied_shift = game.country_state(ALDER).unwrap().industry.last;
    let corva_lost_shift = game.country_state(CORVA).unwrap().industry.last;
    assert_eq!(alder_occupied_shift.steel, 3);
    assert_eq!(alder_occupied_shift.cloth, 3);
    assert_eq!(alder_occupied_shift.recruits, 2);
    // Corva normally gets 4 steel, 1 cloth, 2 recruits; losing Redvale drops cloth to 0 and steel to 3.
    assert_eq!(corva_lost_shift.steel, 3);
    assert_eq!(corva_lost_shift.cloth, 0);

    // Propose peace transferring Redvale to Alder, then test stale peace rejection
    // if Corva recaptures Redvale before accepting.
    let mut stale = game.clone();
    stale
        .apply(
            &theater,
            ALDER,
            ProposePeace {
                war: war_id,
                to: CORVA,
                terms: vec![TerritoryTerm::Transfer {
                    province: REDVALE,
                    to: ALDER,
                }],
                truce_hours: 12,
            },
        )
        .unwrap();
    let prop_id = stale.peace_proposals[0].id;
    stale.controllers.insert(REDVALE, Some(CORVA));
    let before_stale = stale.clone();
    assert!(
        stale
            .apply(&theater, CORVA, AcceptPeace { proposal: prop_id })
            .is_err(),
        "peace transferring recaptured province must be rejected"
    );
    assert_eq!(stale, before_stale);

    // Settle transfer legitimately and verify Alder now gets full production + extra recruit (6 owned / 2 = 3)!
    game.apply(
        &theater,
        ALDER,
        ProposePeace {
            war: war_id,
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
    game.apply(&theater, CORVA, AcceptPeace { proposal: prop })
        .unwrap();
    game.tick(&theater);
    let alder_annexed_shift = game.country_state(ALDER).unwrap().industry.last;
    assert_eq!(alder_annexed_shift.steel, 4);
    assert_eq!(alder_annexed_shift.cloth, 4);
    assert_eq!(alder_annexed_shift.recruits, 3);
}

#[test]
fn coalition_combat_is_order_independent_and_liberation_restores_legal_owner() {
    let theater = Theater::three_valleys().unwrap();
    let mut game = DiplomaticCampaign::new(&theater, 4, ALDER);
    game.apply(&theater, ALDER, ProposeAlliance { target: BARROW })
        .unwrap();
    let ap = game.alliance_proposals[0].id;
    game.apply(&theater, BARROW, AcceptAlliance { proposal: ap })
        .unwrap();
    game.apply(&theater, ALDER, DeclareWar { target: CORVA })
        .unwrap();
    game.apply(
        &theater,
        ALDER,
        Move {
            unit: A1,
            target: REDVALE,
        },
    )
    .unwrap();
    game.apply(
        &theater,
        BARROW,
        Move {
            unit: B2,
            target: REDVALE,
        },
    )
    .unwrap();

    let mut reversed = game.clone();
    reversed.units.reverse();
    for _ in 0..3 {
        game.tick(&theater);
        reversed.tick(&theater);
        assert_eq!(game, reversed, "combat must be independent of unit order");
    }
    assert_eq!(game.battles.len(), 1);
    assert!(game.battles[0].power.contains_key(&ALDER));
    assert!(game.battles[0].power.contains_key(&BARROW));
    assert!(game.battles[0].power.contains_key(&CORVA));

    // Liberation: if Corva occupies Alder's Westmarch and ally Barrow reclaims it,
    // control returns to Alder (legal owner), not Barrow.
    let mut lib = DiplomaticCampaign::new(&theater, 4, ALDER);
    lib.apply(&theater, ALDER, ProposeAlliance { target: BARROW })
        .unwrap();
    let ap2 = lib.alliance_proposals[0].id;
    lib.apply(&theater, BARROW, AcceptAlliance { proposal: ap2 })
        .unwrap();
    lib.apply(&theater, ALDER, DeclareWar { target: CORVA })
        .unwrap();
    lib.controllers.insert(WESTMARCH, Some(CORVA));
    lib.units.iter_mut().find(|u| u.id == A1).unwrap().at = ProvinceId(100);
    lib.apply(
        &theater,
        BARROW,
        Move {
            unit: B2,
            target: WESTMARCH,
        },
    )
    .unwrap();
    for _ in 0..3 {
        lib.tick(&theater);
    }
    assert_eq!(lib.owner(WESTMARCH), ALDER);
    assert_eq!(
        lib.controller(WESTMARCH),
        Some(ALDER),
        "allied liberation must restore legal owner"
    );
}

#[test]
fn neutral_territory_cannot_be_settled_and_depot_relocates_if_transferred() {
    let theater = Theater::three_valleys().unwrap();
    let mut game = DiplomaticCampaign::new(&theater, 4, ALDER);
    // Alder fights Corva while Barrow remains neutral.
    game.apply(&theater, ALDER, DeclareWar { target: CORVA })
        .unwrap();
    let war_id = *game.wars.keys().next().unwrap();

    // Reject settling neutral Barrow's province in an Alder-Corva war.
    assert!(
        game.apply(
            &theater,
            ALDER,
            ProposePeace {
                war: war_id,
                to: CORVA,
                terms: vec![TerritoryTerm::Return(SALTFORT)],
                truce_hours: 12,
            },
        )
        .is_err()
    );

    // C2 leaves Redvale for Highgate (1h Urban) so A1 advances cleanly into Ironhold (300).
    // When Ironhold is transferred in peace, Corva's depot relocates to its lowest-ID owned province (310).
    game.apply(
        &theater,
        CORVA,
        Move {
            unit: C2,
            target: HIGHGATE,
        },
    )
    .unwrap();
    game.apply(
        &theater,
        ALDER,
        Move {
            unit: A1,
            target: IRONHOLD,
        },
    )
    .unwrap();
    for _ in 0..6 {
        game.tick(&theater);
        if game.controller(IRONHOLD) == Some(ALDER) {
            break;
        }
    }
    assert_eq!(game.controller(IRONHOLD), Some(ALDER));
    game.apply(
        &theater,
        ALDER,
        ProposePeace {
            war: war_id,
            to: CORVA,
            terms: vec![TerritoryTerm::Transfer {
                province: IRONHOLD,
                to: ALDER,
            }],
            truce_hours: 12,
        },
    )
    .unwrap();
    let prop = game.peace_proposals[0].id;
    game.apply(&theater, CORVA, AcceptPeace { proposal: prop })
        .unwrap();
    assert_eq!(game.owner(IRONHOLD), ALDER);
    assert_eq!(game.depot(CORVA), ProvinceId(310));
    assert_eq!(game.owner(game.depot(CORVA)), CORVA);
    assert!(game.all_units_legal());
    assert_eq!(
        DiplomaticCampaign::load(&theater, &game.encode()),
        Some(game)
    );
}

#[test]
fn ai_participates_legally_with_visible_state_and_replays_cleanly() {
    use frontier::diplomacy::ai;

    let theater = Theater::three_valleys().unwrap();
    let mut game = DiplomaticCampaign::new(&theater, 4, ALDER);

    // Visible state invariance: reversing units and altering seed must not alter AI actions.
    game.apply(&theater, ALDER, ProposeAlliance { target: BARROW })
        .unwrap();
    let decisions = ai::decide(&theater, &game, BARROW);
    let mut altered = game.clone();
    altered.units.reverse();
    altered.seed = 999_999;
    assert_eq!(ai::decide(&theater, &altered, BARROW), decisions);

    // Run a full live session where player Alder allies with AI Barrow, fights AI Corva,
    // coordinates A1+A2 to occupy Redvale while AI Barrow presses the southern front,
    // proposes peace, and AI Corva evaluates and ratifies it.
    for action in ai::decide(&theater, &game, BARROW) {
        game.apply(&theater, BARROW, action).unwrap();
    }
    assert!(
        game.are_allied(ALDER, BARROW),
        "AI Barrow should accept alliance"
    );

    game.apply(&theater, ALDER, DeclareWar { target: CORVA })
        .unwrap();

    for _ in 0..14 {
        // Player Alder rallies both brigades onto Redvale whenever idle (e.g. after a border skirmish).
        let idle_alder: Vec<UnitId> = game
            .units
            .iter()
            .filter(|u| u.owner == ALDER && u.strength > 0 && u.path.is_empty() && u.at != REDVALE)
            .map(|u| u.id)
            .collect();
        for uid in idle_alder {
            let _ = game.apply(
                &theater,
                ALDER,
                Move {
                    unit: uid,
                    target: REDVALE,
                },
            );
        }
        for cpu in [BARROW, CORVA] {
            for action in ai::decide(&theater, &game, cpu) {
                game.apply(&theater, cpu, action).unwrap();
            }
        }
        game.tick(&theater);
        if game.controller(REDVALE) == Some(ALDER) && game.hour >= 3 {
            break;
        }
    }
    assert_eq!(game.controller(REDVALE), Some(ALDER));
    assert!(
        game.country_state(BARROW).unwrap().changes > 0,
        "AI ally Barrow must actively participate in the war"
    );

    let war_id = *game.wars.keys().next().unwrap();
    game.apply(
        &theater,
        ALDER,
        ProposePeace {
            war: war_id,
            to: CORVA,
            terms: vec![TerritoryTerm::Transfer {
                province: REDVALE,
                to: ALDER,
            }],
            truce_hours: 12,
        },
    )
    .unwrap();
    for action in ai::decide(&theater, &game, CORVA) {
        game.apply(&theater, CORVA, action).unwrap();
    }
    assert!(
        game.wars.is_empty(),
        "outnumbered AI Corva should accept peace"
    );
    assert_eq!(game.owner(REDVALE), ALDER);
    assert_eq!(game.controller(REDVALE), Some(ALDER));
    assert!(game.all_units_legal());
    assert_eq!(
        DiplomaticCampaign::load(&theater, &game.encode()),
        Some(game)
    );
}

#[test]
fn theater_validation_rejects_broken_json_and_reordering_is_safe() {
    let raw: serde_json::Value =
        serde_json::from_str(include_str!("../scenarios/three_valleys.json")).unwrap();
    let mut reordered = raw.clone();
    for key in ["countries", "provinces", "links", "rails", "units"] {
        reordered[key].as_array_mut().unwrap().reverse();
    }
    let original = Theater::three_valleys().unwrap();
    let parsed = Theater::from_json(&reordered.to_string()).unwrap();
    assert_eq!(original.countries(), parsed.countries());
    assert_eq!(original.provinces(), parsed.provinces());
    assert_eq!(original.units(), parsed.units());
    for p in original.provinces() {
        assert_eq!(original.neighbors(p.id), parsed.neighbors(p.id));
    }

    // Reject duplicate country ID.
    let mut dup_country = raw.clone();
    dup_country["countries"][1]["id"] = dup_country["countries"][0]["id"].clone();
    assert!(Theater::from_json(&dup_country.to_string()).is_err());

    // Reject unknown province owner.
    let mut bad_owner = raw.clone();
    bad_owner["provinces"][0]["owner"] = serde_json::json!(999);
    assert!(Theater::from_json(&bad_owner.to_string()).is_err());

    // Reject depot not owned by country.
    let mut bad_depot = raw;
    bad_depot["countries"][0]["depot"] = serde_json::json!(200);
    assert!(Theater::from_json(&bad_depot.to_string()).is_err());
    assert_ne!(B1, C1);
    assert_ne!(C2, A1);
}
