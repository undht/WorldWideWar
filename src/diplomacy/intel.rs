//! Intelligence, fog of war, reconnaissance, allied shared sight and strict
//! observation separation (`IntelView`) for v7 campaigns.
use super::{
    AirMissionKind, AirZone, Alliance, AllianceId, AllianceProposal, CountryId, CountryState,
    DiplomaticCampaign, MaritimeCountry, PeaceProposal, SeaLaneId, Theater, TheaterUnit,
    TradeAgreement, TradeGood, TradeOffer, Treaty, Truce, UnitId, War, WarId,
};
use crate::{
    network::{self, Weather},
    world::ProvinceId,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const VERSION_INTEL: u8 = 7;
pub const RECON_COST_PC: u32 = 2;
pub const RECON_DURATION_HOURS: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SightSource {
    Own,
    Ally,
    Recon,
    Combat,
}

/// Strictly observable summary of a foreign unit. Deliberately omits `path`,
/// `remaining`, `sea_transit`, `supply` and `isolated` so secret orders never
/// leak into `IntelView` or AI decisions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedUnit {
    pub id: UnitId,
    pub owner: CountryId,
    pub at: ProvinceId,
    pub strength: u32,
    pub seen_hour: u32,
    pub source: SightSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconSweep {
    pub target: ProvinceId,
    pub expires_hour: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountryIntel {
    /// Last known `(controller, seen_hour)` per province.
    pub observed_controllers: BTreeMap<ProvinceId, (Option<CountryId>, u32)>,
    /// Last known enemy/foreign unit sightings (never includes enemy orders).
    pub observed_units: BTreeMap<UnitId, ObservedUnit>,
    /// Active PC-funded land reconnaissance sweeps (`expires_hour > hour`).
    pub recon_sweeps: Vec<ReconSweep>,
    /// Last experienced `(raw_interdiction, seen_hour)` on watched/patrolled sea lanes.
    pub observed_lane_threat: BTreeMap<SeaLaneId, (u32, u32)>,
    /// Voluntary strategic focus shared exclusively with alliance members.
    pub coalition_focus: Option<ProvinceId>,
    pub observations_made: u32,
    pub coalition_shares: u32,
    pub recon_sweeps_run: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntelState {
    pub countries: BTreeMap<CountryId, CountryIntel>,
}

impl IntelState {
    pub fn from_theater(theater: &Theater) -> Self {
        let countries = theater
            .countries()
            .iter()
            .map(|c| (c.id, CountryIntel::default()))
            .collect();
        Self { countries }
    }
}

/// Completely detached, strictly observable snapshot for one country.
/// Contains NO hidden enemy march orders, stocks, unseen units, or unwatched
/// enemy naval/air assignments — preventing information leaks at compile time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntelView {
    pub viewer: CountryId,
    pub hour: u32,
    pub end_hour: u32,
    pub seed: u32,
    pub player: CountryId,
    pub own_country: CountryState,
    pub own_maritime: Option<MaritimeCountry>,
    pub my_units: Vec<TheaterUnit>,
    pub allied_units: Vec<TheaterUnit>,
    pub allied_depots: BTreeMap<CountryId, ProvinceId>,
    pub countries: BTreeSet<CountryId>,
    pub alliances: BTreeMap<AllianceId, Alliance>,
    pub wars: BTreeMap<WarId, War>,
    pub truces: Vec<Truce>,
    pub embargoes: BTreeSet<(CountryId, CountryId)>,
    pub alliance_proposals: Vec<AllianceProposal>,
    pub trade_offers: Vec<TradeOffer>,
    pub trade_agreements: Vec<TradeAgreement>,
    pub peace_proposals: Vec<PeaceProposal>,
    pub treaties: Vec<Treaty>,
    pub owners: BTreeMap<ProvinceId, CountryId>,
    pub visible_provinces: BTreeSet<ProvinceId>,
    pub observed_controllers: BTreeMap<ProvinceId, (Option<CountryId>, u32)>,
    pub observed_enemy_units: Vec<ObservedUnit>,
    pub observed_lane_threat: BTreeMap<SeaLaneId, (u32, u32)>,
    pub coalition_focuses: BTreeMap<CountryId, ProvinceId>,
    pub active_recon: Vec<ReconSweep>,
    pub enemy_estimated_strength: BTreeMap<CountryId, u32>,
}

impl IntelView {
    /// Build a strictly separated observable snapshot for `viewer` from the
    /// authoritative campaign state (reading stored observations in `v7`, or
    /// full public state in `v5`/`v6`).
    pub fn from_campaign(theater: &Theater, game: &DiplomaticCampaign, viewer: CountryId) -> Self {
        let own_country = game.countries[&viewer].clone();
        let own_maritime = game.maritime_country(viewer).cloned();
        let mut my_units: Vec<TheaterUnit> = game
            .units
            .iter()
            .filter(|u| u.owner == viewer)
            .cloned()
            .collect();
        my_units.sort_unstable_by_key(|u| u.id);

        let mut allied_units: Vec<TheaterUnit> = game
            .units
            .iter()
            .filter(|u| u.owner != viewer && game.are_allied(viewer, u.owner))
            .cloned()
            .collect();
        allied_units.sort_unstable_by_key(|u| u.id);

        let allied_depots: BTreeMap<CountryId, ProvinceId> = game
            .countries
            .iter()
            .filter(|&(&cid, _)| game.are_allied(viewer, cid))
            .map(|(&cid, cs)| (cid, cs.depot))
            .collect();

        let (
            visible_provinces,
            observed_controllers,
            observed_enemy_units,
            observed_lane_threat,
            coalition_focuses,
            active_recon,
        ) = if let Some(intel) = &game.intel {
            let ci = &intel.countries[&viewer];
            let visible: BTreeSet<ProvinceId> = game
                .visible_provinces_with_sources(theater, viewer)
                .into_keys()
                .collect();
            let mut obs_enemy: Vec<ObservedUnit> = ci
                .observed_units
                .values()
                .filter(|u| u.owner != viewer && !game.are_allied(viewer, u.owner))
                .cloned()
                .collect();
            obs_enemy.sort_unstable_by_key(|u| u.id);

            let mut focuses = BTreeMap::new();
            for (&cid, oci) in &intel.countries {
                if game.are_allied(viewer, cid)
                    && let Some(target) = oci.coalition_focus
                {
                    focuses.insert(cid, target);
                }
            }
            (
                visible,
                ci.observed_controllers.clone(),
                obs_enemy,
                ci.observed_lane_threat.clone(),
                focuses,
                ci.recon_sweeps.clone(),
            )
        } else {
            // Non-fog v5/v6 fallback: full map transparency.
            let visible: BTreeSet<ProvinceId> = theater.provinces().iter().map(|p| p.id).collect();
            let obs_ctrl: BTreeMap<ProvinceId, (Option<CountryId>, u32)> = game
                .controllers
                .iter()
                .map(|(&p, &c)| (p, (c, game.hour)))
                .collect();
            let mut obs_enemy: Vec<ObservedUnit> = game
                .units
                .iter()
                .filter(|u| {
                    u.strength > 0 && u.owner != viewer && !game.are_allied(viewer, u.owner)
                })
                .map(|u| ObservedUnit {
                    id: u.id,
                    owner: u.owner,
                    at: u.at,
                    strength: u.strength,
                    seen_hour: game.hour,
                    source: SightSource::Own,
                })
                .collect();
            obs_enemy.sort_unstable_by_key(|u| u.id);
            (
                visible,
                obs_ctrl,
                obs_enemy,
                BTreeMap::new(),
                BTreeMap::new(),
                Vec::new(),
            )
        };

        let mut enemy_estimated_strength: BTreeMap<CountryId, u32> = BTreeMap::new();
        for u in &observed_enemy_units {
            if game.at_war(viewer, u.owner) {
                *enemy_estimated_strength.entry(u.owner).or_insert(0) += u.strength;
            }
        }

        // Filter treaties/diplomacy proposals to publicly relevant entries.
        let alliance_proposals = game
            .alliance_proposals
            .iter()
            .filter(|p| p.from == viewer || p.to == viewer || game.are_allied(viewer, p.from))
            .cloned()
            .collect();
        let trade_offers = game
            .trade_offers
            .iter()
            .filter(|o| o.from == viewer || o.to == viewer)
            .cloned()
            .collect();
        let trade_agreements = game
            .trade_agreements
            .iter()
            .filter(|a| a.from == viewer || a.to == viewer)
            .cloned()
            .collect();
        let peace_proposals = game
            .peace_proposals
            .iter()
            .filter(|p| p.proposer == viewer || p.recipient == viewer)
            .cloned()
            .collect();

        Self {
            viewer,
            hour: game.hour,
            end_hour: game.end_hour,
            seed: game.seed,
            player: game.player,
            own_country,
            own_maritime,
            my_units,
            allied_units,
            allied_depots,
            countries: game.countries.keys().copied().collect(),
            alliances: game.alliances.clone(),
            wars: game.wars.clone(),
            truces: game.truces.clone(),
            embargoes: game.embargoes.clone(),
            alliance_proposals,
            trade_offers,
            trade_agreements,
            peace_proposals,
            treaties: game.treaties.clone(),
            owners: game.owners.clone(),
            visible_provinces,
            observed_controllers,
            observed_enemy_units,
            observed_lane_threat,
            coalition_focuses,
            active_recon,
            enemy_estimated_strength,
        }
    }

    pub fn alliance_of(&self, country: CountryId) -> Option<AllianceId> {
        self.alliances
            .values()
            .find(|a| a.members.contains(&country))
            .map(|a| a.id)
    }

    pub fn are_allied(&self, a: CountryId, b: CountryId) -> bool {
        a == b
            || self
                .alliance_of(a)
                .is_some_and(|id| self.alliance_of(b) == Some(id))
    }

    pub fn at_war(&self, a: CountryId, b: CountryId) -> bool {
        if a == b {
            return false;
        }
        self.wars.values().any(|w| {
            (w.attackers.contains(&a) && w.defenders.contains(&b))
                || (w.attackers.contains(&b) && w.defenders.contains(&a))
        })
    }

    pub fn embargoed(&self, a: CountryId, b: CountryId) -> bool {
        self.embargoes.contains(&(a, b)) || self.embargoes.contains(&(b, a))
    }

    pub fn good_stock(&self, good: TradeGood) -> u32 {
        match good {
            TradeGood::Steel => self.own_country.industry.steel,
            TradeGood::Cloth => self.own_country.industry.cloth,
            TradeGood::Supplies => self.own_country.stock,
        }
    }

    /// Observed controller if known; falls back to legal owner only for unseen provinces.
    pub fn believed_controller(&self, p: ProvinceId) -> Option<CountryId> {
        self.observed_controllers
            .get(&p)
            .map(|&(c, _)| c)
            .unwrap_or_else(|| self.owners.get(&p).copied())
    }

    pub fn can_believed_enter(&self, p: ProvinceId) -> bool {
        let Some(&owner) = self.owners.get(&p) else {
            return false;
        };
        match self.believed_controller(p) {
            Some(holder) => {
                self.are_allied(self.viewer, holder) || self.at_war(self.viewer, holder)
            }
            None => self.are_allied(self.viewer, owner) || self.at_war(self.viewer, owner),
        }
    }

    pub fn preview_move(
        &self,
        theater: &Theater,
        unit_id: UnitId,
        target: ProvinceId,
    ) -> Option<(Vec<ProvinceId>, u32)> {
        if self.hour >= self.end_hour {
            return None;
        }
        let u = self.my_units.iter().find(|u| u.id == unit_id)?;
        if u.strength == 0 || u.at == target || !self.can_believed_enter(target) {
            return None;
        }
        let include_sea = self.own_maritime.is_some();
        let convoys = self.own_maritime.as_ref().map_or(0, |m| m.convoys);
        let route = theater.route_with_edges(
            u.at,
            target,
            include_sea,
            |p| p == u.at || self.can_believed_enter(p),
            |p| self.can_believed_enter(p),
            |from, to| {
                let Some(lane) = theater.sea_lane_between(from, to) else {
                    return true;
                };
                if convoys == 0 {
                    return false;
                }
                let friendly_embark = self
                    .believed_controller(from)
                    .is_some_and(|h| self.are_allied(self.viewer, h));
                let known_threat = self
                    .observed_lane_threat
                    .get(&lane.id)
                    .map_or(0, |&(t, _)| t);
                let weather_cap = theater.field_capacity(
                    lane.endpoints[0],
                    lane.endpoints[1],
                    self.hour,
                    self.seed,
                );
                friendly_embark && weather_cap > known_threat
            },
        )?;
        let mut duration = theater.hours(&route);
        if u.path.first() == route.get(1) {
            duration = duration - theater.hours(&route[..2]) + u.remaining;
        }
        Some((route, duration))
    }

    pub fn observed_supply_connected(&self, theater: &Theater, to: ProvinceId) -> bool {
        let depot = self.own_country.depot;
        if self.believed_controller(depot) != Some(self.viewer) {
            return false;
        }
        theater
            .route_with_edges(
                depot,
                to,
                self.own_maritime.is_some(),
                |p| {
                    self.believed_controller(p)
                        .is_some_and(|c| self.are_allied(self.viewer, c))
                },
                |_| true,
                |_, _| true,
            )
            .is_some()
    }

    pub fn relief_target(&self, theater: &Theater, at: ProvinceId) -> Option<ProvinceId> {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;

        let depot = self.own_country.depot;
        theater.province(depot)?;
        theater.province(at)?;
        let hostile = |p: ProvinceId| {
            !self
                .believed_controller(p)
                .is_some_and(|c| self.are_allied(self.viewer, c))
        };
        let depot_lost = self.believed_controller(depot) != Some(self.viewer);
        let initial = (u32::from(depot_lost), 0u32, depot_lost.then_some(depot));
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
            let nbrs = if self.own_maritime.is_some() {
                theater.all_neighbors(here)?
            } else {
                theater.neighbors(here)?
            };
            for &next in nbrs {
                let blocked = next != at && hostile(next);
                let candidate = (
                    cuts + u32::from(blocked),
                    hours + theater.travel_time(here, next),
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

    pub fn occupied_known_in_war(&self, war_id: WarId) -> Vec<(ProvinceId, CountryId, CountryId)> {
        let Some(war) = self.wars.get(&war_id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (&p, &owner) in &self.owners {
            if let Some(Some(occ)) = self.observed_controllers.get(&p).map(|&(c, _)| c)
                && occ != owner
                && war.opposing(owner, occ)
            {
                out.push((p, owner, occ));
            }
        }
        out
    }
}

impl DiplomaticCampaign {
    /// Provinces directly visible to `viewer` alone (NO allied sharing yet),
    /// tagged with highest-priority `SightSource`.
    pub(crate) fn direct_visible_provinces(
        &self,
        theater: &Theater,
        viewer: CountryId,
    ) -> BTreeMap<ProvinceId, SightSource> {
        let mut out: BTreeMap<ProvinceId, SightSource> = BTreeMap::new();
        let mut mark = |p: ProvinceId, src: SightSource| {
            out.entry(p)
                .and_modify(|existing| {
                    if src == SightSource::Own {
                        *existing = SightSource::Own;
                    }
                })
                .or_insert(src);
        };

        // 1. Controlled provinces and own depot + land neighbors (plus sea-lane ports).
        let depot = self.depot(viewer);
        mark(depot, SightSource::Own);
        for (&p, &ctrl) in &self.controllers {
            if ctrl == Some(viewer) {
                mark(p, SightSource::Own);
                if let Some(nbrs) = theater.neighbors(p) {
                    for &n in nbrs {
                        mark(n, SightSource::Own);
                    }
                }
            }
        }

        // 2. Living own units and their immediate land neighbors.
        for u in &self.units {
            if u.owner == viewer && u.strength > 0 {
                mark(u.at, SightSource::Own);
                if let Some(nbrs) = theater.neighbors(u.at) {
                    for &n in nbrs {
                        mark(n, SightSource::Own);
                    }
                }
            }
        }

        // 3. Active PC-funded land recon sweeps (`expires_hour > hour`).
        if let Some(intel) = &self.intel
            && let Some(ci) = intel.countries.get(&viewer)
        {
            for sweep in &ci.recon_sweeps {
                if sweep.expires_hour > self.hour {
                    mark(sweep.target, SightSource::Recon);
                    if let Some(nbrs) = theater.neighbors(sweep.target) {
                        for &n in nbrs {
                            mark(n, SightSource::Recon);
                        }
                    }
                }
            }
        }

        // 4. Non-Storm active air missions over provinces reveal the province (and
        //    Recon air missions also reveal its immediate neighbors).
        let weather = network::weather(self.hour, self.seed);
        if weather != Weather::Storm
            && let Some(mc) = self.maritime_country(viewer)
        {
            for (&zone, &order) in &mc.air_missions {
                if order.wings == 0 {
                    continue;
                }
                if let AirZone::Province(p) = zone {
                    mark(p, SightSource::Recon);
                    if order.kind == AirMissionKind::Recon
                        && let Some(nbrs) = theater.neighbors(p)
                    {
                        for &n in nbrs {
                            mark(n, SightSource::Recon);
                        }
                    }
                }
            }
        }

        out
    }

    /// Combined direct + allied shared visibility for `viewer`.
    pub(crate) fn visible_provinces_with_sources(
        &self,
        theater: &Theater,
        viewer: CountryId,
    ) -> BTreeMap<ProvinceId, SightSource> {
        let mut combined = self.direct_visible_provinces(theater, viewer);
        let allies: Vec<CountryId> = self
            .countries
            .keys()
            .copied()
            .filter(|&c| c != viewer && self.are_allied(viewer, c))
            .collect();
        for ally in allies {
            for (p, _) in self.direct_visible_provinces(theater, ally) {
                combined.entry(p).or_insert(SightSource::Ally);
            }
        }
        combined
    }

    /// Public helper to refresh observations for every country from current
    /// authoritative positions, recon sweeps, air missions and alliances.
    pub fn refresh_intel(&mut self, theater: &Theater) {
        self.refresh_intel_with_events(theater, &[], &BTreeMap::new());
    }

    pub(crate) fn refresh_intel_with_events(
        &mut self,
        theater: &Theater,
        combat_sites: &[(ProvinceId, CountryId)],
        experienced_lanes: &BTreeMap<(CountryId, SeaLaneId), u32>,
    ) {
        if self.intel.is_none() {
            return;
        }
        let hour = self.hour;
        let country_ids: Vec<CountryId> = self.countries.keys().copied().collect();

        // Snapshot visibility per country before mutating `self.intel`.
        let mut visibility: BTreeMap<CountryId, BTreeMap<ProvinceId, SightSource>> =
            BTreeMap::new();
        for &cid in &country_ids {
            let mut vis = self.visible_provinces_with_sources(theater, cid);
            for &(site, participant) in combat_sites {
                if self.are_allied(cid, participant) {
                    vis.entry(site)
                        .and_modify(|s| *s = SightSource::Combat)
                        .or_insert(SightSource::Combat);
                }
            }
            visibility.insert(cid, vis);
        }

        // Snapshot active air-recon sea lanes (non-Storm) per country.
        let weather = network::weather(self.hour, self.seed);
        let mut observed_lanes_now: BTreeMap<CountryId, BTreeMap<SeaLaneId, u32>> = BTreeMap::new();
        for &cid in &country_ids {
            let mut lane_map = BTreeMap::new();
            for (&(c, lane_id), &raw) in experienced_lanes {
                if self.are_allied(cid, c) {
                    lane_map.insert(lane_id, raw);
                }
            }
            if weather != Weather::Storm {
                for &other in &country_ids {
                    if !self.are_allied(cid, other) {
                        continue;
                    }
                    if let Some(mc) = self.maritime_country(other) {
                        for (&lane_id, &count) in &mc.escort_orders {
                            if count > 0 {
                                lane_map.entry(lane_id).or_insert_with(|| {
                                    self.lane_status(theater, other, lane_id).raw_interdiction
                                });
                            }
                        }
                        for (&zone, &order) in &mc.air_missions {
                            if order.wings > 0
                                && let AirZone::SeaLane(lane_id) = zone
                            {
                                lane_map.entry(lane_id).or_insert_with(|| {
                                    self.lane_status(theater, other, lane_id).raw_interdiction
                                });
                            }
                        }
                    }
                }
            }
            observed_lanes_now.insert(cid, lane_map);
        }

        let controllers_snap = self.controllers.clone();
        let living_units: Vec<(UnitId, CountryId, ProvinceId, u32)> = self
            .units
            .iter()
            .filter(|u| u.strength > 0)
            .map(|u| (u.id, u.owner, u.at, u.strength))
            .collect();

        let intel = self.intel.as_mut().unwrap();
        for cid in country_ids {
            let ci = intel.countries.get_mut(&cid).unwrap();
            let vis = &visibility[&cid];

            for (&prov, &src) in vis {
                let actual_ctrl = controllers_snap[&prov];
                let changed_ctrl = ci
                    .observed_controllers
                    .get(&prov)
                    .is_none_or(|&(prev, _)| prev != actual_ctrl);
                ci.observed_controllers.insert(prov, (actual_ctrl, hour));
                if changed_ctrl {
                    ci.observations_made += 1;
                    if src == SightSource::Ally {
                        ci.coalition_shares += 1;
                    }
                }
            }

            // Drop stale sightings of units no longer present in currently visible provinces.
            ci.observed_units.retain(|_, obs| {
                if !vis.contains_key(&obs.at) {
                    return true;
                }
                living_units
                    .iter()
                    .any(|&(uid, _, at, _)| uid == obs.id && at == obs.at)
            });

            // Insert or refresh every living foreign unit in a currently visible province.
            for &(uid, owner, at, strength) in &living_units {
                if owner == cid {
                    continue;
                }
                if let Some(&src) = vis.get(&at) {
                    let prev = ci.observed_units.get(&uid);
                    let is_new = prev.is_none_or(|p| p.at != at || p.strength != strength);
                    ci.observed_units.insert(
                        uid,
                        ObservedUnit {
                            id: uid,
                            owner,
                            at,
                            strength,
                            seen_hour: hour,
                            source: src,
                        },
                    );
                    if is_new {
                        ci.observations_made += 1;
                        if src == SightSource::Ally {
                            ci.coalition_shares += 1;
                        }
                    }
                }
            }

            if let Some(lanes) = observed_lanes_now.get(&cid) {
                for (&lane_id, &raw) in lanes {
                    ci.observed_lane_threat.insert(lane_id, (raw, hour));
                }
            }
        }
    }

    pub fn intel_country(&self, country: CountryId) -> Option<&CountryIntel> {
        self.intel.as_ref()?.countries.get(&country)
    }
}
