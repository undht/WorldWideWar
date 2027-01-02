//! Visible-information, legal-order AI for multi-country diplomacy campaigns.
//! Uses only public map, economy, diplomatic and formation state, and submits
//! the exact same `DiplomacyAction`s available to a human player.
use super::{
    ALLIANCE_COST, AirMissionKind, AirMissionOrder, AirZone, CONVOY_BUILD_PC, CONVOY_BUILD_STEEL,
    CountryId, DEFAULT_TRUCE_HOURS, DiplomacyAction, DiplomaticCampaign, IntelView, PolicyKind,
    RECON_COST_PC, REQUISITION_COST, SeaLaneId, TerritoryTerm, Theater, TradeGood,
    WAR_ECONOMY_COST,
};
use crate::{
    industry::{IndustryOrder, Product},
    staff::Technology,
    world::ProvinceId,
};
use std::collections::{BTreeMap, BTreeSet};

/// Produce a deterministic sequence of legal commands for `actor` at the
/// current hour using only public state (and strictly `IntelView` in v7).
pub fn decide(
    theater: &Theater,
    game: &DiplomaticCampaign,
    actor: CountryId,
) -> Vec<DiplomacyAction> {
    if game.hour >= game.end_hour {
        return Vec::new();
    }
    if game.intel.is_some() {
        let view = IntelView::from_campaign(theater, game, actor);
        return decide_with_intel(theater, &view);
    }
    let Some(state) = game.country_state(actor) else {
        return Vec::new();
    };

    let mut actions = Vec::new();
    let mut simulated = game.clone();

    let mut push_legal = |act: DiplomacyAction, sim: &mut DiplomaticCampaign| {
        if sim.apply(theater, actor, act.clone()).is_ok() {
            actions.push(act);
        }
    };

    // 1. Evaluate incoming peace proposals.
    let incoming_peace: Vec<_> = simulated
        .peace_proposals
        .iter()
        .filter(|p| p.recipient == actor)
        .cloned()
        .collect();
    for prop in incoming_peace {
        let should_accept = evaluate_peace(&simulated, actor, &prop);
        let act = if should_accept {
            DiplomacyAction::AcceptPeace { proposal: prop.id }
        } else {
            DiplomacyAction::RejectPeace { proposal: prop.id }
        };
        push_legal(act, &mut simulated);
    }

    // 2. Evaluate incoming alliance proposals.
    let incoming_alliances: Vec<_> = simulated
        .alliance_proposals
        .iter()
        .filter(|p| p.to == actor)
        .cloned()
        .collect();
    for prop in incoming_alliances {
        let accept = !simulated.embargoed(actor, prop.from)
            && !simulated.at_war(actor, prop.from)
            && (simulated.wars.is_empty()
                || simulated
                    .wars
                    .values()
                    .any(|w| w.contains(actor) && !w.opposing(actor, prop.from)));
        let act = if accept {
            DiplomacyAction::AcceptAlliance { proposal: prop.id }
        } else {
            DiplomacyAction::RejectAlliance { proposal: prop.id }
        };
        push_legal(act, &mut simulated);
    }

    // 3. Evaluate incoming trade offers (accept fair deals addressing a need).
    let incoming_trades: Vec<_> = simulated
        .trade_offers
        .iter()
        .filter(|o| o.to == actor)
        .cloned()
        .collect();
    for offer in incoming_trades {
        let my_give_stock = simulated.good_stock(actor, offer.want_good);
        let my_want_stock = simulated.good_stock(actor, offer.give_good);
        let fair = offer.want_amount <= offer.give_amount.saturating_mul(2)
            && my_give_stock >= offer.want_amount
            && (my_want_stock <= my_give_stock || offer.give_amount >= offer.want_amount);
        let act = if fair {
            DiplomacyAction::AcceptTrade { offer: offer.id }
        } else {
            DiplomacyAction::RejectTrade { offer: offer.id }
        };
        push_legal(act, &mut simulated);
    }

    // 4. Politics & domestic economy.
    let cur = simulated.country_state(actor).unwrap().clone();
    if !cur.war_economy && cur.political >= WAR_ECONOMY_COST {
        push_legal(
            DiplomacyAction::EnactPolicy(PolicyKind::WarEconomy),
            &mut simulated,
        );
    } else if cur.requisition_cooldown == 0
        && cur.political >= REQUISITION_COST
        && (cur.stock < 180 || (cur.industry.steel == 0 && cur.industry.cloth == 0))
    {
        push_legal(
            DiplomacyAction::EnactPolicy(PolicyKind::RequisitionSupplies),
            &mut simulated,
        );
    }

    // Balance industry priority & research.
    let priority_change = {
        let cur = simulated.country_state(actor).unwrap();
        let need = if cur.industry.rifles < cur.industry.kits {
            Product::Rifles
        } else {
            Product::Kits
        };
        (cur.industry.rifles != cur.industry.kits && need != cur.industry.priority).then_some(need)
    };
    if let Some(need) = priority_change {
        push_legal(
            DiplomacyAction::Industry(IndustryOrder::Prioritize(need)),
            &mut simulated,
        );
    }
    if simulated
        .country_state(actor)
        .unwrap()
        .staff
        .research
        .is_none()
    {
        let under_attack = simulated
            .wars
            .values()
            .any(|w| w.defenders.contains(&actor));
        let tech = if under_attack {
            Technology::Works
        } else {
            Technology::Radios
        };
        if simulated.hour + tech.duration() < simulated.end_hour {
            push_legal(DiplomacyAction::Research(tech), &mut simulated);
        }
    }

    // 5. Proactive trade: if we have surplus steel or cloth and lack the other,
    // offer a 1-for-1 trade to a peaceful partner with the complementary stock.
    let has_active_or_pending_trade = simulated
        .trade_agreements
        .iter()
        .any(|a| a.from == actor || a.to == actor)
        || simulated
            .trade_offers
            .iter()
            .any(|o| o.from == actor || o.to == actor);
    if !has_active_or_pending_trade && simulated.hour > 0 {
        let steel = simulated.good_stock(actor, TradeGood::Steel);
        let cloth = simulated.good_stock(actor, TradeGood::Cloth);
        let desired = if steel >= 3 && cloth == 0 {
            Some((TradeGood::Steel, TradeGood::Cloth))
        } else if cloth >= 3 && steel == 0 {
            Some((TradeGood::Cloth, TradeGood::Steel))
        } else {
            None
        };
        if let Some((give_good, want_good)) = desired {
            let partner = theater.countries().iter().map(|c| c.id).find(|&other| {
                other != actor
                    && simulated.has_trade_route(theater, actor, other)
                    && simulated.good_stock(other, want_good) >= 2
            });
            if let Some(to) = partner {
                push_legal(
                    DiplomacyAction::ProposeTrade {
                        to,
                        give_good,
                        give_amount: 1,
                        want_good,
                        want_amount: 1,
                    },
                    &mut simulated,
                );
            }
        }
    }

    // 6. Proactive alliance when at war alone and a neutral neighbor exists.
    let at_war_now = simulated.wars.values().any(|w| w.contains(actor));
    if at_war_now
        && simulated.hour.is_multiple_of(12)
        && simulated.alliance_of(actor).is_none()
        && simulated.country_state(actor).unwrap().political >= ALLIANCE_COST
        && !simulated
            .alliance_proposals
            .iter()
            .any(|p| p.from == actor || p.to == actor)
        && let Some(candidate) = theater.countries().iter().map(|c| c.id).find(|&other| {
            other != actor
                && !simulated.at_war(actor, other)
                && !simulated.embargoed(actor, other)
                && simulated.alliance_of(other).is_none()
        })
    {
        push_legal(
            DiplomacyAction::ProposeAlliance { target: candidate },
            &mut simulated,
        );
    }

    // 7. Proactive peace proposal if we are a war leader winning decisively.
    if at_war_now {
        let wars: Vec<_> = simulated
            .wars
            .values()
            .filter(|w| w.leader_attacker == actor || w.leader_defender == actor)
            .cloned()
            .collect();
        for war in wars {
            if simulated
                .peace_proposals
                .iter()
                .any(|p| p.war_id == war.id && p.proposer == actor)
            {
                continue;
            }
            let occupied_by_me: Vec<ProvinceId> = simulated
                .occupied_in_war(war.id)
                .into_iter()
                .filter(|&(_, _, occ)| occ == actor)
                .map(|(p, _, _)| p)
                .collect();
            if occupied_by_me.len() >= 2 && simulated.hour >= war.started_hour + 10 {
                let target_enemy = if war.attackers.contains(&actor) {
                    war.defenders.iter().next().copied()
                } else {
                    war.attackers.iter().next().copied()
                };
                if let Some(to) = target_enemy {
                    let terms: Vec<_> = occupied_by_me
                        .into_iter()
                        .take(2)
                        .map(|province| TerritoryTerm::Transfer {
                            province,
                            to: actor,
                        })
                        .collect();
                    push_legal(
                        DiplomacyAction::ProposePeace {
                            war: war.id,
                            to,
                            terms,
                            truce_hours: DEFAULT_TRUCE_HOURS,
                        },
                        &mut simulated,
                    );
                }
            }
        }
    }

    // 8. Maritime and air operations (escorts, raiders, air missions, convoys)
    // using only visible public map, lane, and unit state.
    if simulated.maritime.is_some() {
        plan_maritime(theater, &mut simulated, actor, at_war_now, &mut actions);
    }

    // 9. Military orders (relief first, then recapturing own territory, then
    // pressing enemy border provinces). Only operates when at war.
    if at_war_now {
        plan_military(theater, &mut simulated, actor, &mut actions);
    }

    let _ = state;
    actions
}

fn evaluate_peace(
    game: &DiplomaticCampaign,
    actor: CountryId,
    prop: &super::PeaceProposal,
) -> bool {
    let Some(war) = game.wars.get(&prop.war_id) else {
        return false;
    };
    let my_side_strength: u32 = game
        .units
        .iter()
        .filter(|u| war.same_side(actor, u.owner))
        .map(|u| u.strength)
        .sum();
    let enemy_strength: u32 = game
        .units
        .iter()
        .filter(|u| war.opposing(actor, u.owner))
        .map(|u| u.strength)
        .sum();
    let my_lost_provinces = game
        .owners
        .iter()
        .filter(|&(p, &o)| o == actor && game.controller(*p) != Some(actor))
        .count();
    let my_depot_lost = game.controller(game.depot(actor)) != Some(actor);
    let loses_territory = prop.terms.iter().any(
        |t| matches!(t, TerritoryTerm::Transfer { province, .. } if game.owner(*province) == actor),
    );
    if !loses_territory {
        // Pure return/status-quo: accept if we aren't clearly dominating.
        return my_lost_provinces > 0 || my_side_strength <= enemy_strength + 15;
    }
    // Conceding occupied territory: accept if depot is lost, outnumbered/beaten,
    // or opponent already occupies our province(s) with superior coalition strength.
    my_depot_lost
        || my_side_strength < enemy_strength
        || (my_lost_provinces >= 2 && my_side_strength <= enemy_strength + 10)
}

fn plan_maritime(
    theater: &Theater,
    game: &mut DiplomaticCampaign,
    actor: CountryId,
    at_war_now: bool,
    actions: &mut Vec<DiplomacyAction>,
) {
    let Some(mc) = game.maritime_country(actor).cloned() else {
        return;
    };
    let cs = game.country_state(actor).unwrap().clone();

    // 1. Rebuild merchant convoys if pool runs low.
    if mc.convoys < 6 && cs.industry.steel >= CONVOY_BUILD_STEEL && cs.political >= CONVOY_BUILD_PC
    {
        let act = DiplomacyAction::BuildConvoys;
        if game.apply(theater, actor, act.clone()).is_ok() {
            actions.push(act);
        }
    }

    // 2. Identify own active supply sea lanes and enemy sea supply lanes from
    // strictly visible supply paths, unit positions and coastal control.
    let mut my_sea_lanes: BTreeSet<SeaLaneId> = BTreeSet::new();
    let mut enemy_sea_lanes: BTreeMap<SeaLaneId, u32> = BTreeMap::new();
    let mut cas_targets: BTreeMap<ProvinceId, u32> = BTreeMap::new();

    for u in &game.units {
        if u.strength == 0 {
            continue;
        }
        if game.are_allied(actor, u.owner) {
            for p in u.supply.path.windows(2) {
                if let Some(lane) = theater.sea_lane_between(p[0], p[1]) {
                    my_sea_lanes.insert(lane.id);
                }
            }
            if let Some(lane_id) = u.sea_transit {
                my_sea_lanes.insert(lane_id);
            }
            if u.owner == actor {
                if let Some(&next) = u.path.first()
                    && let Some(lane) = theater.sea_lane_between(u.at, next)
                {
                    my_sea_lanes.insert(lane.id);
                }
                if let Some(&dest) = u.path.last()
                    && !game
                        .controller(dest)
                        .is_some_and(|h| game.are_allied(actor, h))
                {
                    *cas_targets.entry(dest).or_insert(0) += 2;
                }
                // Defending province where enemy is also present.
                if game
                    .units
                    .iter()
                    .any(|o| o.strength > 0 && o.at == u.at && game.at_war(actor, o.owner))
                {
                    *cas_targets.entry(u.at).or_insert(0) += 3;
                }
            }
        } else if game.at_war(actor, u.owner) {
            for p in u.supply.path.windows(2) {
                if let Some(lane) = theater.sea_lane_between(p[0], p[1]) {
                    *enemy_sea_lanes.entry(lane.id).or_insert(0) += 3;
                }
            }
            if let Some(lane_id) = u.sea_transit {
                *enemy_sea_lanes.entry(lane_id).or_insert(0) += 3;
            }
            // Also detect enemy beachheads whose land route to depot is broken
            // and whose coastal endpoint connects across a sea lane.
            let enemy_depot = game.depot(u.owner);
            let land_connected = theater
                .route(enemy_depot, u.at, |_| true, |_| true)
                .is_some();
            if !land_connected {
                for lane in theater.sea_lanes() {
                    let [a, b] = lane.endpoints;
                    let touches_unit = a == u.at || b == u.at;
                    let both_enemy = game
                        .controller(a)
                        .is_some_and(|h| game.are_allied(u.owner, h))
                        && game
                            .controller(b)
                            .is_some_and(|h| game.are_allied(u.owner, h));
                    if touches_unit || both_enemy {
                        *enemy_sea_lanes.entry(lane.id).or_insert(0) += 2;
                    }
                }
            }
        }
    }

    // Check visible enemy naval/air orders threatening our sea lanes.
    let mut threat_on_lane: BTreeMap<SeaLaneId, (u32, u32)> = BTreeMap::new(); // (raider_pressure, air_pressure)
    if let Some(m) = &game.maritime {
        for (&other, omc) in &m.countries {
            if !game.at_war(actor, other) {
                continue;
            }
            for (&lane_id, &count) in &omc.raider_orders {
                threat_on_lane.entry(lane_id).or_default().0 += count * 3;
            }
            for (&zone, &order) in &omc.air_missions {
                if let AirZone::SeaLane(lane_id) = zone
                    && order.kind == AirMissionKind::Interdiction
                {
                    threat_on_lane.entry(lane_id).or_default().1 += order.wings * 3;
                }
            }
        }
    }

    let can_afford_ops = cs.stock >= 100 && game.controller(game.depot(actor)) == Some(actor);

    // 3. Desired naval escort allocation.
    let mut desired_escorts: BTreeMap<SeaLaneId, u32> = BTreeMap::new();
    if at_war_now && can_afford_ops {
        let mut left = mc.escorts;
        for &lane_id in &my_sea_lanes {
            if left == 0 {
                break;
            }
            let (raider_p, air_p) = threat_on_lane.get(&lane_id).copied().unwrap_or((0, 0));
            let total_p = raider_p + air_p;
            if total_p > 0 {
                let want = total_p.div_ceil(2).min(left);
                desired_escorts.insert(lane_id, want);
                left -= want;
            }
        }
    }

    // 4. Desired naval raider allocation against enemy sea supply lanes.
    let mut desired_raiders: BTreeMap<SeaLaneId, u32> = BTreeMap::new();
    if at_war_now && can_afford_ops && !enemy_sea_lanes.is_empty() {
        let mut ranked: Vec<(u32, SeaLaneId)> = enemy_sea_lanes
            .iter()
            .map(|(&l, &score)| (score, l))
            .collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let mut left = mc.raiders;
        for (_, lane_id) in ranked {
            if left == 0 {
                break;
            }
            let want = left.min(2);
            desired_raiders.insert(lane_id, want);
            left -= want;
        }
    }

    // 5. Desired air wing allocation: air cover over threatened own lanes,
    // interdiction over enemy supply lanes, then CAS over active front.
    let mut desired_air: BTreeMap<AirZone, AirMissionOrder> = BTreeMap::new();
    if at_war_now && can_afford_ops {
        let mut left = mc.air_wings;
        for &lane_id in &my_sea_lanes {
            if left == 0 {
                break;
            }
            let (_, air_p) = threat_on_lane.get(&lane_id).copied().unwrap_or((0, 0));
            if air_p > 0 {
                let want = air_p.div_ceil(2).min(left).min(2);
                desired_air.insert(
                    AirZone::SeaLane(lane_id),
                    AirMissionOrder {
                        kind: AirMissionKind::AirSuperiority,
                        wings: want,
                    },
                );
                left -= want;
            }
        }
        if left > 0 && !enemy_sea_lanes.is_empty() {
            let mut ranked: Vec<(u32, SeaLaneId)> = enemy_sea_lanes
                .iter()
                .map(|(&l, &score)| (score, l))
                .collect();
            ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            for (_, lane_id) in ranked {
                if left == 0 {
                    break;
                }
                let zone = AirZone::SeaLane(lane_id);
                if desired_air.contains_key(&zone) {
                    continue;
                }
                let want = left.min(1);
                desired_air.insert(
                    zone,
                    AirMissionOrder {
                        kind: AirMissionKind::Interdiction,
                        wings: want,
                    },
                );
                left -= want;
            }
        }
        if left > 0 && !cas_targets.is_empty() {
            let mut ranked: Vec<(u32, ProvinceId)> =
                cas_targets.iter().map(|(&p, &s)| (s, p)).collect();
            ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            for (_, prov) in ranked {
                if left == 0 {
                    break;
                }
                let want = left.min(2);
                desired_air.insert(
                    AirZone::Province(prov),
                    AirMissionOrder {
                        kind: AirMissionKind::CloseAirSupport,
                        wings: want,
                    },
                );
                left -= want;
            }
        }
    }

    // Apply diffs: clear removed orders first so asset caps are never transiently exceeded.
    let mut escort_lanes: BTreeSet<SeaLaneId> = mc.escort_orders.keys().copied().collect();
    escort_lanes.extend(desired_escorts.keys().copied());
    for lane in escort_lanes.iter().copied() {
        let cur = mc.escort_orders.get(&lane).copied().unwrap_or(0);
        let want = desired_escorts.get(&lane).copied().unwrap_or(0);
        if want < cur {
            let act = DiplomacyAction::AssignEscorts { lane, count: want };
            if game.apply(theater, actor, act.clone()).is_ok() {
                actions.push(act);
            }
        }
    }
    for lane in escort_lanes {
        let cur = mc.escort_orders.get(&lane).copied().unwrap_or(0);
        let want = desired_escorts.get(&lane).copied().unwrap_or(0);
        if want > cur {
            let act = DiplomacyAction::AssignEscorts { lane, count: want };
            if game.apply(theater, actor, act.clone()).is_ok() {
                actions.push(act);
            }
        }
    }

    let mut raider_lanes: BTreeSet<SeaLaneId> = mc.raider_orders.keys().copied().collect();
    raider_lanes.extend(desired_raiders.keys().copied());
    for lane in raider_lanes.iter().copied() {
        let cur = mc.raider_orders.get(&lane).copied().unwrap_or(0);
        let want = desired_raiders.get(&lane).copied().unwrap_or(0);
        if want < cur {
            let act = DiplomacyAction::AssignRaiders { lane, count: want };
            if game.apply(theater, actor, act.clone()).is_ok() {
                actions.push(act);
            }
        }
    }
    for lane in raider_lanes {
        let cur = mc.raider_orders.get(&lane).copied().unwrap_or(0);
        let want = desired_raiders.get(&lane).copied().unwrap_or(0);
        if want > cur {
            let act = DiplomacyAction::AssignRaiders { lane, count: want };
            if game.apply(theater, actor, act.clone()).is_ok() {
                actions.push(act);
            }
        }
    }

    let mut air_zones: BTreeSet<AirZone> = mc.air_missions.keys().copied().collect();
    air_zones.extend(desired_air.keys().copied());
    for zone in air_zones.iter().copied() {
        let cur = mc.air_missions.get(&zone).copied();
        let want = desired_air.get(&zone).copied();
        let cur_wings = cur.map_or(0, |o| o.wings);
        let want_wings = want.map_or(0, |o| o.wings);
        if want_wings < cur_wings {
            let kind = want
                .or(cur)
                .map_or(AirMissionKind::AirSuperiority, |o| o.kind);
            let act = DiplomacyAction::AssignAirMission {
                zone,
                kind,
                wings: want_wings,
            };
            if game.apply(theater, actor, act.clone()).is_ok() {
                actions.push(act);
            }
        }
    }
    for zone in air_zones {
        let cur = mc.air_missions.get(&zone).copied();
        let want = desired_air.get(&zone).copied();
        if cur != want
            && let Some(order) = want
        {
            let act = DiplomacyAction::AssignAirMission {
                zone,
                kind: order.kind,
                wings: order.wings,
            };
            if game.apply(theater, actor, act.clone()).is_ok() {
                actions.push(act);
            }
        }
    }
}

fn plan_military(
    theater: &Theater,
    game: &mut DiplomaticCampaign,
    actor: CountryId,
    actions: &mut Vec<DiplomacyAction>,
) {
    let mut my_units: Vec<_> = game
        .units
        .iter()
        .filter(|u| u.owner == actor && u.strength > 0)
        .map(|u| (u.id, u.at, u.path.clone()))
        .collect();
    my_units.sort_unstable_by_key(|(id, _, _)| *id);

    // Check if any brigade is cut off from depot; send a connected idle unit to relieve it.
    let relief_needed = my_units
        .iter()
        .filter_map(|&(uid, at, _)| {
            let cut = game.relief_target(theater, actor, at)?;
            Some((uid, cut))
        })
        .min();

    let mut assigned = std::collections::BTreeSet::new();
    if let Some((_, gap)) = relief_needed {
        let already_relieving = my_units.iter().any(|(_, _, p)| p.contains(&gap));
        if !already_relieving
            && let Some((uid, _, _)) = my_units
                .iter()
                .filter(|(_, _, p)| p.is_empty())
                .filter_map(|&(uid, at, _)| {
                    let (_, eta) = game.preview_move(theater, actor, uid, gap).ok()?;
                    let isolated = game.supply_path(theater, actor, at).is_none();
                    (game.hour + eta <= game.end_hour).then_some((isolated, eta, uid))
                })
                .min()
                .map(|(_, _, uid)| (uid, (), ()))
        {
            let act = DiplomacyAction::Move {
                unit: uid,
                target: gap,
            };
            if game.apply(theater, actor, act.clone()).is_ok() {
                actions.push(act);
                assigned.insert(uid);
            }
        }
    }

    // Score candidate hostile targets (own lost depot > own lost province > enemy border > enemy depot).
    let depot = game.depot(actor);
    let mut targets: Vec<(u32, ProvinceId)> = Vec::new();
    for prov in theater.provinces() {
        let id = prov.id;
        let ctrl = game.controller(id);
        let hostile = match ctrl {
            Some(c) => game.at_war(actor, c),
            None => game.at_war(actor, game.owner(id)) || game.are_allied(actor, game.owner(id)),
        };
        if !hostile {
            continue;
        }
        let enemy_strength: u32 = game
            .units
            .iter()
            .filter(|u| u.strength > 0 && u.at == id && game.at_war(actor, u.owner))
            .map(|u| u.strength)
            .sum();
        let priority = if id == depot {
            0
        } else if game.owner(id) == actor {
            1
        } else if enemy_strength == 0 {
            2
        } else {
            3
        };
        targets.push((priority, id));
    }
    targets.sort_unstable();

    for (uid, _, path) in my_units {
        if !path.is_empty() || assigned.contains(&uid) {
            continue;
        }
        let best = targets
            .iter()
            .filter_map(|&(prio, target)| {
                let (_, eta) = game.preview_move(theater, actor, uid, target).ok()?;
                (game.hour + eta <= game.end_hour).then_some((prio, eta, target))
            })
            .min();
        if let Some((_, _, target)) = best {
            let act = DiplomacyAction::Move { unit: uid, target };
            if game.apply(theater, actor, act.clone()).is_ok() {
                actions.push(act);
            }
        }
    }
}

/// Strictly observation-isolated AI decision entry point for v7 campaigns.
/// Accepts ONLY `IntelView`, making hidden enemy movement, order, stock, or
/// unwatched raider leaks structurally impossible.
pub fn decide_with_intel(theater: &Theater, view: &IntelView) -> Vec<DiplomacyAction> {
    if view.hour >= view.end_hour {
        return Vec::new();
    }
    let actor = view.viewer;
    let mut actions = Vec::new();
    let mut political = view.own_country.political;
    let cur = &view.own_country;

    // 1. Evaluate incoming peace proposals using only observed enemy strength.
    for prop in &view.peace_proposals {
        if prop.recipient != actor {
            continue;
        }
        let accept = evaluate_peace_intel(view, prop);
        actions.push(if accept {
            DiplomacyAction::AcceptPeace { proposal: prop.id }
        } else {
            DiplomacyAction::RejectPeace { proposal: prop.id }
        });
    }

    // 2. Evaluate incoming alliance proposals.
    for prop in &view.alliance_proposals {
        if prop.to != actor {
            continue;
        }
        let accept = !view.embargoed(actor, prop.from)
            && !view.at_war(actor, prop.from)
            && (view.wars.is_empty()
                || view
                    .wars
                    .values()
                    .any(|w| w.contains(actor) && !w.opposing(actor, prop.from)));
        actions.push(if accept {
            DiplomacyAction::AcceptAlliance { proposal: prop.id }
        } else {
            DiplomacyAction::RejectAlliance { proposal: prop.id }
        });
    }

    // 3. Evaluate incoming trade offers.
    for offer in &view.trade_offers {
        if offer.to != actor {
            continue;
        }
        let my_give = view.good_stock(offer.want_good);
        let my_want = view.good_stock(offer.give_good);
        let fair = offer.want_amount <= offer.give_amount.saturating_mul(2)
            && my_give >= offer.want_amount
            && (my_want <= my_give || offer.give_amount >= offer.want_amount);
        actions.push(if fair {
            DiplomacyAction::AcceptTrade { offer: offer.id }
        } else {
            DiplomacyAction::RejectTrade { offer: offer.id }
        });
    }

    // 4. Politics & domestic economy.
    if !cur.war_economy && political >= WAR_ECONOMY_COST {
        political -= WAR_ECONOMY_COST;
        actions.push(DiplomacyAction::EnactPolicy(PolicyKind::WarEconomy));
    } else if cur.requisition_cooldown == 0
        && political >= REQUISITION_COST
        && (cur.stock < 180 || (cur.industry.steel == 0 && cur.industry.cloth == 0))
    {
        political -= REQUISITION_COST;
        actions.push(DiplomacyAction::EnactPolicy(
            PolicyKind::RequisitionSupplies,
        ));
    }

    let need = if cur.industry.rifles < cur.industry.kits {
        Product::Rifles
    } else {
        Product::Kits
    };
    if cur.industry.rifles != cur.industry.kits && need != cur.industry.priority {
        actions.push(DiplomacyAction::Industry(IndustryOrder::Prioritize(need)));
    }
    if cur.staff.research.is_none() {
        let under_attack = view.wars.values().any(|w| w.defenders.contains(&actor));
        let tech = if under_attack {
            Technology::Works
        } else {
            Technology::Radios
        };
        if view.hour + tech.duration() < view.end_hour {
            actions.push(DiplomacyAction::Research(tech));
        }
    }

    // 5. Proactive alliance proposal when at war alone (throttled every 12h).
    let at_war_now = view.wars.values().any(|w| w.contains(actor));
    if at_war_now
        && view.hour.is_multiple_of(12)
        && view.alliance_of(actor).is_none()
        && political >= ALLIANCE_COST
        && !view
            .alliance_proposals
            .iter()
            .any(|p| p.from == actor || p.to == actor)
        && let Some(candidate) = theater.countries().iter().map(|c| c.id).find(|&other| {
            other != actor
                && !view.at_war(actor, other)
                && !view.embargoed(actor, other)
                && view.alliance_of(other).is_none()
        })
    {
        political -= ALLIANCE_COST;
        actions.push(DiplomacyAction::ProposeAlliance { target: candidate });
    }

    // 6. Proactive peace proposal if leading a war with >=2 known occupied provinces.
    if at_war_now {
        for war in view
            .wars
            .values()
            .filter(|w| w.leader_attacker == actor || w.leader_defender == actor)
        {
            if view
                .peace_proposals
                .iter()
                .any(|p| p.war_id == war.id && p.proposer == actor)
            {
                continue;
            }
            let occupied_by_me: Vec<ProvinceId> = view
                .occupied_known_in_war(war.id)
                .into_iter()
                .filter(|&(_, _, occ)| occ == actor)
                .map(|(p, _, _)| p)
                .collect();
            if occupied_by_me.len() >= 2 && view.hour >= war.started_hour + 10 {
                let target_enemy = if war.attackers.contains(&actor) {
                    war.defenders.iter().next().copied()
                } else {
                    war.attackers.iter().next().copied()
                };
                if let Some(to) = target_enemy {
                    let terms: Vec<_> = occupied_by_me
                        .into_iter()
                        .take(2)
                        .map(|province| TerritoryTerm::Transfer {
                            province,
                            to: actor,
                        })
                        .collect();
                    actions.push(DiplomacyAction::ProposePeace {
                        war: war.id,
                        to,
                        terms,
                        truce_hours: DEFAULT_TRUCE_HOURS,
                    });
                }
            }
        }
    }

    // 7. Reconnaissance sweep over the highest-priority dark enemy province when at war.
    if at_war_now && political >= RECON_COST_PC && view.hour.is_multiple_of(3) {
        let dark_enemy = theater.provinces().iter().map(|p| p.id).find(|&pid| {
            !view.visible_provinces.contains(&pid)
                && view
                    .believed_controller(pid)
                    .is_some_and(|c| view.at_war(actor, c))
                && !view.active_recon.iter().any(|s| s.target == pid)
        });
        if let Some(target) = dark_enemy {
            actions.push(DiplomacyAction::DeployRecon { target });
        }
    }

    // 8. Maritime & air planning using strictly `view.observed_lane_threat` and
    //    `view.observed_enemy_units`.
    if let Some(mc) = &view.own_maritime {
        plan_maritime_intel(theater, view, mc, at_war_now, &mut actions);
    }

    // 9. Coalition-aware military planning using strictly observed enemy positions
    //    and legally shared allied plans / coalition focuses.
    if at_war_now {
        plan_military_intel(theater, view, &mut actions);
    }

    actions
}

fn evaluate_peace_intel(view: &IntelView, prop: &super::PeaceProposal) -> bool {
    let actor = view.viewer;
    let Some(war) = view.wars.get(&prop.war_id) else {
        return false;
    };
    let my_side_strength: u32 = view
        .my_units
        .iter()
        .chain(view.allied_units.iter())
        .filter(|u| war.same_side(actor, u.owner))
        .map(|u| u.strength)
        .sum();
    let enemy_strength: u32 = view
        .enemy_estimated_strength
        .iter()
        .filter(|&(&c, _)| war.opposing(actor, c))
        .map(|(_, &s)| s)
        .sum();
    let my_lost_provinces = view
        .owners
        .iter()
        .filter(|&(p, &o)| o == actor && view.believed_controller(*p) != Some(actor))
        .count();
    let my_depot_lost = view.believed_controller(view.own_country.depot) != Some(actor);
    let loses_territory = prop.terms.iter().any(
        |t| matches!(t, TerritoryTerm::Transfer { province, .. } if view.owners.get(province) == Some(&actor)),
    );
    if !loses_territory {
        return my_lost_provinces > 0 || my_side_strength <= enemy_strength + 15;
    }
    my_depot_lost
        || my_side_strength < enemy_strength
        || (my_lost_provinces >= 2 && my_side_strength <= enemy_strength + 10)
}

fn plan_maritime_intel(
    theater: &Theater,
    view: &IntelView,
    mc: &super::MaritimeCountry,
    at_war_now: bool,
    actions: &mut Vec<DiplomacyAction>,
) {
    let actor = view.viewer;
    let cs = &view.own_country;
    if mc.convoys < 6 && cs.industry.steel >= CONVOY_BUILD_STEEL && cs.political >= CONVOY_BUILD_PC
    {
        actions.push(DiplomacyAction::BuildConvoys);
    }
    let can_afford_ops = cs.stock >= 100 && view.believed_controller(cs.depot) == Some(actor);
    if !at_war_now || !can_afford_ops {
        return;
    }

    // Own/allied supply sea lanes.
    let mut my_sea_lanes: BTreeSet<SeaLaneId> = BTreeSet::new();
    for u in view.my_units.iter().chain(view.allied_units.iter()) {
        if u.strength == 0 {
            continue;
        }
        for p in u.supply.path.windows(2) {
            if let Some(lane) = theater.sea_lane_between(p[0], p[1]) {
                my_sea_lanes.insert(lane.id);
            }
        }
        if let Some(lane_id) = u.sea_transit {
            my_sea_lanes.insert(lane_id);
        }
    }

    // Enemy sea lanes inferred strictly from observed enemy positions & coastal control.
    let mut enemy_sea_lanes: BTreeMap<SeaLaneId, u32> = BTreeMap::new();
    for u in &view.observed_enemy_units {
        if !view.at_war(actor, u.owner) {
            continue;
        }
        for lane in theater.sea_lanes() {
            if lane.endpoints[0] == u.at || lane.endpoints[1] == u.at {
                *enemy_sea_lanes.entry(lane.id).or_insert(0) += 2;
            }
        }
    }

    // Assign escorts strictly where threat was OBSERVED on our lanes.
    let mut desired_escorts: BTreeMap<SeaLaneId, u32> = BTreeMap::new();
    let mut left_esc = mc.escorts;
    for &lane_id in &my_sea_lanes {
        if left_esc == 0 {
            break;
        }
        let known_threat = view
            .observed_lane_threat
            .get(&lane_id)
            .map_or(0, |&(t, _)| t);
        if known_threat > 0 {
            let want = known_threat.div_ceil(2).min(left_esc);
            desired_escorts.insert(lane_id, want);
            left_esc -= want;
        }
    }

    let mut desired_raiders: BTreeMap<SeaLaneId, u32> = BTreeMap::new();
    let mut ranked_enemy: Vec<(u32, SeaLaneId)> =
        enemy_sea_lanes.iter().map(|(&l, &s)| (s, l)).collect();
    ranked_enemy.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut left_raid = mc.raiders;
    for (_, lane_id) in &ranked_enemy {
        if left_raid == 0 {
            break;
        }
        let want = left_raid.min(2);
        desired_raiders.insert(*lane_id, want);
        left_raid -= want;
    }

    let mut escort_lanes: BTreeSet<SeaLaneId> = mc.escort_orders.keys().copied().collect();
    escort_lanes.extend(desired_escorts.keys().copied());
    for &lane in &escort_lanes {
        let cur = mc.escort_orders.get(&lane).copied().unwrap_or(0);
        let want = desired_escorts.get(&lane).copied().unwrap_or(0);
        if want < cur {
            actions.push(DiplomacyAction::AssignEscorts { lane, count: want });
        }
    }
    for lane in escort_lanes {
        let cur = mc.escort_orders.get(&lane).copied().unwrap_or(0);
        let want = desired_escorts.get(&lane).copied().unwrap_or(0);
        if want > cur {
            actions.push(DiplomacyAction::AssignEscorts { lane, count: want });
        }
    }

    let mut raider_lanes: BTreeSet<SeaLaneId> = mc.raider_orders.keys().copied().collect();
    raider_lanes.extend(desired_raiders.keys().copied());
    for &lane in &raider_lanes {
        let cur = mc.raider_orders.get(&lane).copied().unwrap_or(0);
        let want = desired_raiders.get(&lane).copied().unwrap_or(0);
        if want < cur {
            actions.push(DiplomacyAction::AssignRaiders { lane, count: want });
        }
    }
    for lane in raider_lanes {
        let cur = mc.raider_orders.get(&lane).copied().unwrap_or(0);
        let want = desired_raiders.get(&lane).copied().unwrap_or(0);
        if want > cur {
            actions.push(DiplomacyAction::AssignRaiders { lane, count: want });
        }
    }
}

fn plan_military_intel(theater: &Theater, view: &IntelView, actions: &mut Vec<DiplomacyAction>) {
    let actor = view.viewer;
    let mut my_units: Vec<_> = view
        .my_units
        .iter()
        .filter(|u| u.strength > 0)
        .map(|u| (u.id, u.at, u.path.clone()))
        .collect();
    my_units.sort_unstable_by_key(|(id, _, _)| *id);

    let relief_needed = my_units
        .iter()
        .filter_map(|&(uid, at, _)| {
            let cut = view.relief_target(theater, at)?;
            Some((uid, cut))
        })
        .min();

    let mut assigned = BTreeSet::new();
    let mut claimed_targets: BTreeSet<ProvinceId> = BTreeSet::new();

    // Legally shared allied march targets: avoid duplicating undefended provinces.
    let ally_targeted: BTreeSet<ProvinceId> = view
        .allied_units
        .iter()
        .filter(|u| u.strength > 0)
        .filter_map(|u| u.path.last().copied())
        .collect();
    let coalition_focuses: BTreeSet<ProvinceId> =
        view.coalition_focuses.values().copied().collect();

    if let Some((_, gap)) = relief_needed {
        let already_relieving = my_units.iter().any(|(_, _, p)| p.contains(&gap));
        if !already_relieving
            && let Some((uid, _, _)) = my_units
                .iter()
                .filter(|(_, _, p)| p.is_empty())
                .filter_map(|&(uid, at, _)| {
                    let (_, eta) = view.preview_move(theater, uid, gap)?;
                    let isolated = !view.observed_supply_connected(theater, at);
                    (view.hour + eta <= view.end_hour).then_some((isolated, eta, uid))
                })
                .min()
                .map(|(_, _, uid)| (uid, (), ()))
        {
            actions.push(DiplomacyAction::Move {
                unit: uid,
                target: gap,
            });
            assigned.insert(uid);
            claimed_targets.insert(gap);
        }
    }

    let depot = view.own_country.depot;
    let mut candidates: Vec<(ProvinceId, bool, u32, bool, bool)> = Vec::new();
    for prov in theater.provinces() {
        let id = prov.id;
        let ctrl = view.believed_controller(id);
        let hostile = match ctrl {
            Some(c) => view.at_war(actor, c),
            None => {
                let owner = view.owners[&id];
                view.at_war(actor, owner) || view.are_allied(actor, owner)
            }
        };
        if !hostile {
            continue;
        }
        let visible = view.visible_provinces.contains(&id);
        let obs_enemy_str: u32 = view
            .observed_enemy_units
            .iter()
            .filter(|u| u.at == id && view.at_war(actor, u.owner))
            .map(|u| u.strength)
            .sum();
        let is_focus = coalition_focuses.contains(&id);
        let ally_heading = ally_targeted.contains(&id);
        candidates.push((id, visible, obs_enemy_str, is_focus, ally_heading));
    }

    for (uid, _, path) in my_units {
        if !path.is_empty() || assigned.contains(&uid) {
            continue;
        }
        let best = candidates
            .iter()
            .filter_map(
                |&(target, visible, obs_enemy_str, is_focus, ally_heading)| {
                    let (_, eta) = view.preview_move(theater, uid, target)?;
                    if view.hour + eta > view.end_hour {
                        return None;
                    }
                    let already_claimed = claimed_targets.contains(&target);
                    let prio = if target == depot {
                        0
                    } else if view.owners[&target] == actor {
                        1
                    } else if ally_heading && obs_enemy_str == 0 {
                        // An ally is already advancing on this undefended province: cover elsewhere!
                        6
                    } else if already_claimed {
                        5
                    } else if visible && (obs_enemy_str == 0 || is_focus) {
                        2
                    } else if visible {
                        3
                    } else {
                        4
                    };
                    Some((prio, eta, target))
                },
            )
            .min();
        if let Some((_, _, target)) = best {
            actions.push(DiplomacyAction::Move { unit: uid, target });
            claimed_targets.insert(target);
        }
    }
}
