//! Visible-information, legal-order AI for multi-country diplomacy campaigns.
//! Uses only public map, economy, diplomatic and formation state, and submits
//! the exact same `DiplomacyAction`s available to a human player.
use super::{
    ALLIANCE_COST, CountryId, DEFAULT_TRUCE_HOURS, DiplomacyAction, DiplomaticCampaign, END,
    PolicyKind, REQUISITION_COST, TerritoryTerm, Theater, TradeGood, WAR_ECONOMY_COST,
};
use crate::{
    industry::{IndustryOrder, Product},
    staff::Technology,
    world::ProvinceId,
};

/// Produce a deterministic sequence of legal commands for `actor` at the
/// current hour using only public state (independent of unit vector order).
pub fn decide(
    theater: &Theater,
    game: &DiplomaticCampaign,
    actor: CountryId,
) -> Vec<DiplomacyAction> {
    if game.hour >= END {
        return Vec::new();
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
        if simulated.hour + tech.duration() < END {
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

    // 8. Military orders (relief first, then recapturing own territory, then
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
                    (game.hour + eta <= END).then_some((isolated, eta, uid))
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
                (game.hour + eta <= END).then_some((prio, eta, target))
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
