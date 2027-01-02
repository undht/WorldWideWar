//! Data-driven multi-country scenario graph, IDs, link capacities and validation.
//! Never relies on fixed country enums, hardcoded depots or unit ID arithmetic.
use crate::{
    network::{self, Weather},
    world::{ProvinceId, Terrain},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Stable authored country ID, never a vector index.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct CountryId(pub u32);

/// Stable authored formation ID, never tied to country index or bit arithmetic.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct UnitId(pub u32);

/// Stable alliance identifier allocated monotonically.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct AllianceId(pub u32);

/// Stable war identifier allocated monotonically.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct WarId(pub u32);

/// Stable trade offer identifier allocated monotonically.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct OfferId(pub u32);

/// Stable active trade agreement identifier allocated monotonically.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct AgreementId(pub u32);

/// Stable diplomatic proposal identifier (alliances and peace treaties).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct ProposalId(pub u32);

/// Stable authored sea lane identifier, never a vector index.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct SeaLaneId(pub u32);

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SeaLaneSpec {
    pub id: SeaLaneId,
    pub name: String,
    pub endpoints: [ProvinceId; 2],
    pub hours: u32,
    pub capacity: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CountrySpec {
    pub id: CountryId,
    pub code: String,
    pub name: String,
    /// Map fill RGB hex value.
    pub fill: u32,
    /// Dark badge fill RGB hex value.
    pub marker: u32,
    /// Bright UI label accent RGB hex value.
    pub accent: u32,
    pub depot: ProvinceId,
    pub factories: u8,
    pub starting_stock: u32,
    pub starting_political: u32,
    #[serde(default)]
    pub starting_convoys: u32,
    #[serde(default)]
    pub starting_escorts: u32,
    #[serde(default)]
    pub starting_raiders: u32,
    #[serde(default)]
    pub starting_air_wings: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TheaterProvince {
    pub id: ProvinceId,
    pub name: String,
    pub center: [u32; 2],
    pub terrain: Terrain,
    /// Static initial legal owner from the scenario file.
    pub owner: CountryId,
    /// Static initial controller from the scenario file.
    pub controller: Option<CountryId>,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct UnitSpec {
    pub id: UnitId,
    pub owner: CountryId,
    pub code: String,
    pub name: String,
    pub at: ProvinceId,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct InitialAllianceSpec {
    pub name: String,
    pub members: Vec<CountryId>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ScenarioMetadata {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub historical_date: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub default_intel: bool,
    #[serde(default)]
    pub duration_hours: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawTheater {
    name: String,
    #[serde(default)]
    metadata: Option<ScenarioMetadata>,
    countries: Vec<CountrySpec>,
    provinces: Vec<TheaterProvince>,
    links: Vec<[ProvinceId; 2]>,
    #[serde(default)]
    rails: Vec<[ProvinceId; 2]>,
    #[serde(default)]
    ports: Vec<ProvinceId>,
    #[serde(default)]
    sea_lanes: Vec<SeaLaneSpec>,
    #[serde(default)]
    initial_alliances: Vec<InitialAllianceSpec>,
    #[serde(default)]
    initial_wars: Vec<[CountryId; 2]>,
    units: Vec<UnitSpec>,
}

/// Immutable static scenario definition for multi-country v5/v6/v7 campaigns.
#[derive(Clone, Debug)]
pub struct Theater {
    name: String,
    metadata: Option<ScenarioMetadata>,
    countries: Vec<CountrySpec>,
    country_indices: HashMap<CountryId, usize>,
    provinces: Vec<TheaterProvince>,
    province_indices: HashMap<ProvinceId, usize>,
    neighbors: Vec<Vec<ProvinceId>>,
    all_neighbors: Vec<Vec<ProvinceId>>,
    rails: BTreeSet<(ProvinceId, ProvinceId)>,
    ports: BTreeSet<ProvinceId>,
    sea_lanes: Vec<SeaLaneSpec>,
    sea_lane_indices: HashMap<SeaLaneId, usize>,
    sea_lane_links: BTreeMap<(ProvinceId, ProvinceId), SeaLaneId>,
    initial_alliances: Vec<InitialAllianceSpec>,
    initial_wars: Vec<[CountryId; 2]>,
    units: Vec<UnitSpec>,
}

pub(crate) fn canonical_link(a: ProvinceId, b: ProvinceId) -> (ProvinceId, ProvinceId) {
    if a <= b { (a, b) } else { (b, a) }
}

impl Theater {
    /// Embedded original three-country land scenario (Alder, Barrow, Corva).
    pub fn three_valleys() -> Result<Self, String> {
        Self::from_json(include_str!("../../scenarios/three_valleys.json"))
    }

    /// Embedded three-country maritime and island scenario (Alder, Barrow, Corva).
    pub fn skerry_strait() -> Result<Self, String> {
        Self::from_json(include_str!("../../scenarios/skerry_strait.json"))
    }

    /// Embedded original historical Narvik 1940 maritime/coalition scenario.
    pub fn narvik_1940() -> Result<Self, String> {
        Self::from_json(include_str!("../../scenarios/narvik_1940.json"))
    }

    /// Embedded original historical Meuse & Scheldt 1940 land coalition scenario.
    pub fn low_countries_1940() -> Result<Self, String> {
        Self::from_json(include_str!("../../scenarios/low_countries_1940.json"))
    }

    pub fn from_json(input: &str) -> Result<Self, String> {
        let raw: RawTheater = serde_json::from_str(input).map_err(|e| e.to_string())?;
        Self::validate(raw)
    }

    pub(crate) fn validate_raw_all(
        raw: RawTheater,
    ) -> Result<Self, Vec<(String, &'static str, String)>> {
        let RawTheater {
            name,
            metadata,
            countries: raw_countries,
            provinces: raw_provinces,
            links,
            rails,
            ports,
            sea_lanes: raw_sea_lanes,
            initial_alliances,
            initial_wars,
            units: raw_units,
        } = raw;
        let mut errors: Vec<(String, &'static str, String)> = Vec::new();

        if name.trim().is_empty() {
            errors.push((
                "/name".into(),
                "SCENARIO_NAME",
                "scenario name cannot be empty".into(),
            ));
        }
        if let Some(h) = metadata.as_ref().and_then(|m| m.duration_hours)
            && !(super::MIN_CAMPAIGN_HOURS..=super::MAX_CAMPAIGN_HOURS).contains(&h)
        {
            errors.push((
                "/metadata/duration_hours".into(),
                "SCENARIO_DURATION",
                format!(
                    "duration_hours {h} must be between {} and {}",
                    super::MIN_CAMPAIGN_HOURS,
                    super::MAX_CAMPAIGN_HOURS
                ),
            ));
        }
        if raw_countries.len() < 2 {
            errors.push((
                "/countries".into(),
                "SCENARIO_COUNTRIES",
                "scenario requires at least two countries".into(),
            ));
        }

        let mut country_indices = HashMap::with_capacity(raw_countries.len());
        let mut country_codes = HashSet::with_capacity(raw_countries.len());
        let mut valid_country_ids = BTreeSet::new();
        for (idx, c) in raw_countries.iter().enumerate() {
            if !valid_country_ids.insert(c.id) {
                errors.push((
                    format!("/countries/{idx}/id"),
                    "COUNTRY_DUP_ID",
                    format!("duplicate country ID {}", c.id.0),
                ));
            }
            if c.name.trim().is_empty() || c.code.trim().is_empty() {
                errors.push((
                    format!("/countries/{idx}"),
                    "COUNTRY_EMPTY",
                    format!("country {} missing name or code", c.id.0),
                ));
            }
            if !country_codes.insert(c.code.clone()) {
                errors.push((
                    format!("/countries/{idx}/code"),
                    "COUNTRY_DUP_CODE",
                    format!("duplicate country code {}", c.code),
                ));
            }
            if c.factories == 0 {
                errors.push((
                    format!("/countries/{idx}/factories"),
                    "COUNTRY_FACTORIES",
                    format!("country {} has no factories", c.id.0),
                ));
            }
        }

        let mut valid_province_ids = BTreeSet::new();
        let mut centers = HashSet::with_capacity(raw_provinces.len());
        let mut province_owners = BTreeMap::new();
        let mut owned_counts: BTreeMap<CountryId, usize> = BTreeMap::new();
        for (idx, p) in raw_provinces.iter().enumerate() {
            if !valid_province_ids.insert(p.id) {
                errors.push((
                    format!("/provinces/{idx}/id"),
                    "PROV_DUP_ID",
                    format!("duplicate province ID {}", p.id.0),
                ));
            } else {
                province_owners.insert(p.id, p.owner);
            }
            if p.name.trim().is_empty() {
                errors.push((
                    format!("/provinces/{idx}/name"),
                    "PROV_EMPTY_NAME",
                    format!("province {} has no name", p.id.0),
                ));
            }
            if !centers.insert(p.center) {
                errors.push((
                    format!("/provinces/{idx}/center"),
                    "PROV_DUP_CENTER",
                    format!("duplicate map center for province {}", p.id.0),
                ));
            }
            if !valid_country_ids.contains(&p.owner) {
                errors.push((
                    format!("/provinces/{idx}/owner"),
                    "PROV_OWNER",
                    format!("unknown owner {} on province {}", p.owner.0, p.id.0),
                ));
            }
            if let Some(ctrl) = p.controller
                && !valid_country_ids.contains(&ctrl)
            {
                errors.push((
                    format!("/provinces/{idx}/controller"),
                    "PROV_CONTROLLER",
                    format!("unknown controller {} on province {}", ctrl.0, p.id.0),
                ));
            }
            *owned_counts.entry(p.owner).or_insert(0) += 1;
        }

        for (idx, c) in raw_countries.iter().enumerate() {
            match province_owners.get(&c.depot) {
                None => {
                    errors.push((
                        format!("/countries/{idx}/depot"),
                        "COUNTRY_DEPOT_MISSING",
                        format!("country {} depot {} does not exist", c.id.0, c.depot.0),
                    ));
                }
                Some(&owner) if owner != c.id => {
                    errors.push((
                        format!("/countries/{idx}/depot"),
                        "COUNTRY_DEPOT_OWNER",
                        format!(
                            "country {} depot {} is not legally owned by that country",
                            c.id.0, c.depot.0
                        ),
                    ));
                }
                _ => {}
            }
            if owned_counts.get(&c.id).copied().unwrap_or(0) == 0 {
                errors.push((
                    format!("/countries/{idx}"),
                    "COUNTRY_NO_PROVINCE",
                    format!("country {} owns no provinces", c.id.0),
                ));
            }
        }

        let mut raw_adj: BTreeMap<ProvinceId, Vec<ProvinceId>> = BTreeMap::new();
        for &pid in &valid_province_ids {
            raw_adj.insert(pid, Vec::new());
        }
        let mut link_set = BTreeSet::new();
        for (idx, &[a, b]) in links.iter().enumerate() {
            if a == b {
                errors.push((
                    format!("/links/{idx}"),
                    "LINK_SELF",
                    format!("self-link at province {}", a.0),
                ));
                continue;
            }
            if !valid_province_ids.contains(&a) {
                errors.push((
                    format!("/links/{idx}/0"),
                    "LINK_UNKNOWN",
                    format!("unknown province {}", a.0),
                ));
                continue;
            }
            if !valid_province_ids.contains(&b) {
                errors.push((
                    format!("/links/{idx}/1"),
                    "LINK_UNKNOWN",
                    format!("unknown province {}", b.0),
                ));
                continue;
            }
            let pair = canonical_link(a, b);
            if !link_set.insert(pair) {
                errors.push((
                    format!("/links/{idx}"),
                    "LINK_DUP",
                    format!("duplicate link {} - {}", pair.0.0, pair.1.0),
                ));
                continue;
            }
            raw_adj.entry(a).or_default().push(b);
            raw_adj.entry(b).or_default().push(a);
        }

        let mut rail_set = BTreeSet::new();
        for (idx, &[a, b]) in rails.iter().enumerate() {
            let pair = canonical_link(a, b);
            if !link_set.contains(&pair) {
                errors.push((
                    format!("/rails/{idx}"),
                    "RAIL_INVALID",
                    format!("rail link {} - {} is not a valid map link", a.0, b.0),
                ));
                continue;
            }
            rail_set.insert(pair);
        }

        let mut port_set = BTreeSet::new();
        for (idx, &p) in ports.iter().enumerate() {
            if !valid_province_ids.contains(&p) {
                errors.push((
                    format!("/ports/{idx}"),
                    "PORT_UNKNOWN",
                    format!("unknown port province {}", p.0),
                ));
                continue;
            }
            port_set.insert(p);
        }

        let mut seen_lane_ids = BTreeSet::new();
        let mut sea_lane_links = BTreeMap::new();
        let mut raw_all_adj = raw_adj.clone();
        for (idx, lane) in raw_sea_lanes.iter().enumerate() {
            if !seen_lane_ids.insert(lane.id) {
                errors.push((
                    format!("/sea_lanes/{idx}/id"),
                    "SEA_DUP_ID",
                    format!("duplicate sea lane ID {}", lane.id.0),
                ));
            }
            if lane.name.trim().is_empty() {
                errors.push((
                    format!("/sea_lanes/{idx}/name"),
                    "SEA_EMPTY_NAME",
                    format!("sea lane {} has no name", lane.id.0),
                ));
            }
            if lane.hours == 0 || lane.capacity == 0 {
                errors.push((
                    format!("/sea_lanes/{idx}"),
                    "SEA_ZERO_PARAM",
                    format!(
                        "sea lane {} must have positive hours and capacity",
                        lane.id.0
                    ),
                ));
            }
            let [a, b] = lane.endpoints;
            if a == b {
                errors.push((
                    format!("/sea_lanes/{idx}/endpoints"),
                    "SEA_SELF",
                    format!("sea lane {} self-links province {}", lane.id.0, a.0),
                ));
                continue;
            }
            if !valid_province_ids.contains(&a) {
                errors.push((
                    format!("/sea_lanes/{idx}/endpoints/0"),
                    "SEA_UNKNOWN_PROV",
                    format!("sea lane {} unknown province {}", lane.id.0, a.0),
                ));
                continue;
            }
            if !valid_province_ids.contains(&b) {
                errors.push((
                    format!("/sea_lanes/{idx}/endpoints/1"),
                    "SEA_UNKNOWN_PROV",
                    format!("sea lane {} unknown province {}", lane.id.0, b.0),
                ));
                continue;
            }
            let pair = canonical_link(a, b);
            if link_set.contains(&pair) {
                errors.push((
                    format!("/sea_lanes/{idx}/endpoints"),
                    "SEA_DUP_LAND",
                    format!(
                        "sea lane {} duplicates land link {} - {}",
                        lane.id.0, pair.0.0, pair.1.0
                    ),
                ));
                continue;
            }
            if sea_lane_links.insert(pair, lane.id).is_some() {
                errors.push((
                    format!("/sea_lanes/{idx}/endpoints"),
                    "SEA_DUP_PAIR",
                    format!("duplicate sea lane between {} and {}", pair.0.0, pair.1.0),
                ));
                continue;
            }
            raw_all_adj.entry(a).or_default().push(b);
            raw_all_adj.entry(b).or_default().push(a);
        }

        let mut member_to_alliance: BTreeMap<CountryId, usize> = BTreeMap::new();
        for (idx, al) in initial_alliances.iter().enumerate() {
            if al.name.trim().is_empty() {
                errors.push((
                    format!("/initial_alliances/{idx}/name"),
                    "ALLIANCE_EMPTY_NAME",
                    "initial alliance name cannot be empty".into(),
                ));
            }
            let mut local = BTreeSet::new();
            for (midx, &member) in al.members.iter().enumerate() {
                if !valid_country_ids.contains(&member) {
                    errors.push((
                        format!("/initial_alliances/{idx}/members/{midx}"),
                        "ALLIANCE_UNKNOWN_COUNTRY",
                        format!("initial alliance references unknown country {}", member.0),
                    ));
                    continue;
                }
                if !local.insert(member) {
                    errors.push((
                        format!("/initial_alliances/{idx}/members/{midx}"),
                        "ALLIANCE_DUP_MEMBER",
                        format!("duplicate member {} in initial alliance", member.0),
                    ));
                    continue;
                }
                if member_to_alliance.insert(member, idx).is_some() {
                    errors.push((
                        format!("/initial_alliances/{idx}/members/{midx}"),
                        "ALLIANCE_MULTI",
                        format!("country {} belongs to multiple initial alliances", member.0),
                    ));
                }
            }
            if local.len() < 2 {
                errors.push((
                    format!("/initial_alliances/{idx}/members"),
                    "ALLIANCE_TOO_SMALL",
                    "initial alliance requires at least two unique countries".into(),
                ));
            }
        }

        let mut seen_wars = BTreeSet::new();
        for (idx, &[a, b]) in initial_wars.iter().enumerate() {
            if a == b {
                errors.push((
                    format!("/initial_wars/{idx}"),
                    "WAR_SELF",
                    "initial war cannot pit a country against itself".into(),
                ));
                continue;
            }
            if !valid_country_ids.contains(&a) || !valid_country_ids.contains(&b) {
                errors.push((
                    format!("/initial_wars/{idx}"),
                    "WAR_UNKNOWN",
                    "initial war references unknown country".into(),
                ));
                continue;
            }
            let pair = if a <= b { (a, b) } else { (b, a) };
            if !seen_wars.insert(pair) {
                errors.push((
                    format!("/initial_wars/{idx}"),
                    "WAR_DUP",
                    format!("duplicate initial war {} - {}", pair.0.0, pair.1.0),
                ));
            }
            if let (Some(&aa), Some(&ab)) = (member_to_alliance.get(&a), member_to_alliance.get(&b))
                && aa == ab
            {
                errors.push((
                    format!("/initial_wars/{idx}"),
                    "WAR_ALLY_CONFLICT",
                    format!(
                        "initial war between {} and {} conflicts with initial alliance",
                        a.0, b.0
                    ),
                ));
            }
        }

        // Verify the combined land + sea theater graph is connected so all countries can interact.
        if let Some(&start_id) = valid_province_ids.first() {
            let mut seen = BTreeSet::from([start_id]);
            let mut stack = vec![start_id];
            while let Some(cur) = stack.pop() {
                if let Some(nbrs) = raw_all_adj.get(&cur) {
                    for &next in nbrs {
                        if seen.insert(next) {
                            stack.push(next);
                        }
                    }
                }
            }
            for (idx, p) in raw_provinces.iter().enumerate() {
                if valid_province_ids.contains(&p.id) && !seen.contains(&p.id) {
                    errors.push((
                        format!("/provinces/{idx}"),
                        "PROV_DISCONNECTED",
                        format!("disconnected province {}", p.id.0),
                    ));
                }
            }
        }

        let mut unit_ids = HashSet::with_capacity(raw_units.len());
        for (idx, u) in raw_units.iter().enumerate() {
            if !unit_ids.insert(u.id) {
                errors.push((
                    format!("/units/{idx}/id"),
                    "UNIT_DUP_ID",
                    format!("duplicate unit ID {}", u.id.0),
                ));
            }
            if !valid_country_ids.contains(&u.owner) {
                errors.push((
                    format!("/units/{idx}/owner"),
                    "UNIT_OWNER",
                    format!("unit {} has unknown owner {}", u.id.0, u.owner.0),
                ));
            }
            if !valid_province_ids.contains(&u.at) {
                errors.push((
                    format!("/units/{idx}/at"),
                    "UNIT_LOCATION",
                    format!("unit {} starts at unknown province {}", u.id.0, u.at.0),
                ));
            }
            if u.code.trim().is_empty() || u.name.trim().is_empty() {
                errors.push((
                    format!("/units/{idx}"),
                    "UNIT_EMPTY",
                    format!("unit {} missing code or name", u.id.0),
                ));
            }
        }

        if !errors.is_empty() {
            return Err(errors);
        }

        let mut countries = raw_countries;
        countries.sort_unstable_by_key(|c| c.id);
        for (idx, c) in countries.iter().enumerate() {
            country_indices.insert(c.id, idx);
        }
        let mut provinces = raw_provinces;
        provinces.sort_unstable_by_key(|p| p.id);
        let mut province_indices = HashMap::with_capacity(provinces.len());
        for (idx, p) in provinces.iter().enumerate() {
            province_indices.insert(p.id, idx);
        }
        let mut neighbors = vec![vec![]; provinces.len()];
        let mut all_neighbors = vec![vec![]; provinces.len()];
        for (idx, p) in provinces.iter().enumerate() {
            if let Some(mut adj) = raw_adj.remove(&p.id) {
                adj.sort_unstable();
                neighbors[idx] = adj;
            }
            if let Some(mut adj) = raw_all_adj.remove(&p.id) {
                adj.sort_unstable();
                all_neighbors[idx] = adj;
            }
        }
        let mut sea_lanes = raw_sea_lanes;
        sea_lanes.sort_unstable_by_key(|l| l.id);
        let mut sea_lane_indices = HashMap::with_capacity(sea_lanes.len());
        for (idx, lane) in sea_lanes.iter().enumerate() {
            sea_lane_indices.insert(lane.id, idx);
        }
        let mut units = raw_units;
        units.sort_unstable_by_key(|u| u.id);

        Ok(Self {
            name,
            metadata,
            countries,
            country_indices,
            provinces,
            province_indices,
            neighbors,
            all_neighbors,
            rails: rail_set,
            ports: port_set,
            sea_lanes,
            sea_lane_indices,
            sea_lane_links,
            initial_alliances,
            initial_wars,
            units,
        })
    }

    fn validate(raw: RawTheater) -> Result<Self, String> {
        Self::validate_raw_all(raw).map_err(|mut errs| errs.remove(0).2)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn metadata(&self) -> Option<&ScenarioMetadata> {
        self.metadata.as_ref()
    }

    pub fn duration_hours(&self) -> u32 {
        self.metadata
            .as_ref()
            .and_then(|m| m.duration_hours)
            .unwrap_or(super::END)
    }

    pub fn initial_alliances(&self) -> &[InitialAllianceSpec] {
        &self.initial_alliances
    }

    pub fn has_maritime(&self) -> bool {
        !self.sea_lanes.is_empty()
            || self
                .countries
                .iter()
                .any(|c| c.starting_air_wings > 0 || c.starting_convoys > 0)
    }

    pub fn countries(&self) -> &[CountrySpec] {
        &self.countries
    }

    pub fn country(&self, id: CountryId) -> Option<&CountrySpec> {
        Some(&self.countries[*self.country_indices.get(&id)?])
    }

    pub fn provinces(&self) -> &[TheaterProvince] {
        &self.provinces
    }

    pub fn province(&self, id: ProvinceId) -> Option<&TheaterProvince> {
        Some(&self.provinces[*self.province_indices.get(&id)?])
    }

    /// Land-only neighbors of `id`.
    pub fn neighbors(&self, id: ProvinceId) -> Option<&[ProvinceId]> {
        Some(&self.neighbors[*self.province_indices.get(&id)?])
    }

    /// Combined land and sea-lane neighbors of `id`.
    pub fn all_neighbors(&self, id: ProvinceId) -> Option<&[ProvinceId]> {
        Some(&self.all_neighbors[*self.province_indices.get(&id)?])
    }

    pub fn is_port(&self, id: ProvinceId) -> bool {
        self.ports.contains(&id)
    }

    pub fn ports(&self) -> &BTreeSet<ProvinceId> {
        &self.ports
    }

    pub fn sea_lanes(&self) -> &[SeaLaneSpec] {
        &self.sea_lanes
    }

    pub fn sea_lane(&self, id: SeaLaneId) -> Option<&SeaLaneSpec> {
        Some(&self.sea_lanes[*self.sea_lane_indices.get(&id)?])
    }

    pub fn sea_lane_between(&self, a: ProvinceId, b: ProvinceId) -> Option<&SeaLaneSpec> {
        let id = *self.sea_lane_links.get(&canonical_link(a, b))?;
        self.sea_lane(id)
    }

    pub fn initial_wars(&self) -> &[[CountryId; 2]] {
        &self.initial_wars
    }

    pub fn units(&self) -> &[UnitSpec] {
        &self.units
    }

    pub fn is_rail(&self, a: ProvinceId, b: ProvinceId) -> bool {
        self.rails.contains(&canonical_link(a, b))
    }

    pub fn travel_time(&self, from: ProvinceId, to: ProvinceId) -> u32 {
        if let Some(lane) = self.sea_lane_between(from, to) {
            return lane.hours;
        }
        if self.is_rail(from, to) {
            return 1;
        }
        match self.province(to).expect("validated neighbor").terrain {
            Terrain::Urban => 1,
            Terrain::Plains | Terrain::Forest => 2,
            Terrain::Hills => 3,
        }
    }

    pub fn hours(&self, path: &[ProvinceId]) -> u32 {
        path.windows(2).map(|p| self.travel_time(p[0], p[1])).sum()
    }

    pub fn base_capacity(&self, a: ProvinceId, b: ProvinceId, seed: u32) -> u32 {
        if let Some(lane) = self.sea_lane_between(a, b) {
            return lane.capacity;
        }
        let (x, y) = canonical_link(a, b);
        if self.is_rail(x, y) {
            return 10;
        }
        let mix =
            x.0.wrapping_mul(31)
                .wrapping_add(y.0.wrapping_mul(17))
                .wrapping_add(seed);
        6 + mix % 5
    }

    pub fn field_capacity(&self, a: ProvinceId, b: ProvinceId, hour: u32, seed: u32) -> u32 {
        let base = self.base_capacity(a, b, seed);
        let penalty = match network::weather(hour, seed) {
            Weather::Clear => 0,
            Weather::Rain => 1,
            Weather::Storm => 3,
        };
        base.saturating_sub(penalty).max(1)
    }

    /// Shortest deterministic land-only path (min travel hours, then lowest next ID).
    pub fn route(
        &self,
        from: ProvinceId,
        to: ProvinceId,
        can_depart: impl FnMut(ProvinceId) -> bool,
        can_enter: impl FnMut(ProvinceId) -> bool,
    ) -> Option<Vec<ProvinceId>> {
        self.route_with_edges(from, to, false, can_depart, can_enter, |_, _| true)
    }

    /// Shortest deterministic path across land links and optionally sea lanes.
    pub fn route_with_edges(
        &self,
        from: ProvinceId,
        to: ProvinceId,
        include_sea: bool,
        mut can_depart: impl FnMut(ProvinceId) -> bool,
        mut can_enter: impl FnMut(ProvinceId) -> bool,
        mut can_cross: impl FnMut(ProvinceId, ProvinceId) -> bool,
    ) -> Option<Vec<ProvinceId>> {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;

        self.province(from)?;
        self.province(to)?;
        if from == to {
            return can_depart(from).then(|| vec![from]);
        }
        if !can_depart(from) || !can_enter(to) {
            return None;
        }
        let mut best = BTreeMap::from([(to, (0u32, to))]);
        let mut queue = BinaryHeap::from([Reverse((0u32, to))]);
        while let Some(Reverse((cost, at))) = queue.pop() {
            if at == from {
                let mut here = from;
                let mut path = vec![here];
                while here != to {
                    here = best[&here].1;
                    path.push(here);
                }
                return Some(path);
            }
            if cost != best[&at].0 {
                continue;
            }
            let nbrs = if include_sea {
                self.all_neighbors(at)?
            } else {
                self.neighbors(at)?
            };
            for &prev in nbrs {
                if !can_depart(prev) {
                    continue;
                }
                if prev != from && !can_enter(prev) {
                    continue;
                }
                if !can_cross(prev, at) {
                    continue;
                }
                let candidate = (cost + self.travel_time(prev, at), at);
                let known = best.entry(prev).or_insert((u32::MAX, at));
                if candidate.0 < known.0 {
                    queue.push(Reverse((candidate.0, prev)));
                }
                *known = candidate.min(*known);
            }
        }
        None
    }
}
