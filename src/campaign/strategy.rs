//! Version 3 keeps production and staff decisions separate from the v2
//! movement trace. Both journals are replayed before the corresponding tick.
use super::{Campaign, Country, END, Formation, ProvinceId, SIDES, World};
use crate::{
    industry::{Industry, IndustryOrder},
    staff::{Staff, StaffOrder},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Change {
    Production(IndustryOrder),
    Staff(StaffOrder),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Strategy {
    pub industry: [Industry; 2],
    pub staff: [Staff; 2],
    decisions: Vec<(u32, Country, Change)>,
}

pub struct GroupPlan {
    /// Formation ID and hours of travel remaining on the proposed route.
    pub arrivals: Vec<(usize, u32)>,
    pub assigned: bool,
}

impl Campaign {
    pub fn strategy(world: &World, seed: u32, player: Country) -> Self {
        let mut game = Self::new(world, seed, player);
        game.version = 3;
        game.strategy = Some(Strategy::default());
        game
    }
    pub fn has_decisions(&self) -> bool {
        !self.orders.is_empty()
            || self
                .strategy
                .as_ref()
                .is_some_and(|s| !s.decisions.is_empty())
    }
    fn decide(&mut self, side: Country, change: Change) -> Result<(), String> {
        if self.hour >= END {
            return Err("Campaign ended".into());
        }
        let state = self
            .strategy
            .as_mut()
            .ok_or("Restart to enable strategy orders")?;
        match &change {
            Change::Production(order) => state.industry[side.index()].apply(*order)?,
            Change::Staff(order) => state.staff[side.index()].apply(*order)?,
        }
        state.decisions.push((self.hour, side, change));
        Ok(())
    }
    pub fn industry_order(&mut self, side: Country, order: IndustryOrder) -> Result<(), String> {
        self.decide(side, Change::Production(order))
    }
    pub fn staff_order(&mut self, side: Country, order: StaffOrder) -> Result<(), String> {
        self.decide(side, Change::Staff(order))
    }
    pub fn grouped(&self, side: Country) -> bool {
        self.front(side).is_none()
            && self
                .strategy
                .as_ref()
                .is_some_and(|s| s.staff[side.index()].grouped)
    }
    pub fn bonus(&self, unit: &Formation, holding: bool) -> u32 {
        self.strategy.as_ref().map_or(0, |s| {
            s.staff[unit.side.index()].bonus(unit.id % 2, holding)
        })
    }
    // A group order cannot leave one member marching after another rejected
    // the destination. Check all routes and their deadline before committing.
    pub fn group_plan(
        &self,
        world: &World,
        side: Country,
        to: ProvinceId,
    ) -> Result<GroupPlan, String> {
        if !self.grouped(side) {
            return Err("Group not linked".into());
        }
        let mut arrivals = Vec::new();
        let mut assigned = true;
        for u in self
            .units
            .iter()
            .filter(|u| u.side == side && u.strength > 0)
        {
            self.authorized(side, u.id)?;
            let duration = if u.at == to {
                assigned &= u.path.is_empty();
                0
            } else {
                let (route, hours) = self.preview(world, side, u.id, to)?;
                // A reopened rail link may shorten a march to the same target.
                assigned &= route[1..] == u.path;
                hours
            };
            if self.hour + duration > END {
                return Err("Group cannot reach the target by H72".into());
            }
            arrivals.push((u.id, duration));
        }
        if arrivals.is_empty() {
            return Err("No active brigades".into());
        }
        Ok(GroupPlan { arrivals, assigned })
    }
    pub fn group_order(
        &mut self,
        world: &World,
        side: Country,
        to: ProvinceId,
    ) -> Result<(), String> {
        for (id, hours) in self.group_plan(world, side, to)?.arrivals {
            if hours > 0 {
                self.order(world, side, id, to)?;
            } else if !self.unit(id).unwrap().path.is_empty() {
                self.cancel(side, id)?;
            }
        }
        Ok(())
    }
    pub fn cancel_group(&mut self, side: Country) -> Result<(), String> {
        if !self.grouped(side) {
            return Err("Group not linked".into());
        }
        let ids: Vec<_> = self
            .units
            .iter()
            .filter(|u| u.side == side && !u.path.is_empty())
            .map(|u| u.id)
            .collect();
        if ids.is_empty() {
            return Err("No active march".into());
        }
        for id in ids {
            self.cancel(side, id)?
        }
        Ok(())
    }
    pub(super) fn finish_hour(&mut self, world: &World) {
        if let Some(strategy) = &mut self.strategy {
            for side in SIDES {
                strategy.industry[side.index()].tick(side, &mut self.units, &self.control, world);
                strategy.staff[side.index()].tick();
            }
        }
    }

    pub(super) fn reconstruct(world: &World, saved: &Self) -> Option<Self> {
        if saved.hour > END {
            return None;
        }
        let mut replay = match (saved.version, &saved.strategy) {
            (2, None) => Self::new(world, saved.seed, saved.player),
            (3, Some(_)) => Self::strategy(world, saved.seed, saved.player),
            (4, Some(_)) => Self::operations(world, saved.seed, saved.player),
            _ => return None,
        };
        let mut moves = saved.orders.iter().peekable();
        let mut decisions = saved
            .strategy
            .iter()
            .flat_map(|s| s.decisions.iter())
            .peekable();
        for h in 0..=saved.hour {
            while decisions.peek().is_some_and(|change| change.0 == h) {
                let (_, side, order) = decisions.next()?;
                replay.decide(*side, order.clone()).ok()?;
            }
            while moves.peek().is_some_and(|cmd| cmd.hour == h) {
                let cmd = moves.next()?;
                match (cmd.front, cmd.target) {
                    (Some(action), Some(to)) => {
                        replay.front_order(world, cmd.side, cmd.unit, to, action)
                    }
                    (Some(_), None) => return None,
                    (None, Some(to)) => replay.order(world, cmd.side, cmd.unit, to),
                    (None, None) => replay.cancel(cmd.side, cmd.unit),
                }
                .ok()?;
            }
            if h < saved.hour {
                replay.tick(world)
            }
        }
        (&replay == saved).then_some(replay)
    }
}
