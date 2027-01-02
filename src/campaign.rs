//! The province campaign is independent of the original Kestrel v1 scoring game.
//! Both human and computer players submit orders to the same authority.
mod operations;
mod strategy;
use crate::{
    network::{self, DEMAND, Delivery},
    world::{Country, ProvinceId, World},
};
pub use operations::{Front, FrontOrder, Operations};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub use strategy::{GroupPlan, Strategy};

pub const END: u32 = 72;
pub const SIDES: [Country; 2] = [Country::Alder, Country::Veyra];
impl Country {
    pub fn index(self) -> usize {
        match self {
            Self::Alder => 0,
            Self::Veyra => 1,
        }
    }
    pub fn other(self) -> Self {
        SIDES[1 - self.index()]
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Formation {
    pub id: usize,
    pub side: Country,
    pub at: ProvinceId,
    /// Unvisited waypoints. The current edge consumes remaining hours.
    pub path: Vec<ProvinceId>,
    pub remaining: u32,
    pub strength: u32,
    pub supply: Delivery,
}
impl Formation {
    fn stop(&mut self) {
        self.path.clear();
        self.remaining = 0;
    }
    pub fn power(&self, holding: bool) -> u32 {
        if self.strength == 0 {
            return 0;
        }
        self.strength.div_ceil(10) + 3 * self.supply.received + 2 * u32::from(holding)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battle {
    pub hour: u32,
    pub site: ProvinceId,
    pub power: [u32; 2],
    #[serde(default, skip_serializing_if = "no_bonus")]
    pub bonuses: [u32; 2],
    pub supplied: [u32; 2],
    pub losses: [u32; 2],
    pub control: Option<Country>,
    pub retreats: Vec<(usize, ProvinceId)>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Command {
    hour: u32,
    side: Country,
    unit: usize,
    target: Option<ProvinceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    front: Option<FrontOrder>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Campaign {
    version: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategy: Option<Strategy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operations: Option<Operations>,
    pub player: Country,
    pub seed: u32,
    pub hour: u32,
    pub units: Vec<Formation>,
    pub stock: [u32; 2],
    pub control: BTreeMap<ProvinceId, Option<Country>>,
    objective: ProvinceId,
    pub losses: [u32; 2],
    pub shortages: [u32; 2],
    pub changes: [u32; 2],
    pub battles: Vec<Battle>,
    pub messages: Vec<String>,
    orders: Vec<Command>,
}
fn no_bonus(power: &[u32; 2]) -> bool {
    *power == [0, 0]
}
impl Campaign {
    pub fn new(world: &World, seed: u32, player: Country) -> Self {
        let units = [130, 220, 140, 240]
            .into_iter()
            .enumerate()
            .map(|(id, at)| {
                let roll = seed.wrapping_mul(2654435761).rotate_left(7 * id as u32);
                Formation {
                    id,
                    side: SIDES[id / 2],
                    at: ProvinceId(at),
                    path: Vec::new(),
                    remaining: 0,
                    strength: 100 - roll % 24,
                    supply: Delivery::default(),
                }
            })
            .collect();
        let mut game = Self {
            version: 2,
            strategy: None,
            operations: None,
            seed,
            player,
            hour: 0,
            units,
            objective: world.objective(),
            stock: [660, 660],
            control: world
                .provinces()
                .iter()
                .map(|p| (p.id, p.controller))
                .collect(),
            losses: [0; 2],
            shortages: [0; 2],
            changes: [0; 2],
            battles: vec![],
            messages: vec![],
            orders: vec![],
        };
        // At H0 show a forecast without spending the first hour's supplies.
        let forecast = game.forecast(world);
        for (u, s) in game.units.iter_mut().zip(forecast) {
            u.supply = s
        }
        game
    }
    pub fn winner(&self) -> Option<Country> {
        self.control[&self.objective]
    }
    pub fn unit(&self, id: usize) -> Option<&Formation> {
        self.units.iter().find(|u| u.id == id)
    }
    fn authorized(&self, side: Country, id: usize) -> Result<&Formation, String> {
        let u = self.unit(id).ok_or("Unknown formation")?;
        if u.side != side {
            return Err("Cannot command the opposing force".into());
        }
        if u.strength == 0 {
            return Err("Formation lost".into());
        }
        if self.hour >= END {
            return Err("Campaign ended".into());
        }
        Ok(u)
    }
    pub fn preview(
        &self,
        world: &World,
        side: Country,
        id: usize,
        to: ProvinceId,
    ) -> Result<(Vec<ProvinceId>, u32), String> {
        let u = self.authorized(side, id)?;
        if u.at == to {
            return Err("Already here".into());
        }
        let route = network::path(world, u.at, to, self.hour).ok_or("No open route")?;
        let mut duration = network::hours(world, &route);
        if u.path.first() == route.get(1) {
            duration = duration - network::hours(world, &route[..2]) + u.remaining;
        }
        Ok((route, duration))
    }
    pub fn order(
        &mut self,
        world: &World,
        side: Country,
        id: usize,
        to: ProvinceId,
    ) -> Result<(), String> {
        let (route, _) = self.preview(world, side, id, to)?;
        if self.set_route(world, id, &route) || self.front(side).is_some() {
            self.record(side, id, Some(to));
        }
        Ok(())
    }
    pub fn cancel(&mut self, side: Country, id: usize) -> Result<(), String> {
        if self.authorized(side, id)?.path.is_empty() {
            return Err("No active order".into());
        }
        self.halt(id);
        self.record(side, id, None);
        Ok(())
    }
    fn record(&mut self, side: Country, unit: usize, target: Option<ProvinceId>) {
        if let Some(ops) = &mut self.operations {
            ops.fronts[side.index()] = None;
        }
        self.orders.push(Command {
            front: None,
            hour: self.hour,
            side,
            unit,
            target,
        });
    }
    pub fn encode(&self) -> String {
        serde_json::to_string(self).expect("serializable campaign")
    }
    /// Rebuild from validated commands. Invalid state, stale rules and malformed
    /// IDs cannot be introduced into the running simulation by a save file.
    pub fn load(world: &World, input: &str) -> Option<Self> {
        let saved: Self = serde_json::from_str(input).ok()?;
        Self::reconstruct(world, &saved)
    }
    fn allocate(&self, world: &World, stock: &mut [u32; 2]) -> Vec<Delivery> {
        let active: Vec<_> = self
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.strength > 0)
            .collect();
        let requests: Vec<_> = active.iter().map(|(_, u)| (u.id, u.side, u.at)).collect();
        let mut result = vec![Delivery::default(); self.units.len()];
        let shipments = if self.operations.is_some() {
            network::field_deliver(world, self.hour, self.seed, stock, &requests, &self.control)
        } else {
            network::deliver(world, self.hour, self.seed, stock, &requests)
        };
        for ((i, _), shipment) in active.into_iter().zip(shipments) {
            result[i] = shipment;
        }
        result
    }
    pub fn forecast(&self, world: &World) -> Vec<Delivery> {
        let mut stock = self.stock;
        self.allocate(world, &mut stock)
    }
    pub fn tick(&mut self, world: &World) {
        if self.hour >= END {
            return;
        }
        self.units.sort_by_key(|u| u.id);
        self.release_reserves(world);
        for u in &mut self.units {
            let Some(&next) = u.path.first() else {
                continue;
            };
            if network::closed(u.at, next, self.hour) {
                self.messages.push(format!(
                    "H{} · Unit {} halted at a closed link",
                    self.hour,
                    u.id + 1
                ));
                u.stop();
                continue;
            }
            u.remaining -= 1;
            if u.remaining == 0 {
                u.at = u.path.remove(0);
                if let Some(&next) = u.path.first() {
                    u.remaining = network::hours(world, &[u.at, next])
                }
            }
        }
        let mut stock = self.stock;
        let deliveries = self.allocate(world, &mut stock);
        self.stock = stock;
        for (u, s) in self.units.iter_mut().zip(deliveries) {
            if u.strength > 0 && s.received < DEMAND {
                self.shortages[u.side.index()] += 1
            }
            u.supply = s;
        }
        self.apply_isolation();
        self.resolve(world);
        self.finish_hour(world);
        self.hour += 1;
    }
    // All arrivals and deliveries are committed before any battle. Freeze
    // occupancy for every retreat, so a fight in one town cannot cascade into
    // a second one during the same hour.
    fn resolve(&mut self, world: &World) {
        let mut sites: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for (i, u) in self.units.iter().enumerate() {
            if u.strength > 0 {
                sites.entry(u.at).or_default().push(i)
            }
        }
        let sides: Vec<_> = self.units.iter().map(|u| u.side).collect();
        // Keep retreat eligibility independent of the order of simultaneous battles.
        let prior_control = (self.operations.is_some()
            && sites
                .values()
                .any(|ids| ids.iter().any(|&i| sides[i] != sides[ids[0]])))
        .then(|| self.control.clone());
        let mut fallback = BTreeMap::new();
        for (&site, ids) in &sites {
            let mut power = [0; 2];
            let mut bonuses = [0; 2];
            let mut supplied = [0; 2];
            let mut count = [0; 2];
            for &i in ids {
                let u = &self.units[i];
                let side = u.side.index();
                let holding = self.control[&site] == Some(u.side);
                let bonus = self.bonus(u, holding);
                bonuses[side] += bonus;
                power[side] += u.power(holding) + bonus;
                supplied[side] += u.supply.received;
                count[side] += 1;
            }
            if count.contains(&0) {
                let side = self.units[ids[0]].side;
                if self.control[&site] != Some(side) {
                    self.messages.push(format!(
                        "H{} · {side:?} took {}",
                        self.hour + 1,
                        world.province(site).unwrap().name
                    ));
                }
                self.control.insert(site, Some(side));
                continue;
            }
            let victor = match power[0].cmp(&power[1]) {
                std::cmp::Ordering::Greater => Some(Country::Alder),
                std::cmp::Ordering::Less => Some(Country::Veyra),
                _ => None,
            };
            let mut fight = Battle {
                hour: self.hour + 1,
                site,
                power,
                bonuses,
                supplied,
                losses: [0; 2],
                control: None,
                retreats: vec![],
            };
            for &i in ids {
                let u = &mut self.units[i];
                let side = u.side.index();
                let lost = victor.is_some_and(|v| v != u.side);
                let before = u.strength;
                let damage = power[1 - side].div_ceil(count[side] * 2) + if lost { 6 } else { 0 };
                u.strength = before.saturating_sub(damage);
                u.stop();
                if lost && u.strength > 0 {
                    // Choose the closest safe neighbor to the depot, breaking
                    // ties by stable ID. A unit with no escape is captured.
                    let escape = world
                        .neighbors(site)
                        .unwrap()
                        .iter()
                        .copied()
                        .filter(|&p| !network::closed(site, p, self.hour))
                        .filter(|p| {
                            prior_control.as_ref().is_none_or(|held| {
                                !u.supply.path.is_empty() && held[p] == Some(u.side)
                            })
                        })
                        .filter(|p| {
                            sites
                                .get(p)
                                .is_none_or(|v| v.iter().all(|&j| sides[j] == u.side))
                        })
                        .filter(|p| fallback.get(p).is_none_or(|&s| s == u.side))
                        .filter_map(|p| {
                            network::path(world, p, network::depot(u.side), self.hour)
                                .map(|path| (network::hours(world, &path), p))
                        })
                        .min();
                    if let Some((_, to)) = escape {
                        u.at = to;
                        fallback.insert(to, u.side);
                        fight.retreats.push((u.id, to));
                    } else {
                        u.strength = 0
                    }
                }
                let loss = before - u.strength;
                self.losses[side] += loss;
                fight.losses[side] += loss;
            }
            let alive = |side| {
                ids.iter().any(|&i| {
                    self.units[i].side == side
                        && self.units[i].strength > 0
                        && self.units[i].at == site
                })
            };
            fight.control = match (alive(Country::Alder), alive(Country::Veyra)) {
                (true, false) => Some(Country::Alder),
                (false, true) => Some(Country::Veyra),
                _ => None,
            };
            self.control.insert(site, fight.control);
            self.battles.push(fight);
        }
        for (site, side) in fallback {
            self.control.insert(site, Some(side));
        }
    }
}
