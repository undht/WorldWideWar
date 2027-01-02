//! Deterministic town and relief orders from public position, route and supply information.
use crate::{
    campaign::{Campaign, END},
    network,
    world::{Country, ProvinceId, World},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Policy {
    Adaptive,
    Fixed,
}

struct Arrival {
    id: usize,
    side: Country,
    eta: u32,
    power: u32,
    idle: bool,
}

fn committed(game: &Campaign, id: usize, eta: u32) -> bool {
    game.hour + eta < END
        && game
            .last_order_hour(id)
            .is_some_and(|hour| game.hour - hour < 4)
}

/// None leaves the ordinary town policy in charge. An empty order list
/// deliberately holds the front while existing relief reaches the break.
fn relieve(world: &World, game: &Campaign, side: Country) -> Option<Vec<(usize, ProvinceId)>> {
    let town = world.objective();
    let force = game
        .units
        .iter()
        .filter(|u| u.side == side && u.strength > 0);
    let target = force
        .clone()
        .filter_map(|u| {
            let at = game.relief_target(world, side, u.at)?;
            Some((u.at != town, u.id, at))
        })
        .min()?
        .2;
    if target == town {
        // At H0, securing Kestrel is also Veyra's route to its northern flank.
        return None;
    }
    if force
        .clone()
        .any(|u| u.path.contains(&target) || u.path.last().is_some_and(|&p| p != town))
    {
        return Some(Vec::new());
    }
    // Send a connected reserve before pulling the garrison off the objective.
    let (_, _, _, eta, id) = force
        .filter_map(|u| {
            let (_, eta) = game.preview(world, side, u.id, target).ok()?;
            let isolated =
                network::field_path(world, side, u.at, game.hour, &game.control).is_none();
            (game.hour + eta <= END).then_some((
                u.at == town,
                isolated,
                !u.path.is_empty(),
                eta,
                u.id,
            ))
        })
        .min()?;
    if committed(game, id, eta) {
        return Some(Vec::new());
    }
    Some(vec![(id, target)])
}

/// Preview a wave of legal moves without changing the state the other side sees.
pub fn plan(
    world: &World,
    game: &Campaign,
    side: Country,
    policy: Policy,
) -> Vec<(usize, ProvinceId)> {
    let town = world.objective();
    let left = END.saturating_sub(game.hour);
    if left == 0 {
        return Vec::new();
    }
    let operational = policy == Policy::Adaptive && game.operations.is_some();
    if operational && let Some(response) = relieve(world, game, side) {
        return response;
    }
    let mut arrivals = Vec::new();
    for unit in &game.units {
        if unit.strength == 0 {
            continue;
        }
        let idle = unit.path.is_empty() && unit.at != town;
        let eta = if unit.at == town {
            0
        } else if unit.path.last() == Some(&town) {
            unit.remaining + network::hours(world, &unit.path)
        } else if idle && unit.side == side {
            let Ok((_, hours)) = game.preview(world, side, unit.id, town) else {
                continue;
            };
            hours
        } else if idle && policy == Policy::Adaptive {
            // Treat a nearby idle opponent as a threat if it could arrive
            // first, using visible geography to estimate its travel time.
            let Some(path) = network::path(world, unit.at, town, game.hour) else {
                continue;
            };
            network::hours(world, &path)
        } else {
            continue;
        };
        if eta <= left {
            let defending = unit.at == town && game.winner() == Some(unit.side);
            let power = unit.power(defending) + game.bonus(unit, defending);
            arrivals.push(Arrival {
                id: unit.id,
                side: unit.side,
                eta,
                power,
                idle,
            });
        }
    }

    let mut orders = Vec::new();
    for unit in arrivals.iter().filter(|u| u.side == side && u.idle) {
        if policy == Policy::Adaptive {
            if operational && committed(game, unit.id, unit.eta) {
                continue;
            }
            // If an early arrival would be driven back, wait for the slower ally.
            // Re-evaluate on every tick. Never interrupt a march already underway.
            let mut friendly = 0;
            let mut opposition = 0;
            let mut support_later = false;
            for other in &arrivals {
                if other.eta > unit.eta {
                    support_later |= other.side == side;
                } else if other.side == side {
                    friendly += other.power;
                } else {
                    opposition += other.power;
                }
            }
            // After losses, conserve the force until the odds change or the
            // last feasible departure. Never delay a move beyond the deadline.
            let regroup = game.losses[side.index()] > 0 && unit.eta < left;
            if friendly < opposition && (support_later || regroup) {
                continue;
            }
        }
        orders.push((unit.id, town));
    }
    orders.sort_unstable();
    orders
}

/// Both policies commit against the same snapshot at each hour.
pub fn duel(world: &World, seed: u32, adaptive: Country) -> Result<Campaign, String> {
    let fixed = adaptive.other();
    let mut game = Campaign::new(world, seed, adaptive);
    for _ in 0..END {
        let adaptive_orders = plan(world, &game, adaptive, Policy::Adaptive);
        let fixed_orders = plan(world, &game, fixed, Policy::Fixed);
        for (side, orders) in [(adaptive, adaptive_orders), (fixed, fixed_orders)] {
            for (id, destination) in orders {
                game.order(world, side, id, destination)?;
            }
        }
        game.tick(world);
    }
    Ok(game)
}

/// Only the opponent invokes this at the start of a live strategy hour.
/// Replay uses the recorded orders, so a later policy change is safe.
pub fn manage(game: &mut Campaign, side: Country) {
    use crate::{
        industry::{IndustryOrder, Product},
        staff::{StaffOrder, Technology},
    };
    let Some(state) = game.strategy.as_ref() else {
        return;
    };
    if game.hour >= END {
        return;
    }
    let i = side.index();
    let economy = &state.industry[i];
    let tech = state.staff[i].research;
    let need = if economy.rifles < economy.kits {
        Product::Rifles
    } else {
        Product::Kits
    };
    if economy.rifles != economy.kits && need != economy.priority {
        game.industry_order(side, IndustryOrder::Prioritize(need))
            .expect("legal priority");
    }
    if tech.is_none() {
        let project = if side == Country::Alder {
            Technology::Radios
        } else {
            Technology::Works
        };
        game.staff_order(side, StaffOrder::Research(project))
            .expect("vacant research slot");
    }
}
