//! Multi-country politics, trade, diplomacy, occupation, peace (v5),
//! air/naval/amphibious maritime operations (v6), and intelligence, fog of war
//! and coalition planning (v7).
//! Coexists alongside v1 classic and v2–v4 two-country Kestrel campaigns.
mod actions;
pub mod ai;
mod intel;
mod maritime;
mod scenario;
mod sim;

pub use actions::{
    Alliance, AllianceProposal, DiplomacyAction, DiplomacyBattle, PeaceProposal, PolicyKind,
    RecordedAction, TerritoryTerm, TradeAgreement, TradeGood, TradeOffer, Treaty, Truce, War,
};
pub use intel::{
    CountryIntel, IntelState, IntelView, ObservedUnit, RECON_COST_PC, RECON_DURATION_HOURS,
    ReconSweep, SightSource, VERSION_INTEL,
};
pub use maritime::{
    AIR_WING_COST_STOCK, AMPHIBIOUS_PENALTY, AirMissionKind, AirMissionOrder, AirZone,
    CONVOY_BUILD_COUNT, CONVOY_BUILD_PC, CONVOY_BUILD_STEEL, ESCORT_COST_STOCK, LaneSnapshot,
    MaritimeCountry, MaritimeState, RAIDER_COST_STOCK, VERSION_MARITIME,
};
pub(crate) use scenario::RawTheater;
pub use scenario::{
    AgreementId, AllianceId, CountryId, CountrySpec, InitialAllianceSpec, OfferId, ProposalId,
    ScenarioMetadata, SeaLaneId, SeaLaneSpec, Theater, TheaterProvince, UnitId, UnitSpec, WarId,
};

use crate::{
    industry::Industry,
    network::Delivery,
    staff::{Doctrine, Kit, Technology},
    world::ProvinceId,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const VERSION: u8 = 5;
pub const END: u32 = 72;
pub const LONG_END: u32 = 336;
pub const MIN_CAMPAIGN_HOURS: u32 = 24;
pub const MAX_CAMPAIGN_HOURS: u32 = 4320;
pub const POLITICAL_CAP: u32 = 60;
pub const ALLIANCE_COST: u32 = 3;
pub const LEAVE_ALLIANCE_COST: u32 = 3;
pub const WAR_COST: u32 = 4;
pub const EMBARGO_COST: u32 = 2;
pub const WAR_ECONOMY_COST: u32 = 8;
pub const REQUISITION_COST: u32 = 4;
pub const REQUISITION_COOLDOWN: u32 = 6;
pub const DEFAULT_TRUCE_HOURS: u32 = 12;

fn default_end_hour() -> u32 {
    END
}

fn is_default_end_hour(h: &u32) -> bool {
    *h == END
}

/// Generalized per-country staff state with no fixed brigade count.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TheaterStaff {
    pub doctrine: Doctrine,
    pub designs: BTreeMap<UnitId, Kit>,
    pub research: Option<Technology>,
    pub progress: u32,
}

impl TheaterStaff {
    pub fn tick(&mut self) {
        if let Some(tech) = self.research {
            self.progress = (self.progress + 1).min(tech.duration());
        }
    }

    pub fn bonus(&self, unit: UnitId, holding: bool) -> u32 {
        let kit = self.designs.get(&unit).copied().unwrap_or_default();
        let doctrine = match self.doctrine {
            Doctrine::Balanced => 1,
            Doctrine::Maneuver => 2 * u32::from(!holding),
            Doctrine::Entrench => 2 * u32::from(holding),
        };
        let equipment = match kit {
            Kit::Rifles => 1,
            Kit::Assault => 2 * u32::from(!holding),
            Kit::Sappers => 2 * u32::from(holding),
        };
        let technology = match self.research.filter(|t| self.progress == t.duration()) {
            Some(Technology::Radios) if !holding => 3,
            Some(Technology::Works) if holding => 4,
            _ => 0,
        };
        doctrine + equipment + technology
    }
}

/// Dynamic economic, political, staff and logistics state for one country.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountryState {
    pub depot: ProvinceId,
    pub stock: u32,
    pub political: u32,
    pub factories: u8,
    pub war_economy: bool,
    pub requisition_cooldown: u32,
    pub industry: Industry,
    pub staff: TheaterStaff,
    pub losses: u32,
    pub attrition: u32,
    pub shortages: u32,
    pub changes: u32,
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// Dynamic formation state owned by a specific country.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TheaterUnit {
    pub id: UnitId,
    pub owner: CountryId,
    pub at: ProvinceId,
    pub path: Vec<ProvinceId>,
    pub remaining: u32,
    pub strength: u32,
    pub supply: Delivery,
    pub isolated: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sea_transit: Option<SeaLaneId>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub amphibious_landing: bool,
}

impl TheaterUnit {
    pub(crate) fn stop(&mut self) {
        self.path.clear();
        self.remaining = 0;
        self.sea_transit = None;
        self.amphibious_landing = false;
    }

    pub fn power(&self, holding: bool) -> u32 {
        if self.strength == 0 {
            return 0;
        }
        self.strength.div_ceil(10) + 3 * self.supply.received + 2 * u32::from(holding)
    }
}

/// Canonical v5 (diplomacy) and v6 (maritime) multi-country campaign state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiplomaticCampaign {
    pub version: u8,
    pub scenario: String,
    pub player: CountryId,
    pub seed: u32,
    pub hour: u32,
    /// Dynamic legal ownership per province (changes only via peace treaties).
    pub owners: BTreeMap<ProvinceId, CountryId>,
    /// Dynamic military occupation/control per province (`None` = contested).
    pub controllers: BTreeMap<ProvinceId, Option<CountryId>>,
    pub countries: BTreeMap<CountryId, CountryState>,
    pub units: Vec<TheaterUnit>,
    pub alliances: BTreeMap<AllianceId, Alliance>,
    pub wars: BTreeMap<WarId, War>,
    /// Active post-war truces stored in canonical `(a < b)` sorted order.
    pub truces: Vec<Truce>,
    /// Directed embargoes `(imposer, target)`.
    pub embargoes: BTreeSet<(CountryId, CountryId)>,
    pub alliance_proposals: Vec<AllianceProposal>,
    pub trade_offers: Vec<TradeOffer>,
    pub trade_agreements: Vec<TradeAgreement>,
    pub peace_proposals: Vec<PeaceProposal>,
    pub treaties: Vec<Treaty>,
    pub battles: Vec<DiplomacyBattle>,
    pub messages: Vec<String>,
    pub next_id: u32,
    pub orders: Vec<RecordedAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maritime: Option<MaritimeState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intel: Option<IntelState>,
    #[serde(
        default = "default_end_hour",
        skip_serializing_if = "is_default_end_hour"
    )]
    pub end_hour: u32,
}

impl DiplomaticCampaign {
    pub fn new(theater: &Theater, seed: u32, player: CountryId) -> Self {
        Self::build(theater, seed, player, false, theater.duration_hours())
    }

    /// Create a v7 campaign with fog of war, reconnaissance, allied shared
    /// sight, and coalition target coordination enabled.
    pub fn new_intel(theater: &Theater, seed: u32, player: CountryId) -> Self {
        Self::build(theater, seed, player, true, theater.duration_hours())
    }

    /// Create a multi-country campaign with an explicit duration (`24..=4320` hours).
    pub fn new_with_duration(
        theater: &Theater,
        seed: u32,
        player: CountryId,
        enable_intel: bool,
        end_hour: u32,
    ) -> Self {
        Self::build(theater, seed, player, enable_intel, end_hour)
    }

    fn build(
        theater: &Theater,
        seed: u32,
        player: CountryId,
        enable_intel: bool,
        end_hour: u32,
    ) -> Self {
        assert!(
            (MIN_CAMPAIGN_HOURS..=MAX_CAMPAIGN_HOURS).contains(&end_hour),
            "campaign end_hour {end_hour} outside {MIN_CAMPAIGN_HOURS}..={MAX_CAMPAIGN_HOURS}"
        );
        assert!(
            theater.country(player).is_some(),
            "player country {:?} not in theater",
            player
        );
        let owners = theater
            .provinces()
            .iter()
            .map(|p| (p.id, p.owner))
            .collect();
        let controllers = theater
            .provinces()
            .iter()
            .map(|p| (p.id, p.controller))
            .collect();
        let mut countries = BTreeMap::new();
        for c in theater.countries() {
            let industry = Industry {
                rifle_factories: c.factories / 2,
                steel: 2,
                cloth: 2,
                ..Industry::default()
            };
            countries.insert(
                c.id,
                CountryState {
                    depot: c.depot,
                    stock: c.starting_stock,
                    political: c.starting_political,
                    factories: c.factories,
                    war_economy: false,
                    requisition_cooldown: 0,
                    industry,
                    staff: TheaterStaff::default(),
                    losses: 0,
                    attrition: 0,
                    shortages: 0,
                    changes: 0,
                },
            );
        }
        let units: Vec<_> = theater
            .units()
            .iter()
            .map(|u| {
                // Start at 81..=90 so every brigade begins in the same power
                // bracket while remaining eligible for H1 industrial replacements.
                let roll = seed
                    .wrapping_mul(2_654_435_761)
                    .rotate_left((u.id.0 % 29) + 1)
                    ^ u.id.0.wrapping_mul(2_246_822_519);
                TheaterUnit {
                    id: u.id,
                    owner: u.owner,
                    at: u.at,
                    path: Vec::new(),
                    remaining: 0,
                    strength: 90 - roll % 10,
                    supply: Delivery::default(),
                    isolated: 0,
                    sea_transit: None,
                    amphibious_landing: false,
                }
            })
            .collect();

        let has_maritime = theater.has_maritime();
        let version = if enable_intel {
            VERSION_INTEL
        } else if has_maritime {
            VERSION_MARITIME
        } else {
            VERSION
        };
        let mut game = Self {
            version,
            scenario: theater.name().to_owned(),
            player,
            seed,
            hour: 0,
            owners,
            controllers,
            countries,
            units,
            alliances: BTreeMap::new(),
            wars: BTreeMap::new(),
            truces: Vec::new(),
            embargoes: BTreeSet::new(),
            alliance_proposals: Vec::new(),
            trade_offers: Vec::new(),
            trade_agreements: Vec::new(),
            peace_proposals: Vec::new(),
            treaties: Vec::new(),
            battles: Vec::new(),
            messages: Vec::new(),
            next_id: 1,
            orders: Vec::new(),
            maritime: has_maritime.then(|| MaritimeState::from_theater(theater)),
            intel: enable_intel.then(|| IntelState::from_theater(theater)),
            end_hour,
        };
        for al in theater.initial_alliances() {
            let alliance_id = AllianceId(game.alloc_id());
            let members: BTreeSet<CountryId> = al.members.iter().copied().collect();
            game.alliances.insert(
                alliance_id,
                Alliance {
                    id: alliance_id,
                    name: al.name.clone(),
                    members,
                },
            );
        }
        for &[a, b] in theater.initial_wars() {
            let existing = game.wars.values().find_map(|w| {
                let a_att = w.attackers.contains(&a);
                let a_def = w.defenders.contains(&a);
                let b_att = w.attackers.contains(&b);
                let b_def = w.defenders.contains(&b);
                let att_allied_a = w.attackers.iter().any(|&m| game.are_allied(m, a));
                let def_allied_a = w.defenders.iter().any(|&m| game.are_allied(m, a));
                let att_allied_b = w.attackers.iter().any(|&m| game.are_allied(m, b));
                let def_allied_b = w.defenders.iter().any(|&m| game.are_allied(m, b));
                if (a_att && def_allied_b) || (b_def && att_allied_a) {
                    Some((w.id, true))
                } else if (a_def && att_allied_b) || (b_att && def_allied_a) {
                    Some((w.id, false))
                } else {
                    None
                }
            });
            if let Some((war_id, a_on_attackers)) = existing {
                if let Some(war) = game.wars.get_mut(&war_id) {
                    if a_on_attackers {
                        war.attackers.insert(a);
                        war.defenders.insert(b);
                    } else {
                        war.defenders.insert(a);
                        war.attackers.insert(b);
                    }
                }
                continue;
            }
            let war_id = WarId(game.alloc_id());
            let name_a = theater.country(a).map_or("?", |c| c.name.as_str());
            let name_b = theater.country(b).map_or("?", |c| c.name.as_str());
            game.wars.insert(
                war_id,
                War {
                    id: war_id,
                    name: format!("{name_a}–{name_b} War"),
                    leader_attacker: a,
                    leader_defender: b,
                    attackers: BTreeSet::from([a]),
                    defenders: BTreeSet::from([b]),
                    started_hour: 0,
                },
            );
        }
        let initial = game.forecast(theater);
        for u in &mut game.units {
            if let Some(delivery) = initial.get(&u.id) {
                u.supply = delivery.clone();
            }
        }
        if enable_intel {
            game.refresh_intel(theater);
        }
        game
    }

    pub fn encode(&self) -> String {
        serde_json::to_string(self).expect("serializable v5/v6/v7 campaign")
    }

    /// Rebuild strictly from the validated v5/v6/v7 command journal and verify full
    /// state equality to reject tampered ownership, stocks, treaties, convoys,
    /// observations, recon sweeps, coalition focuses or counters.
    pub fn load(theater: &Theater, input: &str) -> Option<Self> {
        let saved: Self = serde_json::from_str(input).ok()?;
        let base_version = if theater.has_maritime() {
            VERSION_MARITIME
        } else {
            VERSION
        };
        let is_intel = saved.version == VERSION_INTEL;
        let version_ok = saved.version == base_version || is_intel;
        if !version_ok
            || saved.intel.is_some() != is_intel
            || saved.maritime.is_some() != theater.has_maritime()
            || !(MIN_CAMPAIGN_HOURS..=MAX_CAMPAIGN_HOURS).contains(&saved.end_hour)
            || saved.hour > saved.end_hour
            || saved.scenario != theater.name()
            || theater.country(saved.player).is_none()
        {
            return None;
        }
        let mut replay =
            Self::new_with_duration(theater, saved.seed, saved.player, is_intel, saved.end_hour);
        let mut journal = saved.orders.iter().peekable();
        for h in 0..=saved.hour {
            while journal.peek().is_some_and(|rec| rec.hour == h) {
                let rec = journal.next()?;
                replay.apply(theater, rec.actor, rec.action.clone()).ok()?;
            }
            if h < saved.hour {
                replay.tick(theater);
            }
        }
        if journal.peek().is_some() {
            return None;
        }
        (replay == saved).then_some(replay)
    }

    pub fn has_decisions(&self) -> bool {
        !self.orders.is_empty()
    }

    pub(crate) fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn owner(&self, province: ProvinceId) -> CountryId {
        self.owners[&province]
    }

    pub fn controller(&self, province: ProvinceId) -> Option<CountryId> {
        self.controllers[&province]
    }

    pub fn depot(&self, country: CountryId) -> ProvinceId {
        self.countries[&country].depot
    }

    pub fn country_state(&self, country: CountryId) -> Option<&CountryState> {
        self.countries.get(&country)
    }

    pub fn maritime_country(&self, country: CountryId) -> Option<&MaritimeCountry> {
        self.maritime.as_ref()?.countries.get(&country)
    }

    pub fn unit(&self, id: UnitId) -> Option<&TheaterUnit> {
        self.units.iter().find(|u| u.id == id)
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

    pub fn truce_until(&self, a: CountryId, b: CountryId) -> Option<u32> {
        let (x, y) = if a <= b { (a, b) } else { (b, a) };
        self.truces
            .iter()
            .find(|t| t.a == x && t.b == y && self.hour < t.until)
            .map(|t| t.until)
    }

    pub fn embargoed(&self, a: CountryId, b: CountryId) -> bool {
        self.embargoes.contains(&(a, b)) || self.embargoes.contains(&(b, a))
    }

    pub fn embargoes_target(&self, imposer: CountryId, target: CountryId) -> bool {
        self.embargoes.contains(&(imposer, target))
    }

    /// A unit may enter own/allied territory, enemy territory in an active war,
    /// or contested territory owned by an ally or active enemy. Neutral land is
    /// strictly forbidden.
    pub fn can_enter(&self, country: CountryId, province: ProvinceId) -> bool {
        let Some(&ctrl) = self.controllers.get(&province) else {
            return false;
        };
        match ctrl {
            Some(holder) => self.are_allied(country, holder) || self.at_war(country, holder),
            None => {
                let owner = self.owners[&province];
                self.are_allied(country, owner) || self.at_war(country, owner)
            }
        }
    }

    /// Verify every living unit stands in legally enterable territory.
    pub fn all_units_legal(&self) -> bool {
        self.units
            .iter()
            .filter(|u| u.strength > 0)
            .all(|u| self.can_enter(u.owner, u.at))
    }

    /// Count legally owned provinces for a country.
    pub fn owned_count(&self, country: CountryId) -> usize {
        self.owners.values().filter(|&&o| o == country).count()
    }

    /// Count currently controlled provinces for a country.
    pub fn controlled_count(&self, country: CountryId) -> usize {
        self.controllers
            .values()
            .filter(|&&c| c == Some(country))
            .count()
    }

    /// Provinces legally owned by one side of `war` and occupied by the other.
    pub fn occupied_in_war(&self, war_id: WarId) -> Vec<(ProvinceId, CountryId, CountryId)> {
        let Some(war) = self.wars.get(&war_id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (&province, &owner) in &self.owners {
            if let Some(occupier) = self.controllers[&province]
                && occupier != owner
                && war.opposing(owner, occupier)
            {
                out.push((province, owner, occupier));
            }
        }
        out
    }

    /// Compute the deterministic leader by owned+controlled provinces, then
    /// controlled provinces, then surviving strength, then lowest `CountryId`.
    pub fn standings(&self) -> Vec<(CountryId, usize, usize, u32)> {
        let mut rows: Vec<_> = self
            .countries
            .keys()
            .copied()
            .map(|c| {
                let owned = self.owned_count(c);
                let controlled = self.controlled_count(c);
                let strength: u32 = self
                    .units
                    .iter()
                    .filter(|u| u.owner == c)
                    .map(|u| u.strength)
                    .sum();
                (c, owned, controlled, strength)
            })
            .collect();
        rows.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| b.2.cmp(&a.2))
                .then_with(|| b.3.cmp(&a.3))
                .then_with(|| a.0.cmp(&b.0))
        });
        rows
    }
}
