//! V4 fronts are recorded in the same journal as manual marches. Automatic
//! responses are derived from the simulation, never recorded a second time.
use super::{Campaign, Command, Country, END, ProvinceId, SIDES, World};
use crate::network;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrontOrder {
    Hold,
    Auto,
    Commit,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Front {
    pub lead: usize,
    pub target: ProvinceId,
    pub automatic: bool,
    pub sent_to: Option<ProvinceId>,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operations {
    pub fronts: [Option<Front>; 2],
    pub isolated: [u32; 4],
    pub attrition: [u32; 2],
}

impl Campaign {
    pub fn operations(world: &World, seed: u32, player: Country) -> Self {
        let mut game = Self::strategy(world, seed, player);
        game.version = 4;
        game.operations = Some(Operations::default());
        let initial = game.forecast(world);
        for (u, s) in game.units.iter_mut().zip(initial) {
            u.supply = s;
        }
        game
    }

    pub fn front(&self, side: Country) -> Option<Front> {
        self.operations.as_ref()?.fronts[side.index()]
    }

    pub fn last_order_hour(&self, unit: usize) -> Option<u32> {
        self.orders
            .iter()
            .rev()
            .find(|c| c.unit == unit)
            .map(|c| c.hour)
    }

    // All callers have already validated the formation and route.
    pub(super) fn set_route(&mut self, world: &World, id: usize, route: &[ProvinceId]) -> bool {
        let u = self.units.iter_mut().find(|u| u.id == id).unwrap();
        if u.path == route[1..] {
            return false;
        }
        if route.len() == 1 {
            u.stop();
        } else {
            if u.path.first() != route.get(1) {
                u.remaining = network::hours(world, &route[..2]);
            }
            u.path = route[1..].to_vec();
        }
        self.changes[u.side.index()] += 1;
        true
    }

    pub(super) fn halt(&mut self, id: usize) {
        let u = self.units.iter_mut().find(|u| u.id == id).unwrap();
        if !u.path.is_empty() {
            u.stop();
            self.changes[u.side.index()] += 1;
        }
    }

    fn front_route(
        &self,
        w: &World,
        side: Country,
        id: usize,
        goal: ProvinceId,
        fresh: bool,
    ) -> Result<(Vec<ProvinceId>, u32), String> {
        let u = self.authorized(side, id)?;
        if u.at == goal {
            return Ok((vec![goal], 0));
        }
        let (route, hours) = self.preview(w, side, id, goal)?;
        let duration = if fresh {
            network::hours(w, &route)
        } else {
            hours
        };
        if self.hour + duration > END {
            return Err("Cannot arrive by H72".into());
        }
        Ok((route, duration))
    }

    pub fn front_order(
        &mut self,
        world: &World,
        side: Country,
        lead: usize,
        target: ProvinceId,
        action: FrontOrder,
    ) -> Result<(), String> {
        if self.operations.is_none() {
            return Err("Restart to enable front plans".into());
        }
        if self.hour >= END {
            return Err("Campaign ended".into());
        }
        let reserve = lead ^ 1;
        let next = match action {
            FrontOrder::Auto | FrontOrder::Hold => {
                let automatic = action == FrontOrder::Auto;
                let (route, _) = self.front_route(world, side, lead, target, false)?;
                self.authorized(side, reserve)?;
                // Check both routes before touching either brigade. A new
                // plan halts the reserve, so previous edge progress is lost.
                if automatic {
                    self.front_route(world, side, reserve, target, true)?;
                }
                self.set_route(world, lead, &route);
                self.halt(reserve);
                Some(Front {
                    lead,
                    target,
                    automatic,
                    sent_to: None,
                })
            }
            FrontOrder::Commit | FrontOrder::Stop => {
                let mut front = self
                    .front(side)
                    .filter(|f| f.lead == lead && f.target == target)
                    .ok_or("Select an active front")?;
                if action == FrontOrder::Stop {
                    self.halt(lead);
                    self.halt(reserve);
                    None
                } else {
                    if front.sent_to.is_some() {
                        return Err("Reserve already deployed".into());
                    }
                    let (route, _) = self.front_route(world, side, reserve, target, false)?;
                    self.set_route(world, reserve, &route);
                    front.sent_to = Some(target);
                    Some(front)
                }
            }
        };
        self.operations.as_mut().unwrap().fronts[side.index()] = next;
        self.orders.push(Command {
            hour: self.hour,
            side,
            unit: lead,
            target: Some(target),
            front: Some(action),
        });
        Ok(())
    }

    /// Trace the least costly supply corridor, first by the number of provinces
    /// to retake, then by travel time and first blocked province ID. An assault
    /// can receive supplies at its destination even before that site is secured.
    pub fn relief_target(
        &self,
        world: &World,
        side: Country,
        at: ProvinceId,
    ) -> Option<ProvinceId> {
        use std::{
            cmp::Reverse,
            collections::{BTreeMap, BinaryHeap},
        };

        let depot = network::depot(side);
        world.province(depot)?;
        world.province(at)?;
        let hostile = |p| self.control[&p] != Some(side);
        let lost = hostile(depot);
        let initial = (u32::from(lost), 0u32, lost.then_some(depot));
        let mut best = BTreeMap::from([(depot, initial)]);
        let mut queue = BinaryHeap::from([Reverse((initial, depot))]);
        while let Some(Reverse((cost, here))) = queue.pop() {
            if best[&here] != cost {
                continue;
            }
            let (cuts, hours, first) = cost;
            if here == at {
                return first;
            }
            for &next in world.neighbors(here)? {
                if network::closed(here, next, self.hour) {
                    continue;
                }
                let blocked = next != at && hostile(next);
                let candidate = (
                    cuts + u32::from(blocked),
                    hours + network::hours(world, &[here, next]),
                    first.or(blocked.then_some(next)),
                );
                if best.get(&next).is_none_or(|&known| candidate < known) {
                    best.insert(next, candidate);
                    queue.push(Reverse((candidate, next)));
                }
            }
        }
        None
    }

    // Do not reverse a recent order unless this is the last feasible departure.
    pub(super) fn release_reserves(&mut self, world: &World) {
        for side in SIDES {
            let Some(front) = self
                .front(side)
                .filter(|f| f.automatic && f.sent_to.is_none())
            else {
                continue;
            };
            let lead = self.unit(front.lead).unwrap();
            let reserve = front.lead ^ 1;
            let objective = self
                .front_route(world, side, reserve, front.target, false)
                .ok();
            let relief = if lead.strength > 0
                && network::field_path(world, side, lead.at, self.hour, &self.control).is_none()
            {
                self.relief_target(world, side, lead.at).and_then(|gap| {
                    self.front_route(world, side, reserve, gap, false)
                        .ok()
                        .map(|(route, _)| (gap, route))
                })
            } else {
                None
            };
            let (goal, route) = if let Some(relief) = relief {
                relief
            } else if let Some((route, hours)) = objective
                && (lead.strength == 0 || lead.path.is_empty() || self.hour + hours == END)
            {
                (front.target, route)
            } else {
                continue;
            };
            self.set_route(world, reserve, &route);
            self.operations.as_mut().unwrap().fronts[side.index()]
                .as_mut()
                .unwrap()
                .sent_to = Some(goal);
            self.messages.push(format!(
                "H{} · {side:?} reserve deployed to {}",
                self.hour,
                world.province(goal).unwrap().name
            ));
        }
    }

    // A disconnected supply path is different from an empty depot or a
    // weather bottleneck. Give two complete shifts to break the encirclement.
    pub(super) fn apply_isolation(&mut self) {
        let Some(ops) = &mut self.operations else {
            return;
        };
        for u in &mut self.units {
            let streak = &mut ops.isolated[u.id];
            if u.strength == 0 {
                continue;
            }
            if u.supply.path.is_empty() {
                *streak += 1;
                if *streak == 1 {
                    self.messages.push(format!(
                        "H{} · {:?} brigade {} encircled",
                        self.hour + 1,
                        u.side,
                        u.id % 2 + 1
                    ));
                }
                if *streak > 2 {
                    let lost = u.strength.min(2);
                    u.strength -= lost;
                    ops.attrition[u.side.index()] += lost;
                    self.losses[u.side.index()] += lost;
                    if u.strength == 0 {
                        u.stop();
                    }
                }
            } else if *streak > 0 {
                *streak = 0;
                self.messages.push(format!(
                    "H{} · {:?} brigade {} reconnected",
                    self.hour + 1,
                    u.side,
                    u.id % 2 + 1
                ));
            }
        }
    }
}
