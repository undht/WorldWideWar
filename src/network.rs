//! Hourly Kestrel movement and supply. No changes to the legacy campaign.
use crate::world::{Country, ProvinceId, Terrain, World};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

pub const DEMAND: u32 = 5;
const DEPOT_LIMIT: u32 = 10;

pub fn depot(side: Country) -> ProvinceId {
    match side {
        Country::Alder => ProvinceId(100),
        Country::Veyra => ProvinceId(240),
    }
}

fn link(a: ProvinceId, b: ProvinceId) -> (u32, u32) {
    (a.0.min(b.0), a.0.max(b.0))
}

pub fn closed(a: ProvinceId, b: ProvinceId, hour: u32) -> bool {
    link(a, b) == (130, 140) && (22..30).contains(&hour)
}

/// Hourly capacity shared by both directions and both armies on one link.
pub fn capacity(a: ProvinceId, b: ProvinceId, hour: u32, seed: u32) -> u32 {
    if closed(a, b, hour) {
        return 0;
    }
    let roll = seed % 6;
    match link(a, b) {
        (130, 140) => 3 + seed % 10,
        (150, 300) => 5 + roll,
        (250, 300) => 5 + (roll + 2) % 6,
        (210, 220) => 5 + (roll + 1) % 6,
        (230, 240) => 5 + (roll + 4) % 6,
        _ => 10,
    }
}

/// All provinces experience the same conditions for six consecutive hours.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Weather {
    Clear,
    Rain,
    Storm,
}

pub fn weather(hour: u32, seed: u32) -> Weather {
    match (hour / 6 + seed % 4) % 4 {
        1 => Weather::Rain,
        2 => Weather::Storm,
        _ => Weather::Clear,
    }
}

/// Weather reduces freight capacity, never movement speed or depot stock.
pub fn field_capacity(a: ProvinceId, b: ProvinceId, hour: u32, seed: u32) -> u32 {
    let base = capacity(a, b, hour, seed);
    if base == 0 {
        return 0;
    }
    let penalty = match weather(hour, seed) {
        Weather::Clear => 0,
        Weather::Rain => 1,
        Weather::Storm => 3,
    };
    base.saturating_sub(penalty).max(1)
}

fn travel_time(world: &World, from: ProvinceId, to: ProvinceId) -> u32 {
    // The railway bypasses the terrain penalty. Road costs depend on entry.
    match link(from, to) {
        (100, 110) | (110, 120) | (120, 130) | (130, 140) | (140, 150) | (150, 300) => 1,
        _ => match world.province(to).expect("validated neighbor").terrain {
            Terrain::Urban => 1,
            Terrain::Plains | Terrain::Forest => 2,
            Terrain::Hills => 3,
        },
    }
}

/// Sum the travel time of adjacent provinces on a route returned by [path].
pub fn hours(world: &World, path: &[ProvinceId]) -> u32 {
    path.windows(2)
        .map(|p| travel_time(world, p[0], p[1]))
        .sum()
}

/// Fastest open path, including both endpoints. Closures use the departure
/// hour as a snapshot. Recheck each hop before entering it.
pub fn path(world: &World, from: ProvinceId, to: ProvinceId, hour: u32) -> Option<Vec<ProvinceId>> {
    route(world, from, to, hour, |_| true)
}

/// The depot and every onward departure must be friendly. The destination
/// may be contested or hostile, so a brigade can fight for its next province.
pub fn field_path(
    world: &World,
    side: Country,
    to: ProvinceId,
    hour: u32,
    control: &BTreeMap<ProvinceId, Option<Country>>,
) -> Option<Vec<ProvinceId>> {
    route(world, depot(side), to, hour, |p| {
        control.get(&p) == Some(&Some(side))
    })
}

fn route(
    world: &World,
    from: ProvinceId,
    to: ProvinceId,
    hour: u32,
    can_depart: impl Fn(ProvinceId) -> bool,
) -> Option<Vec<ProvinceId>> {
    if !can_depart(from) {
        return None;
    }
    world.province(from)?;
    world.province(to)?;
    // Reverse Dijkstra. A cheaper suffix wins, then the lower next ID.
    // Every edge has positive cost so all equal-cost suffixes are known
    // when the origin is popped. No path vectors are copied in the queue.
    let mut best = BTreeMap::from([(to, (0, to))]);
    let mut queue = BinaryHeap::from([Reverse((0, to))]);
    while let Some(Reverse((cost, at))) = queue.pop() {
        if at == from {
            let mut here = from;
            let mut route = vec![here];
            while here != to {
                here = best[&here].1;
                route.push(here);
            }
            return Some(route);
        }
        if cost != best[&at].0 {
            continue;
        }
        for &prev in world.neighbors(at)? {
            if closed(prev, at, hour) || !can_depart(prev) {
                continue;
            }
            let candidate = (cost + travel_time(world, prev, at), at);
            let known = best.entry(prev).or_insert((u32::MAX, at));
            if candidate.0 < known.0 {
                queue.push(Reverse((candidate.0, prev)));
            }
            *known = candidate.min(*known);
        }
    }
    None
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delivery {
    pub path: Vec<ProvinceId>,
    pub received: u32,
    pub reason: String,
    pub extra_hours: u32,
}

fn shipment(
    world: &World,
    side: Country,
    to: ProvinceId,
    hour: u32,
    control: Option<&BTreeMap<ProvinceId, Option<Country>>>,
) -> Delivery {
    let from = depot(side);
    let blocked = |reason: &str| Delivery {
        reason: reason.into(),
        ..Delivery::default()
    };
    if control.is_some_and(|held| held.get(&from) != Some(&Some(side))) {
        return blocked("Encircled · depot lost");
    }
    let Some(normal) = path(world, from, to, 0) else {
        return blocked("No depot route");
    };
    let rail_cut = normal.windows(2).any(|p| closed(p[0], p[1], hour));
    let enemy_cut = control.is_some_and(|held| {
        normal
            .windows(2)
            .any(|p| held.get(&p[0]) != Some(&Some(side)))
    });
    if !rail_cut && !enemy_cut {
        return Delivery {
            path: normal,
            ..Delivery::default()
        };
    }
    let detour = if let Some(held) = control {
        let Some(route) = field_path(world, side, to, hour, held) else {
            return blocked(if rail_cut {
                "Encircled · rail cut"
            } else {
                "Encircled · supply cut"
            });
        };
        route
    } else {
        let Some(route) = path(world, from, to, hour) else {
            return blocked("Rail cut: no depot route");
        };
        route
    };
    Delivery {
        extra_hours: hours(world, &detour) - hours(world, &normal),
        path: detour,
        reason: if rail_cut {
            "Rail cut: "
        } else {
            "Front cut · "
        }
        .into(),
        received: 0,
    }
}

/// Requests are (unique formation ID, country, location). Deliveries preserve
/// input order. Stock indices are Alder then Veyra. Call once for the whole
/// army pair so all shipments compete for the same hourly link budgets.
pub fn deliver(
    world: &World,
    hour: u32,
    seed: u32,
    stock: &mut [u32; 2],
    requests: &[(usize, Country, ProvinceId)],
) -> Vec<Delivery> {
    allocate(world, hour, seed, stock, requests, None)
}

/// Field campaigns share the same allocator. Only route eligibility and
/// weather-adjusted freight budgets change from the original simulation.
pub fn field_deliver(
    world: &World,
    hour: u32,
    seed: u32,
    stock: &mut [u32; 2],
    requests: &[(usize, Country, ProvinceId)],
    control: &BTreeMap<ProvinceId, Option<Country>>,
) -> Vec<Delivery> {
    allocate(world, hour, seed, stock, requests, Some(control))
}

fn allocate(
    world: &World,
    hour: u32,
    seed: u32,
    stock: &mut [u32; 2],
    requests: &[(usize, Country, ProvinceId)],
    control: Option<&BTreeMap<ProvinceId, Option<Country>>>,
) -> Vec<Delivery> {
    let limit = if control.is_some() {
        field_capacity
    } else {
        capacity
    };
    let mut shipments: Vec<_> = requests
        .iter()
        .map(|&(_, side, at)| shipment(world, side, at, hour, control))
        .collect();
    let mut order: Vec<_> = (0..requests.len())
        .filter(|&i| !shipments[i].path.is_empty())
        .collect();
    if order.is_empty() {
        return shipments;
    }
    order.sort_unstable_by_key(|&i| requests[i].0);
    // Reverse the priority each hour to split odd capacities fairly between
    // pairs. Rotate each two-hour cycle to avoid a permanent first formation.
    let rotation = hour as usize / 2 % order.len();
    order.rotate_left(rotation);
    if hour % 2 == 1 {
        order.reverse();
    }

    let mut depot_left = [DEPOT_LIMIT; 2];
    let mut available = BTreeMap::new();
    for d in &shipments {
        for p in d.path.windows(2) {
            available
                .entry(link(p[0], p[1]))
                .or_insert_with(|| limit(p[0], p[1], hour, seed));
        }
    }
    // Allocate one unit at a time. Charge the depot and every edge together,
    // only after confirming the complete route has residual capacity.
    for _ in 0..DEMAND {
        order.retain(|&i| {
            let side = usize::from(requests[i].1 == Country::Veyra);
            let d = &mut shipments[i];
            let failure = if stock[side] == 0 {
                Some("Depot empty".to_owned())
            } else if depot_left[side] == 0 {
                Some("Depot at capacity".to_owned())
            } else {
                d.path
                    .windows(2)
                    .find(|p| available[&link(p[0], p[1])] == 0)
                    .map(|p| {
                        let (a, b) = link(p[0], p[1]);
                        let cap = limit(p[0], p[1], hour, seed);
                        if cap < capacity(p[0], p[1], hour, seed) {
                            format!("{:?} · {a}-{b} cap {cap}", weather(hour, seed))
                        } else {
                            format!("{a}-{b} cap {cap}")
                        }
                    })
            };
            if let Some(reason) = failure {
                d.reason.push_str(&reason);
                return false;
            }
            stock[side] -= 1;
            depot_left[side] -= 1;
            for p in d.path.windows(2) {
                *available.get_mut(&link(p[0], p[1])).unwrap() -= 1;
            }
            d.received += 1;
            true
        });
    }
    for i in order {
        let d = &mut shipments[i];
        if d.reason.is_empty() {
            d.reason = "Supplied".into();
        } else {
            d.reason.push_str("detour");
        }
    }
    shipments
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Country::{Alder, Veyra};
    use serde_json::Value;

    #[test]
    fn rail_closes_in_both_directions_and_reopens_at_hour_30() {
        let map = World::kestrel().unwrap();
        let rail = [100, 110, 120, 130, 140, 150, 300].map(ProvinceId);
        let road = [100, 210, 220, 230, 240, 250, 300].map(ProvinceId);
        for (hour, expected, time) in [(21, rail, 6), (22, road, 12), (29, road, 12), (30, rail, 6)]
        {
            let route = path(&map, map.depot(), map.objective(), hour).unwrap();
            assert_eq!(route, expected);
            assert_eq!(hours(&map, &route), time);
            assert_eq!(
                closed(ProvinceId(140), ProvinceId(130), hour),
                expected == road
            );
            assert_eq!(
                capacity(ProvinceId(130), ProvinceId(140), hour, 4),
                if expected == road { 0 } else { 7 }
            );
        }
        assert_eq!(hours(&map, &[ProvinceId(230), ProvinceId(240)]), 3);
    }

    #[test]
    fn equal_time_paths_choose_the_lower_next_id() {
        let map = World::kestrel().unwrap();
        let west = [110, 100, 210, 220, 230, 240].map(ProvinceId);
        let east = [110, 120, 130, 140, 150, 300, 250, 240].map(ProvinceId);
        assert_eq!(hours(&map, &west), 10);
        assert_eq!(hours(&map, &east), 10);
        assert_eq!(
            path(&map, ProvinceId(110), ProvinceId(240), 0).unwrap(),
            west
        );
        assert_eq!(
            path(&map, map.depot(), map.depot(), 0),
            Some(vec![map.depot()])
        );
        assert_eq!(path(&map, ProvinceId(999), ProvinceId(999), 0), None);
    }

    #[test]
    fn detour_cost_disappears_on_reopening() {
        let map = World::kestrel().unwrap();
        let mut stock = [15, 0];
        let request = [(0, Alder, map.objective())];
        for (hour, delay) in [(21, 0), (22, 6), (30, 0)] {
            let d = &deliver(&map, hour, 4, &mut stock, &request)[0];
            assert_eq!(d.received, DEMAND);
            assert_eq!(d.extra_hours, delay);
            assert_eq!(d.reason.contains("Rail cut"), delay > 0);
        }
        assert_eq!(stock, [0, 0]);
    }

    #[test]
    fn an_isolated_unit_consumes_nothing() {
        let mut scenario: Value =
            serde_json::from_str(include_str!("../scenarios/kestrel.json")).unwrap();
        scenario["links"].as_array_mut().unwrap().pop();
        let map = World::from_json(&scenario.to_string()).unwrap();
        assert_eq!(path(&map, map.depot(), map.objective(), 22), None);
        let mut stock = [500, 500];
        let result = deliver(&map, 22, 4, &mut stock, &[(0, Alder, map.objective())]);
        assert_eq!(result[0].received, 0);
        assert!(result[0].path.is_empty());
        assert!(result[0].reason.contains("Rail cut"));
        assert_eq!(stock, [500, 500]);
    }

    #[test]
    fn opposite_directions_share_one_capacity_independent_of_request_order() {
        let map = World::kestrel().unwrap();
        let mut req = [(42, Alder, ProvinceId(140)), (50, Veyra, ProvinceId(130))];
        let mut stock = [20, 20];
        let first = deliver(&map, 0, 4, &mut stock, &req);
        assert_eq!((first[0].received, first[1].received), (4, 3));
        assert!(first.iter().all(|d| d.reason.contains("130-140")));
        req.reverse();
        let mut other = deliver(&map, 0, 4, &mut [20, 20], &req);
        other.reverse();
        assert_eq!(first, other);
        let second = deliver(&map, 1, 4, &mut stock, &req);
        assert_eq!((second[0].received, second[1].received), (4, 3));
        assert_eq!(stock, [13, 13]);
    }

    #[test]
    fn depot_throughput_and_stock_are_per_side() {
        let map = World::kestrel().unwrap();
        let requests = [
            (0, Alder, depot(Alder)),
            (1, Alder, depot(Alder)),
            (2, Alder, depot(Alder)),
            (3, Veyra, depot(Veyra)),
        ];
        let mut stock = [11, 3];
        let out = deliver(&map, 0, 1, &mut stock, &requests);
        assert_eq!(stock, [1, 0]);
        assert_eq!(
            out.iter().map(|d| d.received).collect::<Vec<_>>(),
            [4, 3, 3, 3]
        );
        assert!(out[1].reason.contains("Depot"));
        let next = deliver(&map, 1, 1, &mut stock, &requests);
        assert_eq!(stock, [0, 0]);
        assert_eq!(next[3].received, 0);
        assert_eq!(next.iter().map(|d| d.received).sum::<u32>(), 1);
    }

    #[test]
    fn shipments_respect_every_link_and_conserve_stocks() {
        let map = World::kestrel().unwrap();
        let requests = [
            (0, Alder, map.objective()),
            (1, Alder, map.objective()),
            (2, Veyra, map.objective()),
            (3, Veyra, map.objective()),
        ];
        for seed in [0, 1, 4, 8, 9, u32::MAX] {
            for hour in [21, 22, 29, 30] {
                let mut stock = [50, 50];
                let results = deliver(&map, hour, seed, &mut stock, &requests);
                let mut consumed = [0, 0];
                let mut traffic = std::collections::BTreeMap::new();
                for (idx, d) in results.iter().enumerate() {
                    assert!(d.received <= DEMAND);
                    assert!(!d.reason.is_empty() && d.reason.len() < 42);
                    consumed[idx / 2] += d.received;
                    for edge in d.path.windows(2) {
                        let (a, b) = (edge[0].min(edge[1]), edge[0].max(edge[1]));
                        let amount = traffic.entry((a, b)).or_insert(0);
                        *amount += d.received;
                        assert!(*amount <= capacity(a, b, hour, seed));
                    }
                }
                assert_eq!(stock, [50 - consumed[0], 50 - consumed[1]]);
            }
        }
        for (a, b) in [(150, 300), (250, 300), (230, 240)] {
            let caps: Vec<_> = (0..6)
                .map(|s| capacity(ProvinceId(a), ProvinceId(b), 0, s))
                .collect();
            assert_eq!(caps.iter().min(), Some(&5));
            assert_eq!(caps.iter().max(), Some(&10));
        }
    }
}
