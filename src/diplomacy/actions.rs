//! Diplomatic state types, atomic command validation, and deterministic
//! simultaneous batch resolution.
use super::{
    ALLIANCE_COST, AgreementId, AirMissionKind, AirMissionOrder, AirZone, AllianceId,
    CONVOY_BUILD_COUNT, CONVOY_BUILD_PC, CONVOY_BUILD_STEEL, CountryId, DiplomaticCampaign,
    EMBARGO_COST, LEAVE_ALLIANCE_COST, OfferId, ProposalId, RECON_COST_PC, RECON_DURATION_HOURS,
    REQUISITION_COOLDOWN, REQUISITION_COST, ReconSweep, SeaLaneId, Theater, UnitId, WAR_COST,
    WAR_ECONOMY_COST, WarId,
};
use crate::{
    industry::IndustryOrder,
    staff::{Doctrine, Kit, Technology},
    world::ProvinceId,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TradeGood {
    Steel,
    Cloth,
    Supplies,
}

impl TradeGood {
    pub fn label(self) -> &'static str {
        match self {
            Self::Steel => "Steel",
            Self::Cloth => "Cloth",
            Self::Supplies => "Supplies",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PolicyKind {
    /// Permanent +1 factory (4 -> 5) and +2 rifles/kits for 8 political capital.
    WarEconomy,
    /// Emergency +40 depot supplies, +2 steel and +2 cloth for 4 political capital (6h cooldown).
    RequisitionSupplies,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TerritoryTerm {
    /// Confirm or return province control to its pre-war legal owner.
    Return(ProvinceId),
    /// Transfer legal ownership and control of an occupied province to `to`.
    Transfer { province: ProvinceId, to: CountryId },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiplomacyAction {
    Move {
        unit: UnitId,
        target: ProvinceId,
    },
    CancelMove {
        unit: UnitId,
    },
    Industry(IndustryOrder),
    Research(Technology),
    Doctrine(Doctrine),
    Design {
        unit: UnitId,
        kit: Kit,
    },
    EnactPolicy(PolicyKind),
    SetEmbargo {
        target: CountryId,
        active: bool,
    },
    ProposeAlliance {
        target: CountryId,
    },
    AcceptAlliance {
        proposal: ProposalId,
    },
    RejectAlliance {
        proposal: ProposalId,
    },
    LeaveAlliance,
    DeclareWar {
        target: CountryId,
    },
    JoinWar {
        war: WarId,
    },
    ProposeTrade {
        to: CountryId,
        give_good: TradeGood,
        give_amount: u32,
        want_good: TradeGood,
        want_amount: u32,
    },
    AcceptTrade {
        offer: OfferId,
    },
    RejectTrade {
        offer: OfferId,
    },
    CancelTrade {
        agreement: AgreementId,
    },
    ProposePeace {
        war: WarId,
        to: CountryId,
        terms: Vec<TerritoryTerm>,
        truce_hours: u32,
    },
    AcceptPeace {
        proposal: ProposalId,
    },
    RejectPeace {
        proposal: ProposalId,
    },
    AssignEscorts {
        lane: SeaLaneId,
        count: u32,
    },
    AssignRaiders {
        lane: SeaLaneId,
        count: u32,
    },
    AssignAirMission {
        zone: AirZone,
        kind: AirMissionKind,
        wings: u32,
    },
    BuildConvoys,
    DeployRecon {
        target: ProvinceId,
    },
    SetCoalitionFocus {
        target: Option<ProvinceId>,
    },
}

impl DiplomacyAction {
    /// Canonical phase priority used when resolving simultaneous actions
    /// submitted in the same hour independent of input ordering.
    fn priority_rank(&self) -> u8 {
        match self {
            Self::AcceptPeace { .. } => 0,
            Self::RejectPeace { .. } => 1,
            Self::ProposePeace { .. } => 2,
            Self::AcceptAlliance { .. } => 3,
            Self::RejectAlliance { .. } => 4,
            Self::ProposeAlliance { .. } => 5,
            Self::LeaveAlliance => 6,
            Self::DeclareWar { .. } => 7,
            Self::JoinWar { .. } => 8,
            Self::SetEmbargo { .. } => 9,
            Self::CancelTrade { .. } => 10,
            Self::RejectTrade { .. } => 11,
            Self::AcceptTrade { .. } => 12,
            Self::ProposeTrade { .. } => 13,
            Self::EnactPolicy(_) => 14,
            Self::Industry(_)
            | Self::Research(_)
            | Self::Doctrine(_)
            | Self::Design { .. }
            | Self::BuildConvoys => 15,
            Self::AssignEscorts { .. }
            | Self::AssignRaiders { .. }
            | Self::AssignAirMission { .. }
            | Self::DeployRecon { .. }
            | Self::SetCoalitionFocus { .. } => 16,
            Self::CancelMove { .. } => 17,
            Self::Move { .. } => 18,
        }
    }

    fn tie_key(&self) -> (u32, u32) {
        match self {
            Self::AcceptPeace { proposal } | Self::RejectPeace { proposal } => (proposal.0, 0),
            Self::ProposePeace { war, to, .. } => (war.0, to.0),
            Self::AcceptAlliance { proposal } | Self::RejectAlliance { proposal } => {
                (proposal.0, 0)
            }
            Self::ProposeAlliance { target } | Self::DeclareWar { target } => (target.0, 0),
            Self::LeaveAlliance => (0, 0),
            Self::JoinWar { war } => (war.0, 0),
            Self::SetEmbargo { target, active } => (target.0, u32::from(*active)),
            Self::CancelTrade { agreement } => (agreement.0, 0),
            Self::RejectTrade { offer } | Self::AcceptTrade { offer } => (offer.0, 0),
            Self::ProposeTrade {
                to,
                give_amount,
                want_amount,
                ..
            } => (to.0, give_amount.saturating_mul(1000) + want_amount),
            Self::EnactPolicy(p) => (u32::from(*p == PolicyKind::RequisitionSupplies), 0),
            Self::Industry(_) => (1, 0),
            Self::Research(_) => (2, 0),
            Self::Doctrine(_) => (3, 0),
            Self::Design { unit, .. } => (unit.0, 0),
            Self::BuildConvoys => (4, 0),
            Self::AssignEscorts { lane, count } => (1, lane.0.saturating_mul(100) + count),
            Self::AssignRaiders { lane, count } => (2, lane.0.saturating_mul(100) + count),
            Self::AssignAirMission { zone, kind, wings } => {
                let kind_rank = match kind {
                    AirMissionKind::AirSuperiority => 3,
                    AirMissionKind::Interdiction => 4,
                    AirMissionKind::CloseAirSupport => 5,
                    AirMissionKind::Recon => 6,
                };
                let zone_key = match zone {
                    AirZone::Province(p) => p.0.saturating_mul(2),
                    AirZone::SeaLane(l) => l.0.saturating_mul(2) + 1,
                };
                (kind_rank, zone_key.saturating_mul(100) + wings)
            }
            Self::DeployRecon { target } => (7, target.0),
            Self::SetCoalitionFocus { target } => (8, target.map_or(0, |p| p.0)),
            Self::CancelMove { unit } => (unit.0, 0),
            Self::Move { unit, target } => (unit.0, target.0),
        }
    }

    pub(crate) fn sort_key(&self) -> (u8, (u32, u32)) {
        (self.priority_rank(), self.tie_key())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedAction {
    pub hour: u32,
    pub actor: CountryId,
    pub action: DiplomacyAction,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alliance {
    pub id: AllianceId,
    pub name: String,
    pub members: BTreeSet<CountryId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct War {
    pub id: WarId,
    pub name: String,
    pub leader_attacker: CountryId,
    pub leader_defender: CountryId,
    pub attackers: BTreeSet<CountryId>,
    pub defenders: BTreeSet<CountryId>,
    pub started_hour: u32,
}

impl War {
    pub fn contains(&self, c: CountryId) -> bool {
        self.attackers.contains(&c) || self.defenders.contains(&c)
    }

    pub fn opposing(&self, a: CountryId, b: CountryId) -> bool {
        (self.attackers.contains(&a) && self.defenders.contains(&b))
            || (self.attackers.contains(&b) && self.defenders.contains(&a))
    }

    pub fn same_side(&self, a: CountryId, b: CountryId) -> bool {
        (self.attackers.contains(&a) && self.attackers.contains(&b))
            || (self.defenders.contains(&a) && self.defenders.contains(&b))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Truce {
    pub a: CountryId,
    pub b: CountryId,
    pub until: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllianceProposal {
    pub id: ProposalId,
    pub from: CountryId,
    pub to: CountryId,
    pub created_hour: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeOffer {
    pub id: OfferId,
    pub from: CountryId,
    pub to: CountryId,
    pub give_good: TradeGood,
    pub give_amount: u32,
    pub want_good: TradeGood,
    pub want_amount: u32,
    pub created_hour: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeAgreement {
    pub id: AgreementId,
    pub from: CountryId,
    pub to: CountryId,
    pub give_good: TradeGood,
    pub give_amount: u32,
    pub want_good: TradeGood,
    pub want_amount: u32,
    pub last_status: String,
    pub transfers: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeaceProposal {
    pub id: ProposalId,
    pub war_id: WarId,
    pub proposer: CountryId,
    pub recipient: CountryId,
    pub terms: Vec<TerritoryTerm>,
    pub truce_hours: u32,
    pub created_hour: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Treaty {
    pub war_id: WarId,
    pub hour: u32,
    pub proposer: CountryId,
    pub recipient: CountryId,
    pub attackers: BTreeSet<CountryId>,
    pub defenders: BTreeSet<CountryId>,
    pub terms: Vec<TerritoryTerm>,
    pub truce_until: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiplomacyBattle {
    pub hour: u32,
    pub site: ProvinceId,
    pub power: BTreeMap<CountryId, u32>,
    pub bonuses: BTreeMap<CountryId, u32>,
    pub supplied: BTreeMap<CountryId, u32>,
    pub losses: BTreeMap<CountryId, u32>,
    pub control: Option<CountryId>,
    pub retreats: Vec<(UnitId, ProvinceId)>,
}

impl DiplomaticCampaign {
    pub fn good_stock(&self, country: CountryId, good: TradeGood) -> u32 {
        let Some(state) = self.countries.get(&country) else {
            return 0;
        };
        match good {
            TradeGood::Steel => state.industry.steel,
            TradeGood::Cloth => state.industry.cloth,
            TradeGood::Supplies => state.stock,
        }
    }

    pub(crate) fn add_good(&mut self, country: CountryId, good: TradeGood, amount: u32) {
        let state = self.countries.get_mut(&country).expect("validated country");
        match good {
            TradeGood::Steel => state.industry.steel += amount,
            TradeGood::Cloth => state.industry.cloth += amount,
            TradeGood::Supplies => state.stock += amount,
        }
    }

    pub(crate) fn sub_good(&mut self, country: CountryId, good: TradeGood, amount: u32) {
        let state = self.countries.get_mut(&country).expect("validated country");
        match good {
            TradeGood::Steel => state.industry.steel -= amount,
            TradeGood::Cloth => state.industry.cloth -= amount,
            TradeGood::Supplies => state.stock -= amount,
        }
    }

    /// A trade route is open iff both countries control their own depots and
    /// some path connects those depots without crossing territory controlled by
    /// an enemy of either country or a country embargoing either party (and any
    /// sea lane crossed has convoys and non-zero effective capacity).
    pub fn has_trade_route(&self, theater: &Theater, a: CountryId, b: CountryId) -> bool {
        if a == b || self.at_war(a, b) || self.embargoed(a, b) {
            return false;
        }
        let depot_a = self.depot(a);
        let depot_b = self.depot(b);
        if self.controller(depot_a) != Some(a) || self.controller(depot_b) != Some(b) {
            return false;
        }
        let passable = |p: ProvinceId| {
            let Some(ctrl) = self.controller(p) else {
                return false;
            };
            !self.at_war(ctrl, a)
                && !self.at_war(ctrl, b)
                && !self.embargoed(ctrl, a)
                && !self.embargoed(ctrl, b)
        };
        if self.maritime.is_none() {
            return theater
                .route(depot_a, depot_b, passable, passable)
                .is_some();
        }
        let ops = self.preview_maritime_ops(theater);
        let convoys_a = self.maritime_country(a).map_or(0, |c| c.convoys);
        let convoys_b = self.maritime_country(b).map_or(0, |c| c.convoys);
        theater
            .route_with_edges(depot_a, depot_b, true, passable, passable, |u, v| {
                let Some(lane) = theater.sea_lane_between(u, v) else {
                    return true;
                };
                if convoys_a == 0 && convoys_b == 0 {
                    return false;
                }
                let ok_a = convoys_a == 0 || ops.sea_lane_metrics(theater, self, a, lane.id).3 > 0;
                let ok_b = convoys_b == 0 || ops.sea_lane_metrics(theater, self, b, lane.id).3 > 0;
                ok_a && ok_b
            })
            .is_some()
    }

    pub fn preview_move(
        &self,
        theater: &Theater,
        actor: CountryId,
        unit_id: UnitId,
        target: ProvinceId,
    ) -> Result<(Vec<ProvinceId>, u32), String> {
        if self.hour >= self.end_hour {
            return Err("Campaign ended".into());
        }
        let u = self.unit(unit_id).ok_or("Unknown formation")?;
        if u.owner != actor {
            return Err("Cannot command another country's formation".into());
        }
        if u.strength == 0 {
            return Err("Formation lost".into());
        }
        if u.at == target {
            return Err("Already here".into());
        }
        if theater.province(target).is_none() {
            return Err("Unknown province".into());
        }
        if !self.can_enter(actor, target) {
            return Err("Cannot enter neutral territory (ally or declare war first)".into());
        }
        let route = if self.maritime.is_none() {
            theater
                .route(
                    u.at,
                    target,
                    |p| p == u.at || self.can_enter(actor, p),
                    |p| self.can_enter(actor, p),
                )
                .ok_or("No legal route (blocked by neutral territory)")?
        } else {
            let ops = self.preview_maritime_ops(theater);
            let convoys = self.maritime_country(actor).map_or(0, |c| c.convoys);
            match theater.route_with_edges(
                u.at,
                target,
                true,
                |p| p == u.at || self.can_enter(actor, p),
                |p| self.can_enter(actor, p),
                |from, to| {
                    let Some(lane) = theater.sea_lane_between(from, to) else {
                        return true;
                    };
                    if convoys == 0 {
                        return false;
                    }
                    let friendly_embark = self
                        .controller(from)
                        .is_some_and(|holder| self.are_allied(actor, holder));
                    friendly_embark && ops.sea_lane_metrics(theater, self, actor, lane.id).3 > 0
                },
            ) {
                Some(r) => r,
                None => {
                    // Provide an actionable reason when sea transit is what failed.
                    let theoretical = theater.route_with_edges(
                        u.at,
                        target,
                        true,
                        |p| p == u.at || self.can_enter(actor, p),
                        |p| self.can_enter(actor, p),
                        |_, _| true,
                    );
                    if theoretical.is_some() {
                        if convoys == 0 {
                            return Err("No convoys available for sea crossing".into());
                        }
                        return Err(
                            "Sea crossing blocked (lane cut by interdiction or hostile coast)"
                                .into(),
                        );
                    }
                    return Err("No legal route (blocked by neutral territory)".into());
                }
            }
        };
        let mut duration = theater.hours(&route);
        if u.path.first() == route.get(1) {
            duration = duration - theater.hours(&route[..2]) + u.remaining;
        }
        Ok((route, duration))
    }

    /// Resolve a batch of actions submitted simultaneously in the same hour
    /// using a documented deterministic priority and ID tie-break order.
    pub fn apply_simultaneous(
        &mut self,
        theater: &Theater,
        batch: &[(CountryId, DiplomacyAction)],
    ) -> Vec<Result<(), String>> {
        let mut indexed: Vec<_> = batch
            .iter()
            .enumerate()
            .map(|(i, (actor, action))| (i, *actor, action.clone()))
            .collect();
        indexed
            .sort_by_key(|(_, actor, action)| (action.priority_rank(), *actor, action.tie_key()));
        let mut results: Vec<Option<Result<(), String>>> = vec![None; batch.len()];
        for (idx, actor, action) in indexed {
            results[idx] = Some(self.apply(theater, actor, action));
        }
        results.into_iter().map(Option::unwrap).collect()
    }

    /// Validate and apply a single command atomically. Rejected commands leave
    /// all state unchanged and are never recorded in the replay journal.
    pub fn apply(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        action: DiplomacyAction,
    ) -> Result<(), String> {
        if self.hour >= self.end_hour {
            return Err("Campaign ended".into());
        }
        if !self.countries.contains_key(&actor) {
            return Err("Unknown country".into());
        }
        let recorded = action.clone();
        match action {
            DiplomacyAction::Move { unit, target } => {
                let (route, _) = self.preview_move(theater, actor, unit, target)?;
                let u = self
                    .units
                    .iter_mut()
                    .find(|u| u.id == unit)
                    .expect("validated unit");
                if u.path == route[1..] {
                    return Ok(());
                }
                if u.path.first() != route.get(1) {
                    u.remaining = theater.hours(&route[..2]);
                    u.sea_transit = theater.sea_lane_between(u.at, route[1]).map(|l| l.id);
                }
                u.path = route[1..].to_vec();
                self.countries.get_mut(&actor).unwrap().changes += 1;
            }
            DiplomacyAction::CancelMove { unit } => {
                let u = self.unit(unit).ok_or("Unknown formation")?;
                if u.owner != actor {
                    return Err("Cannot command another country's formation".into());
                }
                if u.strength == 0 {
                    return Err("Formation lost".into());
                }
                if u.path.is_empty() {
                    return Err("No active order".into());
                }
                let u = self.units.iter_mut().find(|u| u.id == unit).unwrap();
                u.stop();
                self.countries.get_mut(&actor).unwrap().changes += 1;
            }
            DiplomacyAction::Industry(order) => {
                let state = self.countries.get_mut(&actor).unwrap();
                state.industry.apply_with_limit(order, state.factories)?;
            }
            DiplomacyAction::Research(tech) => {
                let staff = &mut self.countries.get_mut(&actor).unwrap().staff;
                if staff.research.is_some() {
                    return Err("One research project per campaign".into());
                }
                staff.research = Some(tech);
            }
            DiplomacyAction::Doctrine(doctrine) => {
                self.countries.get_mut(&actor).unwrap().staff.doctrine = doctrine;
            }
            DiplomacyAction::Design { unit, kit } => {
                let u = self.unit(unit).ok_or("Unknown formation")?;
                if u.owner != actor {
                    return Err("Cannot design another country's formation".into());
                }
                if u.strength == 0 {
                    return Err("Formation lost".into());
                }
                self.countries
                    .get_mut(&actor)
                    .unwrap()
                    .staff
                    .designs
                    .insert(unit, kit);
            }
            DiplomacyAction::EnactPolicy(policy) => self.apply_policy(theater, actor, policy)?,
            DiplomacyAction::SetEmbargo { target, active } => {
                self.apply_embargo(theater, actor, target, active)?
            }
            DiplomacyAction::ProposeAlliance { target } => {
                self.propose_alliance(theater, actor, target)?
            }
            DiplomacyAction::AcceptAlliance { proposal } => {
                self.accept_alliance(theater, actor, proposal)?
            }
            DiplomacyAction::RejectAlliance { proposal } => {
                self.reject_alliance(actor, proposal)?
            }
            DiplomacyAction::LeaveAlliance => self.leave_alliance(theater, actor)?,
            DiplomacyAction::DeclareWar { target } => self.declare_war(theater, actor, target)?,
            DiplomacyAction::JoinWar { war } => self.join_war(theater, actor, war)?,
            DiplomacyAction::ProposeTrade {
                to,
                give_good,
                give_amount,
                want_good,
                want_amount,
            } => self.propose_trade(
                theater,
                actor,
                to,
                give_good,
                give_amount,
                want_good,
                want_amount,
            )?,
            DiplomacyAction::AcceptTrade { offer } => self.accept_trade(theater, actor, offer)?,
            DiplomacyAction::RejectTrade { offer } => self.reject_trade(actor, offer)?,
            DiplomacyAction::CancelTrade { agreement } => {
                self.cancel_trade(theater, actor, agreement)?
            }
            DiplomacyAction::ProposePeace {
                war,
                to,
                terms,
                truce_hours,
            } => self.propose_peace(theater, actor, war, to, terms, truce_hours)?,
            DiplomacyAction::AcceptPeace { proposal } => {
                self.accept_peace(theater, actor, proposal)?
            }
            DiplomacyAction::RejectPeace { proposal } => self.reject_peace(actor, proposal)?,
            DiplomacyAction::AssignEscorts { lane, count } => {
                self.assign_escorts(theater, actor, lane, count)?
            }
            DiplomacyAction::AssignRaiders { lane, count } => {
                self.assign_raiders(theater, actor, lane, count)?
            }
            DiplomacyAction::AssignAirMission { zone, kind, wings } => {
                self.assign_air_mission(theater, actor, zone, kind, wings)?
            }
            DiplomacyAction::BuildConvoys => self.build_convoys(theater, actor)?,
            DiplomacyAction::DeployRecon { target } => self.deploy_recon(theater, actor, target)?,
            DiplomacyAction::SetCoalitionFocus { target } => {
                self.set_coalition_focus(theater, actor, target)?
            }
        }
        self.orders.push(RecordedAction {
            hour: self.hour,
            actor,
            action: recorded,
        });
        Ok(())
    }

    fn country_name(theater: &Theater, id: CountryId) -> &str {
        theater
            .country(id)
            .map_or("Unknown", |spec| spec.name.as_str())
    }

    fn apply_policy(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        policy: PolicyKind,
    ) -> Result<(), String> {
        let state = self.countries.get_mut(&actor).unwrap();
        match policy {
            PolicyKind::WarEconomy => {
                if state.war_economy {
                    return Err("War Economy already enacted".into());
                }
                if state.political < WAR_ECONOMY_COST {
                    return Err(format!("Requires {WAR_ECONOMY_COST} political capital"));
                }
                state.political -= WAR_ECONOMY_COST;
                state.war_economy = true;
                state.factories += 1;
                state.industry.rifles += 2;
                state.industry.kits += 2;
                self.messages.push(format!(
                    "H{} · {} enacted War Economy (+1 factory, +2 rifles/kits)",
                    self.hour,
                    Self::country_name(theater, actor)
                ));
            }
            PolicyKind::RequisitionSupplies => {
                if state.requisition_cooldown > 0 {
                    return Err(format!(
                        "Requisition available in {}h",
                        state.requisition_cooldown
                    ));
                }
                if state.political < REQUISITION_COST {
                    return Err(format!("Requires {REQUISITION_COST} political capital"));
                }
                state.political -= REQUISITION_COST;
                state.requisition_cooldown = REQUISITION_COOLDOWN;
                state.stock += 40;
                state.industry.steel += 2;
                state.industry.cloth += 2;
                self.messages.push(format!(
                    "H{} · {} requisitioned emergency supplies (+40 stock, +2 steel/cloth)",
                    self.hour,
                    Self::country_name(theater, actor)
                ));
            }
        }
        Ok(())
    }

    fn apply_embargo(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        target: CountryId,
        active: bool,
    ) -> Result<(), String> {
        if actor == target {
            return Err("Cannot embargo yourself".into());
        }
        if !self.countries.contains_key(&target) {
            return Err("Unknown target country".into());
        }
        if active {
            if self.are_allied(actor, target) {
                return Err("Cannot embargo an ally".into());
            }
            if self.embargoes.contains(&(actor, target)) {
                return Err("Embargo already active".into());
            }
            if self.countries[&actor].political < EMBARGO_COST {
                return Err(format!("Requires {EMBARGO_COST} political capital"));
            }
            self.countries.get_mut(&actor).unwrap().political -= EMBARGO_COST;
            self.embargoes.insert((actor, target));
            self.cancel_deals_between(actor, target);
            self.messages.push(format!(
                "H{} · {} imposed trade embargo on {}",
                self.hour,
                Self::country_name(theater, actor),
                Self::country_name(theater, target)
            ));
        } else {
            if !self.embargoes.contains(&(actor, target)) {
                return Err("No active embargo to lift".into());
            }
            self.embargoes.remove(&(actor, target));
            self.messages.push(format!(
                "H{} · {} lifted trade embargo on {}",
                self.hour,
                Self::country_name(theater, actor),
                Self::country_name(theater, target)
            ));
        }
        Ok(())
    }

    fn cancel_deals_between(&mut self, a: CountryId, b: CountryId) {
        let same_pair = |x: CountryId, y: CountryId| (x == a && y == b) || (x == b && y == a);
        self.trade_offers.retain(|o| !same_pair(o.from, o.to));
        self.trade_agreements.retain(|g| !same_pair(g.from, g.to));
        self.alliance_proposals.retain(|p| !same_pair(p.from, p.to));
    }

    fn alliance_members_or_self(&self, c: CountryId) -> BTreeSet<CountryId> {
        if let Some(id) = self.alliance_of(c) {
            self.alliances[&id].members.clone()
        } else {
            BTreeSet::from([c])
        }
    }

    fn validate_alliance_pair(&self, a: CountryId, b: CountryId) -> Result<(), String> {
        if a == b {
            return Err("Cannot ally with yourself".into());
        }
        if !self.countries.contains_key(&b) {
            return Err("Unknown target country".into());
        }
        if self.are_allied(a, b) {
            return Err("Already in the same alliance".into());
        }
        if self.embargoed(a, b) {
            return Err("Lift embargoes before forming an alliance".into());
        }
        if let (Some(aa), Some(ab)) = (self.alliance_of(a), self.alliance_of(b))
            && aa != ab
        {
            return Err("Both countries already belong to different alliances".into());
        }
        let group_a = self.alliance_members_or_self(a);
        let group_b = self.alliance_members_or_self(b);
        for &x in &group_a {
            for &y in &group_b {
                if self.at_war(x, y) {
                    return Err("Cannot ally while hostilities exist between members".into());
                }
            }
        }
        Ok(())
    }

    fn propose_alliance(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        target: CountryId,
    ) -> Result<(), String> {
        self.validate_alliance_pair(actor, target)?;
        if self
            .alliance_proposals
            .iter()
            .any(|p| p.from == actor && p.to == target)
        {
            return Err("Alliance proposal already pending".into());
        }
        if self
            .alliance_proposals
            .iter()
            .any(|p| p.from == target && p.to == actor)
        {
            return Err("Incoming alliance proposal exists — accept it instead".into());
        }
        if self.countries[&actor].political < ALLIANCE_COST {
            return Err(format!("Requires {ALLIANCE_COST} political capital"));
        }
        self.countries.get_mut(&actor).unwrap().political -= ALLIANCE_COST;
        let id = ProposalId(self.alloc_id());
        self.alliance_proposals.push(AllianceProposal {
            id,
            from: actor,
            to: target,
            created_hour: self.hour,
        });
        self.messages.push(format!(
            "H{} · {} proposed an alliance to {}",
            self.hour,
            Self::country_name(theater, actor),
            Self::country_name(theater, target)
        ));
        Ok(())
    }

    fn accept_alliance(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        proposal: ProposalId,
    ) -> Result<(), String> {
        let pos = self
            .alliance_proposals
            .iter()
            .position(|p| p.id == proposal)
            .ok_or("Alliance proposal no longer exists")?;
        let prop = self.alliance_proposals[pos].clone();
        if prop.to != actor {
            return Err("Only the invited country can accept".into());
        }
        self.validate_alliance_pair(prop.from, prop.to)?;
        self.alliance_proposals.remove(pos);

        if let Some(aid) = self.alliance_of(prop.from) {
            self.alliances
                .get_mut(&aid)
                .unwrap()
                .members
                .insert(prop.to);
        } else if let Some(aid) = self.alliance_of(prop.to) {
            self.alliances
                .get_mut(&aid)
                .unwrap()
                .members
                .insert(prop.from);
        } else {
            let aid = AllianceId(self.alloc_id());
            let name = format!(
                "{}–{} Pact",
                Self::country_name(theater, prop.from),
                Self::country_name(theater, prop.to)
            );
            let members = BTreeSet::from([prop.from, prop.to]);
            self.alliances.insert(
                aid,
                Alliance {
                    id: aid,
                    name,
                    members,
                },
            );
        }
        self.messages.push(format!(
            "H{} · {} and {} formed an alliance",
            self.hour,
            Self::country_name(theater, prop.from),
            Self::country_name(theater, prop.to)
        ));
        self.refresh_intel(theater);
        Ok(())
    }

    fn reject_alliance(&mut self, actor: CountryId, proposal: ProposalId) -> Result<(), String> {
        let pos = self
            .alliance_proposals
            .iter()
            .position(|p| p.id == proposal)
            .ok_or("Alliance proposal no longer exists")?;
        let prop = &self.alliance_proposals[pos];
        if prop.to != actor && prop.from != actor {
            return Err("Not authorized to decline or withdraw this proposal".into());
        }
        self.alliance_proposals.remove(pos);
        Ok(())
    }

    fn leave_alliance(&mut self, theater: &Theater, actor: CountryId) -> Result<(), String> {
        let aid = self
            .alliance_of(actor)
            .ok_or("Country is not in an alliance")?;
        let members = self.alliances[&aid].members.clone();
        let in_shared_war = self.wars.values().any(|w| {
            w.contains(actor)
                && members
                    .iter()
                    .any(|&other| other != actor && w.same_side(actor, other))
        });
        if in_shared_war {
            return Err("Cannot leave alliance during a shared war".into());
        }
        if self.countries[&actor].political < LEAVE_ALLIANCE_COST {
            return Err(format!("Requires {LEAVE_ALLIANCE_COST} political capital"));
        }
        self.countries.get_mut(&actor).unwrap().political -= LEAVE_ALLIANCE_COST;
        let alliance = self.alliances.get_mut(&aid).unwrap();
        alliance.members.remove(&actor);
        if alliance.members.len() < 2 {
            self.alliances.remove(&aid);
        }
        self.displace_illegal_units(theater);
        self.refresh_intel(theater);
        self.messages.push(format!(
            "H{} · {} left its alliance",
            self.hour,
            Self::country_name(theater, actor)
        ));
        Ok(())
    }

    fn declare_war(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        target: CountryId,
    ) -> Result<(), String> {
        if actor == target {
            return Err("Cannot declare war on yourself".into());
        }
        if !self.countries.contains_key(&target) {
            return Err("Unknown target country".into());
        }
        if self.are_allied(actor, target) {
            return Err("Cannot declare war on an ally".into());
        }
        if self.at_war(actor, target) {
            return Err("Already at war with that country".into());
        }
        if let Some(until) = self.truce_until(actor, target) {
            return Err(format!("Active truce until H{until}"));
        }
        if self.countries[&actor].political < WAR_COST {
            return Err(format!("Requires {WAR_COST} political capital"));
        }
        self.countries.get_mut(&actor).unwrap().political -= WAR_COST;

        let mut attackers = BTreeSet::from([actor]);
        let mut defenders = BTreeSet::from([target]);
        if let Some(def_aid) = self.alliance_of(target) {
            for &ally in &self.alliances[&def_aid].members {
                if ally != target
                    && !self.are_allied(ally, actor)
                    && self.truce_until(ally, actor).is_none()
                {
                    defenders.insert(ally);
                }
            }
        }
        if let Some(atk_aid) = self.alliance_of(actor) {
            for &ally in &self.alliances[&atk_aid].members {
                if ally != actor
                    && !defenders.contains(&ally)
                    && defenders
                        .iter()
                        .all(|&d| !self.are_allied(ally, d) && self.truce_until(ally, d).is_none())
                {
                    attackers.insert(ally);
                }
            }
        }
        for &a in &attackers {
            for &d in &defenders {
                self.cancel_deals_between(a, d);
            }
        }
        let war_id = WarId(self.alloc_id());
        let name = format!(
            "{}–{} War",
            Self::country_name(theater, actor),
            Self::country_name(theater, target)
        );
        self.wars.insert(
            war_id,
            War {
                id: war_id,
                name: name.clone(),
                leader_attacker: actor,
                leader_defender: target,
                attackers,
                defenders,
                started_hour: self.hour,
            },
        );
        self.messages.push(format!(
            "H{} · {} declared war on {} ({name})",
            self.hour,
            Self::country_name(theater, actor),
            Self::country_name(theater, target)
        ));
        Ok(())
    }

    fn join_war(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        war_id: WarId,
    ) -> Result<(), String> {
        let war = self.wars.get(&war_id).ok_or("War is no longer active")?;
        if war.contains(actor) {
            return Err("Already participating in this war".into());
        }
        let ally_atk = war.attackers.iter().any(|&a| self.are_allied(actor, a));
        let ally_def = war.defenders.iter().any(|&d| self.are_allied(actor, d));
        if ally_atk == ally_def {
            return Err("Must be allied with exactly one side of the war".into());
        }
        let opponents: Vec<CountryId> = if ally_atk {
            war.defenders.iter().copied().collect()
        } else {
            war.attackers.iter().copied().collect()
        };
        for &opp in &opponents {
            if let Some(until) = self.truce_until(actor, opp) {
                return Err(format!("Active truce until H{until}"));
            }
        }
        for opp in opponents {
            self.cancel_deals_between(actor, opp);
        }
        let war = self.wars.get_mut(&war_id).unwrap();
        if ally_atk {
            war.attackers.insert(actor);
        } else {
            war.defenders.insert(actor);
        }
        self.messages.push(format!(
            "H{} · {} joined {}",
            self.hour,
            Self::country_name(theater, actor),
            war.name
        ));
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn propose_trade(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        to: CountryId,
        give_good: TradeGood,
        give_amount: u32,
        want_good: TradeGood,
        want_amount: u32,
    ) -> Result<(), String> {
        if actor == to {
            return Err("Cannot trade with yourself".into());
        }
        if !self.countries.contains_key(&to) {
            return Err("Unknown trade partner".into());
        }
        if give_amount == 0 || want_amount == 0 {
            return Err("Trade quantities must be positive".into());
        }
        if give_good == want_good {
            return Err("Trade must exchange two distinct goods".into());
        }
        if self.at_war(actor, to) {
            return Err("Cannot trade while at war".into());
        }
        if self.embargoed(actor, to) {
            return Err("Trade blocked by embargo".into());
        }
        if !self.has_trade_route(theater, actor, to) {
            return Err("No open trade route between depots".into());
        }
        if self.good_stock(actor, give_good) < give_amount {
            return Err(format!("Insufficient {} to offer", give_good.label()));
        }
        if self.trade_offers.iter().any(|o| {
            o.from == actor
                && o.to == to
                && o.give_good == give_good
                && o.give_amount == give_amount
                && o.want_good == want_good
                && o.want_amount == want_amount
        }) {
            return Err("Identical trade offer already pending".into());
        }
        let id = OfferId(self.alloc_id());
        self.trade_offers.push(TradeOffer {
            id,
            from: actor,
            to,
            give_good,
            give_amount,
            want_good,
            want_amount,
            created_hour: self.hour,
        });
        self.messages.push(format!(
            "H{} · {} offered {} {} for {} {} to {}",
            self.hour,
            Self::country_name(theater, actor),
            give_amount,
            give_good.label(),
            want_amount,
            want_good.label(),
            Self::country_name(theater, to)
        ));
        Ok(())
    }

    fn accept_trade(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        offer_id: OfferId,
    ) -> Result<(), String> {
        let pos = self
            .trade_offers
            .iter()
            .position(|o| o.id == offer_id)
            .ok_or("Trade offer no longer exists")?;
        let offer = self.trade_offers[pos].clone();
        if offer.to != actor {
            return Err("Only the recipient can accept a trade offer".into());
        }
        if self.at_war(offer.from, offer.to) {
            return Err("Cannot accept trade while at war".into());
        }
        if self.embargoed(offer.from, offer.to) {
            return Err("Trade blocked by embargo".into());
        }
        if !self.has_trade_route(theater, offer.from, offer.to) {
            return Err("No open trade route between depots".into());
        }
        if self.good_stock(offer.from, offer.give_good) < offer.give_amount {
            return Err("Proposer no longer has sufficient stock".into());
        }
        if self.good_stock(offer.to, offer.want_good) < offer.want_amount {
            return Err("Insufficient stock to accept trade".into());
        }
        // Atomic swap: remove offer, transfer goods conserving global totals, create agreement.
        self.trade_offers.remove(pos);
        self.sub_good(offer.from, offer.give_good, offer.give_amount);
        self.add_good(offer.to, offer.give_good, offer.give_amount);
        self.sub_good(offer.to, offer.want_good, offer.want_amount);
        self.add_good(offer.from, offer.want_good, offer.want_amount);

        let id = AgreementId(self.alloc_id());
        self.trade_agreements.push(TradeAgreement {
            id,
            from: offer.from,
            to: offer.to,
            give_good: offer.give_good,
            give_amount: offer.give_amount,
            want_good: offer.want_good,
            want_amount: offer.want_amount,
            last_status: "Active".into(),
            transfers: 1,
        });
        self.messages.push(format!(
            "H{} · {} accepted trade with {} ({} {} <-> {} {})",
            self.hour,
            Self::country_name(theater, offer.to),
            Self::country_name(theater, offer.from),
            offer.give_amount,
            offer.give_good.label(),
            offer.want_amount,
            offer.want_good.label()
        ));
        Ok(())
    }

    fn reject_trade(&mut self, actor: CountryId, offer_id: OfferId) -> Result<(), String> {
        let pos = self
            .trade_offers
            .iter()
            .position(|o| o.id == offer_id)
            .ok_or("Trade offer no longer exists")?;
        let offer = &self.trade_offers[pos];
        if offer.to != actor && offer.from != actor {
            return Err("Not authorized to reject or withdraw this offer".into());
        }
        self.trade_offers.remove(pos);
        Ok(())
    }

    fn cancel_trade(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        agreement_id: AgreementId,
    ) -> Result<(), String> {
        let pos = self
            .trade_agreements
            .iter()
            .position(|a| a.id == agreement_id)
            .ok_or("Trade agreement does not exist")?;
        let ag = &self.trade_agreements[pos];
        if ag.from != actor && ag.to != actor {
            return Err("Not authorized to cancel this trade agreement".into());
        }
        let other = if ag.from == actor { ag.to } else { ag.from };
        self.trade_agreements.remove(pos);
        self.messages.push(format!(
            "H{} · {} cancelled trade agreement with {}",
            self.hour,
            Self::country_name(theater, actor),
            Self::country_name(theater, other)
        ));
        Ok(())
    }

    pub fn validate_peace_terms(
        &self,
        war_id: WarId,
        proposer: CountryId,
        recipient: CountryId,
        terms: &[TerritoryTerm],
        truce_hours: u32,
    ) -> Result<(), String> {
        let war = self
            .wars
            .get(&war_id)
            .ok_or("War is already settled or unknown")?;
        if !war.opposing(proposer, recipient) {
            return Err("Peace must be negotiated between opposing belligerents".into());
        }
        if truce_hours == 0 || truce_hours > self.end_hour {
            return Err(format!(
                "Truce duration must be between 1 and {} hours",
                self.end_hour
            ));
        }
        let mut seen = BTreeSet::new();
        let mut projected_owned: BTreeMap<CountryId, usize> = self
            .countries
            .keys()
            .map(|&c| (c, self.owned_count(c)))
            .collect();
        for term in terms {
            let province = match term {
                TerritoryTerm::Return(p) | TerritoryTerm::Transfer { province: p, .. } => *p,
            };
            if !seen.insert(province) {
                return Err(format!(
                    "Contradictory or duplicate peace term for province {}",
                    province.0
                ));
            }
            let &current_owner = self
                .owners
                .get(&province)
                .ok_or("Peace term references unknown province")?;
            if !war.contains(current_owner) {
                return Err("Neutral territory cannot be settled in this war".into());
            }
            if let TerritoryTerm::Transfer { to, .. } = *term {
                if !war.opposing(current_owner, to) {
                    return Err("Transfers must go to an opposing belligerent".into());
                }
                if self.controller(province) != Some(to) {
                    return Err(
                        "Can only transfer a province occupied by the receiving country".into(),
                    );
                }
                let remaining = projected_owned.get_mut(&current_owner).unwrap();
                if *remaining <= 1 {
                    return Err("A country must retain at least one legal province".into());
                }
                *remaining -= 1;
                *projected_owned.get_mut(&to).unwrap() += 1;
            }
        }
        Ok(())
    }

    fn propose_peace(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        war_id: WarId,
        to: CountryId,
        terms: Vec<TerritoryTerm>,
        truce_hours: u32,
    ) -> Result<(), String> {
        self.validate_peace_terms(war_id, actor, to, &terms, truce_hours)?;
        let id = ProposalId(self.alloc_id());
        self.peace_proposals.push(PeaceProposal {
            id,
            war_id,
            proposer: actor,
            recipient: to,
            terms,
            truce_hours,
            created_hour: self.hour,
        });
        self.messages.push(format!(
            "H{} · {} proposed peace to {}",
            self.hour,
            Self::country_name(theater, actor),
            Self::country_name(theater, to)
        ));
        Ok(())
    }

    fn accept_peace(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        proposal_id: ProposalId,
    ) -> Result<(), String> {
        let pos = self
            .peace_proposals
            .iter()
            .position(|p| p.id == proposal_id)
            .ok_or("Peace proposal no longer exists")?;
        let prop = self.peace_proposals[pos].clone();
        if prop.recipient != actor {
            return Err("Only the proposal recipient can ratify peace".into());
        }
        // Re-validate atomically against current occupation before any state changes.
        self.validate_peace_terms(
            prop.war_id,
            prop.proposer,
            prop.recipient,
            &prop.terms,
            prop.truce_hours,
        )?;
        let war = self.wars.remove(&prop.war_id).expect("validated war");

        // 1. Apply explicit legal ownership transfers.
        for term in &prop.terms {
            if let TerritoryTerm::Transfer { province, to } = *term {
                self.owners.insert(province, to);
                self.controllers.insert(province, Some(to));
            }
        }
        // 2. Restore control of every remaining belligerent province that was
        // occupied by the opposing side or left contested.
        let provinces: Vec<ProvinceId> = self.owners.keys().copied().collect();
        for province in provinces {
            let owner = self.owners[&province];
            if !war.contains(owner) {
                continue;
            }
            let restore = match self.controllers[&province] {
                None => true,
                Some(ctrl) => war.opposing(owner, ctrl),
            };
            if restore {
                self.controllers.insert(province, Some(owner));
            }
        }
        // 3. Relocate any depot whose province changed legal owner.
        let country_ids: Vec<CountryId> = self.countries.keys().copied().collect();
        for cid in country_ids {
            let cur_depot = self.countries[&cid].depot;
            if self.owners[&cur_depot] != cid {
                let fallback = self
                    .owners
                    .iter()
                    .find(|&(_, &o)| o == cid)
                    .map(|(&p, _)| p)
                    .expect("validated at least one owned province");
                self.countries.get_mut(&cid).unwrap().depot = fallback;
            }
        }
        // 4. Clear all proposals for this war and record the truce and treaty.
        self.peace_proposals.retain(|p| p.war_id != prop.war_id);
        let truce_until = self.hour + prop.truce_hours;
        for &a in &war.attackers {
            for &d in &war.defenders {
                self.set_truce(a, d, truce_until);
            }
        }
        self.treaties.push(Treaty {
            war_id: prop.war_id,
            hour: self.hour,
            proposer: prop.proposer,
            recipient: prop.recipient,
            attackers: war.attackers,
            defenders: war.defenders,
            terms: prop.terms,
            truce_until,
        });
        // 5. Displace any troops stranded on now-neutral or returned soil.
        self.displace_illegal_units(theater);
        self.refresh_intel(theater);
        self.messages.push(format!(
            "H{} · Peace signed ending {} (truce until H{})",
            self.hour, war.name, truce_until
        ));
        Ok(())
    }

    fn reject_peace(&mut self, actor: CountryId, proposal_id: ProposalId) -> Result<(), String> {
        let pos = self
            .peace_proposals
            .iter()
            .position(|p| p.id == proposal_id)
            .ok_or("Peace proposal no longer exists")?;
        let prop = &self.peace_proposals[pos];
        if prop.recipient != actor && prop.proposer != actor {
            return Err("Not authorized to reject or withdraw this peace proposal".into());
        }
        self.peace_proposals.remove(pos);
        Ok(())
    }

    fn set_truce(&mut self, a: CountryId, b: CountryId, until: u32) {
        let (x, y) = if a <= b { (a, b) } else { (b, a) };
        if let Some(existing) = self.truces.iter_mut().find(|t| t.a == x && t.b == y) {
            existing.until = existing.until.max(until);
        } else {
            self.truces.push(Truce { a: x, b: y, until });
            self.truces.sort_by_key(|t| (t.a, t.b));
        }
    }

    fn assign_escorts(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        lane: SeaLaneId,
        count: u32,
    ) -> Result<(), String> {
        let Some(m) = &mut self.maritime else {
            return Err("Maritime operations are not active in this scenario".into());
        };
        if theater.sea_lane(lane).is_none() {
            return Err("Unknown sea lane".into());
        }
        let mc = m.countries.get_mut(&actor).ok_or("Unknown country")?;
        let other_used: u32 = mc
            .escort_orders
            .iter()
            .filter(|&(&l, _)| l != lane)
            .map(|(_, &c)| c)
            .sum();
        if other_used + count > mc.escorts {
            return Err(format!("Only {} naval escorts available", mc.escorts));
        }
        if count == 0 {
            mc.escort_orders.remove(&lane);
        } else {
            mc.escort_orders.insert(lane, count);
        }
        Ok(())
    }

    fn assign_raiders(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        lane: SeaLaneId,
        count: u32,
    ) -> Result<(), String> {
        let Some(m) = &mut self.maritime else {
            return Err("Maritime operations are not active in this scenario".into());
        };
        if theater.sea_lane(lane).is_none() {
            return Err("Unknown sea lane".into());
        }
        let mc = m.countries.get_mut(&actor).ok_or("Unknown country")?;
        let other_used: u32 = mc
            .raider_orders
            .iter()
            .filter(|&(&l, _)| l != lane)
            .map(|(_, &c)| c)
            .sum();
        if other_used + count > mc.raiders {
            return Err(format!("Only {} naval raiders available", mc.raiders));
        }
        if count == 0 {
            mc.raider_orders.remove(&lane);
        } else {
            mc.raider_orders.insert(lane, count);
        }
        Ok(())
    }

    fn assign_air_mission(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        zone: AirZone,
        kind: AirMissionKind,
        wings: u32,
    ) -> Result<(), String> {
        let Some(m) = &mut self.maritime else {
            return Err("Air operations are not active in this scenario".into());
        };
        match zone {
            AirZone::Province(p) => {
                if theater.province(p).is_none() {
                    return Err("Unknown air target province".into());
                }
            }
            AirZone::SeaLane(l) => {
                if theater.sea_lane(l).is_none() {
                    return Err("Unknown air target sea lane".into());
                }
                if kind == AirMissionKind::CloseAirSupport {
                    return Err("Close Air Support must target a province".into());
                }
            }
        }
        let mc = m.countries.get_mut(&actor).ok_or("Unknown country")?;
        let other_used: u32 = mc
            .air_missions
            .iter()
            .filter(|&(&z, _)| z != zone)
            .map(|(_, o)| o.wings)
            .sum();
        if other_used + wings > mc.air_wings {
            return Err(format!("Only {} air wings available", mc.air_wings));
        }
        if wings == 0 {
            mc.air_missions.remove(&zone);
        } else {
            mc.air_missions
                .insert(zone, AirMissionOrder { kind, wings });
        }
        Ok(())
    }

    fn build_convoys(&mut self, theater: &Theater, actor: CountryId) -> Result<(), String> {
        if self.maritime.is_none() {
            return Err("Maritime operations are not active in this scenario".into());
        }
        let holds_port_or_depot = self.controller(self.depot(actor)) == Some(actor)
            || theater
                .ports()
                .iter()
                .any(|&p| self.controller(p) == Some(actor));
        if !holds_port_or_depot {
            return Err("Requires a controlled port or depot to build convoys".into());
        }
        let state = self.countries.get(&actor).ok_or("Unknown country")?;
        if state.industry.steel < CONVOY_BUILD_STEEL {
            return Err(format!("Requires {CONVOY_BUILD_STEEL} steel"));
        }
        if state.political < CONVOY_BUILD_PC {
            return Err(format!("Requires {CONVOY_BUILD_PC} political capital"));
        }
        let state = self.countries.get_mut(&actor).unwrap();
        state.industry.steel -= CONVOY_BUILD_STEEL;
        state.political -= CONVOY_BUILD_PC;
        self.maritime
            .as_mut()
            .unwrap()
            .countries
            .get_mut(&actor)
            .unwrap()
            .convoys += CONVOY_BUILD_COUNT;
        self.messages.push(format!(
            "H{} · {} commissioned +{CONVOY_BUILD_COUNT} convoys",
            self.hour,
            Self::country_name(theater, actor)
        ));
        Ok(())
    }

    fn deploy_recon(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        target: ProvinceId,
    ) -> Result<(), String> {
        if self.intel.is_none() {
            return Err("Intelligence & fog of war are not active in this campaign".into());
        }
        let prov_name = theater
            .province(target)
            .ok_or("Unknown recon target province")?
            .name
            .clone();
        if self.countries[&actor].political < RECON_COST_PC {
            return Err(format!("Requires {RECON_COST_PC} political capital"));
        }
        self.countries.get_mut(&actor).unwrap().political -= RECON_COST_PC;
        let expires_hour = self.hour + RECON_DURATION_HOURS;
        let ci = self
            .intel
            .as_mut()
            .unwrap()
            .countries
            .get_mut(&actor)
            .unwrap();
        if let Some(existing) = ci.recon_sweeps.iter_mut().find(|s| s.target == target) {
            existing.expires_hour = existing.expires_hour.max(expires_hour);
        } else {
            ci.recon_sweeps.push(ReconSweep {
                target,
                expires_hour,
            });
            ci.recon_sweeps.sort_by_key(|s| (s.target, s.expires_hour));
        }
        ci.recon_sweeps_run += 1;
        self.refresh_intel(theater);
        self.messages.push(format!(
            "H{} · {} deployed recon sweep over {prov_name} (until H{expires_hour})",
            self.hour,
            Self::country_name(theater, actor)
        ));
        Ok(())
    }

    fn set_coalition_focus(
        &mut self,
        theater: &Theater,
        actor: CountryId,
        target: Option<ProvinceId>,
    ) -> Result<(), String> {
        if self.intel.is_none() {
            return Err("Coalition planning requires Intel mode (v7)".into());
        }
        if let Some(p) = target
            && theater.province(p).is_none()
        {
            return Err("Unknown coalition focus province".into());
        }
        self.intel
            .as_mut()
            .unwrap()
            .countries
            .get_mut(&actor)
            .unwrap()
            .coalition_focus = target;
        if let Some(p) = target {
            let pname = theater.province(p).unwrap().name.as_str();
            self.messages.push(format!(
                "H{} · {} shared coalition focus: {pname}",
                self.hour,
                Self::country_name(theater, actor)
            ));
        }
        Ok(())
    }
}
