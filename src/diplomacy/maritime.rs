//! Air missions, naval routes, convoys, escorts, commerce raiding and
//! amphibious transit helpers for v6 maritime campaigns.
use super::{CountryId, DiplomaticCampaign, SeaLaneId, Theater};
use crate::{
    network::{self, Weather},
    world::ProvinceId,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

pub const VERSION_MARITIME: u8 = 6;
pub const ESCORT_COST_STOCK: u32 = 4;
pub const RAIDER_COST_STOCK: u32 = 2;
pub const AIR_WING_COST_STOCK: u32 = 3;
pub const CONVOY_BUILD_STEEL: u32 = 2;
pub const CONVOY_BUILD_PC: u32 = 2;
pub const CONVOY_BUILD_COUNT: u32 = 3;
pub const AMPHIBIOUS_PENALTY: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AirMissionKind {
    Interdiction,
    AirSuperiority,
    CloseAirSupport,
    Recon,
}

impl AirMissionKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Interdiction => "Interdiction",
            Self::AirSuperiority => "Air Superiority",
            Self::CloseAirSupport => "Close Air Support",
            Self::Recon => "Recon",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Interdiction => "INT",
            Self::AirSuperiority => "SUP",
            Self::CloseAirSupport => "CAS",
            Self::Recon => "RCN",
        }
    }
}

/// Target zone for an air wing assignment. Serializes as compact string keys
/// (`"P:<id>"` or `"L:<id>"`) so `BTreeMap<AirZone, _>` works directly in JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AirZone {
    Province(ProvinceId),
    SeaLane(SeaLaneId),
}

impl Serialize for AirZone {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Province(p) => serializer.serialize_str(&format!("P:{}", p.0)),
            Self::SeaLane(l) => serializer.serialize_str(&format!("L:{}", l.0)),
        }
    }
}

impl<'de> Deserialize<'de> for AirZone {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        if let Some(rest) = s.strip_prefix("P:") {
            let id = rest.parse::<u32>().map_err(serde::de::Error::custom)?;
            Ok(Self::Province(ProvinceId(id)))
        } else if let Some(rest) = s.strip_prefix("L:") {
            let id = rest.parse::<u32>().map_err(serde::de::Error::custom)?;
            Ok(Self::SeaLane(SeaLaneId(id)))
        } else {
            Err(serde::de::Error::custom(format!("invalid AirZone {s:?}")))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AirMissionOrder {
    pub kind: AirMissionKind,
    pub wings: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaritimeCountry {
    pub convoys: u32,
    pub escorts: u32,
    pub raiders: u32,
    pub air_wings: u32,
    pub escort_orders: BTreeMap<SeaLaneId, u32>,
    pub raider_orders: BTreeMap<SeaLaneId, u32>,
    pub air_missions: BTreeMap<AirZone, AirMissionOrder>,
    /// Cumulative depot supply spent on naval escorts and air superiority.
    pub escort_cost_stock: u32,
    /// Cumulative depot supply spent on offensive raiders, air interdiction and CAS.
    pub mission_cost_stock: u32,
    /// Cumulative merchant convoys sunk by interdiction.
    pub convoys_lost: u32,
    /// Cumulative supply delivery units denied by enemy interdiction.
    pub delivery_lost: u32,
    /// Cumulative interdiction pressure points neutralized by escorts & air cover.
    pub interceptions: u32,
}

impl MaritimeCountry {
    pub fn assigned_escorts(&self) -> u32 {
        self.escort_orders.values().sum()
    }

    pub fn assigned_raiders(&self) -> u32 {
        self.raider_orders.values().sum()
    }

    pub fn assigned_air_wings(&self) -> u32 {
        self.air_missions.values().map(|m| m.wings).sum()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaneSnapshot {
    pub base_capacity: u32,
    pub weather_capacity: u32,
    pub raw_interdiction: u32,
    pub escort_mitigation: u32,
    pub net_interdiction: u32,
    pub effective_capacity: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaritimeState {
    pub countries: BTreeMap<CountryId, MaritimeCountry>,
    pub last_lanes: BTreeMap<SeaLaneId, LaneSnapshot>,
    pub last_cas: BTreeMap<ProvinceId, BTreeMap<CountryId, u32>>,
    pub last_province_interdiction: BTreeMap<ProvinceId, u32>,
}

impl MaritimeState {
    pub fn from_theater(theater: &Theater) -> Self {
        let mut countries = BTreeMap::new();
        for c in theater.countries() {
            countries.insert(
                c.id,
                MaritimeCountry {
                    convoys: c.starting_convoys,
                    escorts: c.starting_escorts,
                    raiders: c.starting_raiders,
                    air_wings: c.starting_air_wings,
                    ..MaritimeCountry::default()
                },
            );
        }
        let mut last_lanes = BTreeMap::new();
        for lane in theater.sea_lanes() {
            last_lanes.insert(
                lane.id,
                LaneSnapshot {
                    base_capacity: lane.capacity,
                    weather_capacity: lane.capacity,
                    raw_interdiction: 0,
                    escort_mitigation: 0,
                    net_interdiction: 0,
                    effective_capacity: lane.capacity,
                },
            );
        }
        Self {
            countries,
            last_lanes,
            last_cas: BTreeMap::new(),
            last_province_interdiction: BTreeMap::new(),
        }
    }
}

/// Active, funded maritime & air sorties for one hour.
#[derive(Clone, Debug, Default)]
pub(crate) struct HourMaritimeOps {
    pub weather: Option<Weather>,
    pub escorts: BTreeMap<CountryId, BTreeMap<SeaLaneId, u32>>,
    pub raiders: BTreeMap<CountryId, BTreeMap<SeaLaneId, u32>>,
    pub air: BTreeMap<CountryId, BTreeMap<AirZone, AirMissionOrder>>,
}

pub(crate) fn air_interdiction_power(weather: Weather) -> u32 {
    match weather {
        Weather::Clear => 3,
        Weather::Rain => 2,
        Weather::Storm => 0,
    }
}

pub(crate) fn air_superiority_power(weather: Weather) -> u32 {
    match weather {
        Weather::Clear | Weather::Rain => 2,
        Weather::Storm => 0,
    }
}

pub(crate) fn cas_power(weather: Weather) -> u32 {
    match weather {
        Weather::Clear => 3,
        Weather::Rain => 1,
        Weather::Storm => 0,
    }
}

impl HourMaritimeOps {
    /// Compute `(raw_interdiction, mitigation, net_interdiction, effective_capacity)`
    /// for `country` using `lane` this hour.
    pub fn sea_lane_metrics(
        &self,
        theater: &Theater,
        game: &DiplomaticCampaign,
        country: CountryId,
        lane_id: SeaLaneId,
    ) -> (u32, u32, u32, u32) {
        let Some(lane) = theater.sea_lane(lane_id) else {
            return (0, 0, 0, 0);
        };
        let weather = self
            .weather
            .unwrap_or_else(|| network::weather(game.hour, game.seed));
        let weather_cap =
            theater.field_capacity(lane.endpoints[0], lane.endpoints[1], game.hour, game.seed);

        let convoys = game
            .maritime
            .as_ref()
            .and_then(|m| m.countries.get(&country))
            .map_or(0, |c| c.convoys);
        if convoys == 0 {
            return (0, 0, 0, 0);
        }

        let mut enemy_raiders = 0u32;
        let mut enemy_air = 0u32;
        let mut friendly_escorts = 0u32;
        let mut friendly_air_sup = 0u32;

        for (&other, lanes) in &self.raiders {
            if game.at_war(country, other) {
                enemy_raiders += lanes.get(&lane_id).copied().unwrap_or(0) * 3;
            }
        }
        for (&other, lanes) in &self.escorts {
            if game.are_allied(country, other) {
                friendly_escorts += lanes.get(&lane_id).copied().unwrap_or(0) * 2;
            }
        }
        let zone = AirZone::SeaLane(lane_id);
        let int_pow = air_interdiction_power(weather);
        let sup_pow = air_superiority_power(weather);
        for (&other, zones) in &self.air {
            let Some(order) = zones.get(&zone) else {
                continue;
            };
            if order.kind == AirMissionKind::Interdiction && game.at_war(country, other) {
                enemy_air += order.wings * int_pow;
            } else if order.kind == AirMissionKind::AirSuperiority
                && game.are_allied(country, other)
            {
                friendly_air_sup += order.wings * sup_pow;
            }
        }

        let raw = enemy_raiders + enemy_air;
        let air_mitigated = enemy_air.min(friendly_air_sup);
        let rem_air = enemy_air - air_mitigated;
        let escort_mitigated = (enemy_raiders + rem_air).min(friendly_escorts);
        let total_mitigated = air_mitigated + escort_mitigated;
        let net = raw.saturating_sub(total_mitigated);
        let effective = weather_cap.saturating_sub(net);
        (raw, total_mitigated, net, effective)
    }

    /// Compute net enemy air interdiction penalty against `country` on land links
    /// touching `province`.
    pub fn land_air_interdiction(
        &self,
        game: &DiplomaticCampaign,
        country: CountryId,
        province: ProvinceId,
    ) -> u32 {
        let weather = self
            .weather
            .unwrap_or_else(|| network::weather(game.hour, game.seed));
        let int_pow = air_interdiction_power(weather);
        let sup_pow = air_superiority_power(weather);
        if int_pow == 0 {
            return 0;
        }
        let zone = AirZone::Province(province);
        let mut enemy_air = 0u32;
        let mut friendly_sup = 0u32;
        for (&other, zones) in &self.air {
            let Some(order) = zones.get(&zone) else {
                continue;
            };
            if order.kind == AirMissionKind::Interdiction && game.at_war(country, other) {
                enemy_air += order.wings * int_pow;
            } else if order.kind == AirMissionKind::AirSuperiority
                && game.are_allied(country, other)
            {
                friendly_sup += order.wings * sup_pow;
            }
        }
        enemy_air.saturating_sub(friendly_sup)
    }

    /// Compute net Close Air Support combat bonus for `country` fighting at `site`.
    pub fn cas_bonus(
        &self,
        game: &DiplomaticCampaign,
        country: CountryId,
        site: ProvinceId,
    ) -> u32 {
        let weather = self
            .weather
            .unwrap_or_else(|| network::weather(game.hour, game.seed));
        let cas_p = cas_power(weather);
        let sup_p = air_superiority_power(weather);
        if cas_p == 0 {
            return 0;
        }
        let zone = AirZone::Province(site);
        let mut my_cas = 0u32;
        let mut enemy_sup = 0u32;
        for (&other, zones) in &self.air {
            let Some(order) = zones.get(&zone) else {
                continue;
            };
            if other == country && order.kind == AirMissionKind::CloseAirSupport {
                my_cas += order.wings * cas_p;
            } else if order.kind == AirMissionKind::AirSuperiority && game.at_war(country, other) {
                enemy_sup += order.wings * sup_p;
            }
        }
        my_cas.saturating_sub(enemy_sup)
    }
}

impl DiplomaticCampaign {
    /// Preview active funded maritime & air ops for the current hour without
    /// mutating stocks (used by `forecast` and UI inspection).
    pub(crate) fn preview_maritime_ops(&self, theater: &Theater) -> HourMaritimeOps {
        let mut ops = HourMaritimeOps {
            weather: Some(network::weather(self.hour, self.seed)),
            ..HourMaritimeOps::default()
        };
        let Some(m) = &self.maritime else {
            return ops;
        };
        let weather = ops.weather.unwrap();
        let air_flyable = weather != Weather::Storm;

        for (&cid, mc) in &m.countries {
            let mut stock = self.countries.get(&cid).map_or(0, |s| s.stock);
            let holds_depot = self.controller(self.depot(cid)) == Some(cid);
            if !holds_depot {
                continue;
            }
            // Pay defensive escorts first, then air superiority, then offensive missions.
            for (&lane_id, &wanted) in &mc.escort_orders {
                if wanted == 0 || theater.sea_lane(lane_id).is_none() {
                    continue;
                }
                let funded = wanted.min(stock / ESCORT_COST_STOCK);
                if funded > 0 {
                    stock -= funded * ESCORT_COST_STOCK;
                    ops.escorts.entry(cid).or_default().insert(lane_id, funded);
                }
            }
            if air_flyable {
                for (&zone, &order) in &mc.air_missions {
                    if order.wings == 0 || order.kind != AirMissionKind::AirSuperiority {
                        continue;
                    }
                    let funded = order.wings.min(stock / AIR_WING_COST_STOCK);
                    if funded > 0 {
                        stock -= funded * AIR_WING_COST_STOCK;
                        ops.air.entry(cid).or_default().insert(
                            zone,
                            AirMissionOrder {
                                kind: order.kind,
                                wings: funded,
                            },
                        );
                    }
                }
            }
            for (&lane_id, &wanted) in &mc.raider_orders {
                if wanted == 0 || theater.sea_lane(lane_id).is_none() {
                    continue;
                }
                let funded = wanted.min(stock / RAIDER_COST_STOCK);
                if funded > 0 {
                    stock -= funded * RAIDER_COST_STOCK;
                    ops.raiders.entry(cid).or_default().insert(lane_id, funded);
                }
            }
            if air_flyable {
                for (&zone, &order) in &mc.air_missions {
                    if order.wings == 0 || order.kind == AirMissionKind::AirSuperiority {
                        continue;
                    }
                    let funded = order.wings.min(stock / AIR_WING_COST_STOCK);
                    if funded > 0 {
                        stock -= funded * AIR_WING_COST_STOCK;
                        ops.air.entry(cid).or_default().insert(
                            zone,
                            AirMissionOrder {
                                kind: order.kind,
                                wings: funded,
                            },
                        );
                    }
                }
            }
        }
        ops
    }

    /// Deduct hourly upkeep for active escorts, raiders and air missions, and
    /// return the funded `HourMaritimeOps` for this tick.
    pub(crate) fn pay_maritime_ops(&mut self, theater: &Theater) -> HourMaritimeOps {
        let ops = self.preview_maritime_ops(theater);
        let Some(m) = &mut self.maritime else {
            return ops;
        };
        let country_ids: Vec<CountryId> = m.countries.keys().copied().collect();
        for cid in country_ids {
            let escort_wings: u32 = ops.escorts.get(&cid).map_or(0, |l| l.values().sum());
            let air_sup_wings: u32 = ops.air.get(&cid).map_or(0, |z| {
                z.values()
                    .filter(|o| o.kind == AirMissionKind::AirSuperiority)
                    .map(|o| o.wings)
                    .sum()
            });
            let raider_count: u32 = ops.raiders.get(&cid).map_or(0, |l| l.values().sum());
            let off_air_wings: u32 = ops.air.get(&cid).map_or(0, |z| {
                z.values()
                    .filter(|o| o.kind != AirMissionKind::AirSuperiority)
                    .map(|o| o.wings)
                    .sum()
            });
            let escort_spend =
                escort_wings * ESCORT_COST_STOCK + air_sup_wings * AIR_WING_COST_STOCK;
            let mission_spend =
                raider_count * RAIDER_COST_STOCK + off_air_wings * AIR_WING_COST_STOCK;
            let total_spend = escort_spend + mission_spend;
            if total_spend > 0 {
                self.countries.get_mut(&cid).unwrap().stock -= total_spend;
                let mc = m.countries.get_mut(&cid).unwrap();
                mc.escort_cost_stock += escort_spend;
                mc.mission_cost_stock += mission_spend;
            }
        }
        ops
    }

    /// Snapshot per-lane and per-province maritime/air status from the player's
    /// perspective (or aggregate active theater view) and record interceptions.
    pub(crate) fn record_maritime_snapshots(&mut self, theater: &Theater, ops: &HourMaritimeOps) {
        if self.maritime.is_none() {
            return;
        }
        let player = self.player;
        let weather = ops
            .weather
            .unwrap_or_else(|| network::weather(self.hour, self.seed));

        let mut lane_snaps = BTreeMap::new();
        for lane in theater.sea_lanes() {
            let weather_cap =
                theater.field_capacity(lane.endpoints[0], lane.endpoints[1], self.hour, self.seed);
            let (raw, mitigated, net, eff) = ops.sea_lane_metrics(theater, self, player, lane.id);
            lane_snaps.insert(
                lane.id,
                LaneSnapshot {
                    base_capacity: lane.capacity,
                    weather_capacity: weather_cap,
                    raw_interdiction: raw,
                    escort_mitigation: mitigated,
                    net_interdiction: net,
                    effective_capacity: eff,
                },
            );
        }

        // Accumulate interception credits for each country whose escorts or air
        // superiority actually countered enemy interdiction this hour.
        let country_ids: Vec<CountryId> = self.countries.keys().copied().collect();
        let mut interceptions_by_country: BTreeMap<CountryId, u32> = BTreeMap::new();
        for &cid in &country_ids {
            let mut total = 0u32;
            for lane in theater.sea_lanes() {
                let (_, mit, _, _) = ops.sea_lane_metrics(theater, self, cid, lane.id);
                let my_escorts = ops
                    .escorts
                    .get(&cid)
                    .and_then(|l| l.get(&lane.id))
                    .copied()
                    .unwrap_or(0);
                let my_sup = ops
                    .air
                    .get(&cid)
                    .and_then(|z| z.get(&AirZone::SeaLane(lane.id)))
                    .filter(|o| o.kind == AirMissionKind::AirSuperiority)
                    .map_or(0, |o| o.wings);
                if mit > 0 && (my_escorts > 0 || my_sup > 0) {
                    total += mit;
                }
            }
            if total > 0 {
                interceptions_by_country.insert(cid, total);
            }
        }

        let mut prov_inter = BTreeMap::new();
        let mut cas_map: BTreeMap<ProvinceId, BTreeMap<CountryId, u32>> = BTreeMap::new();
        for p in theater.provinces() {
            let pen = ops.land_air_interdiction(self, player, p.id);
            if pen > 0 {
                prov_inter.insert(p.id, pen);
            }
            for &cid in &country_ids {
                let bonus = ops.cas_bonus(self, cid, p.id);
                if bonus > 0 {
                    cas_map.entry(p.id).or_default().insert(cid, bonus);
                }
            }
        }
        let _ = weather;

        let m = self.maritime.as_mut().unwrap();
        m.last_lanes = lane_snaps;
        m.last_province_interdiction = prov_inter;
        m.last_cas = cas_map;
        for (cid, hits) in interceptions_by_country {
            if let Some(mc) = m.countries.get_mut(&cid) {
                mc.interceptions += hits;
            }
        }
    }

    /// Query a live sea lane snapshot for `country` at the current hour.
    pub fn lane_status(
        &self,
        theater: &Theater,
        country: CountryId,
        lane_id: SeaLaneId,
    ) -> LaneSnapshot {
        let Some(lane) = theater.sea_lane(lane_id) else {
            return LaneSnapshot::default();
        };
        let ops = self.preview_maritime_ops(theater);
        let weather_cap =
            theater.field_capacity(lane.endpoints[0], lane.endpoints[1], self.hour, self.seed);
        let (raw, mit, net, eff) = ops.sea_lane_metrics(theater, self, country, lane_id);
        LaneSnapshot {
            base_capacity: lane.capacity,
            weather_capacity: weather_cap,
            raw_interdiction: raw,
            escort_mitigation: mit,
            net_interdiction: net,
            effective_capacity: eff,
        }
    }
}
