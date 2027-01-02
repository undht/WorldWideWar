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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTheater {
    name: String,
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
    initial_wars: Vec<[CountryId; 2]>,
    units: Vec<UnitSpec>,
}

/// Immutable static scenario definition for multi-country v5/v6 campaigns.
#[derive(Clone, Debug)]
pub struct Theater {
    name: String,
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

    pub fn from_json(input: &str) -> Result<Self, String> {
        Self::validate(serde_json::from_str(input).map_err(|e| e.to_string())?)
    }

    fn validate(raw: RawTheater) -> Result<Self, String> {
        let RawTheater {
            name,
            mut countries,
            mut provinces,
            links,
            rails,
            ports,
            mut sea_lanes,
            initial_wars,
            mut units,
        } = raw;
        if name.trim().is_empty() {
            return Err("scenario name cannot be empty".into());
        }
        if countries.len() < 2 {
            return Err("scenario requires at least two countries".into());
        }
        countries.sort_unstable_by_key(|c| c.id);
        let mut country_indices = HashMap::with_capacity(countries.len());
        let mut country_codes = HashSet::with_capacity(countries.len());
        for (idx, c) in countries.iter().enumerate() {
            if country_indices.insert(c.id, idx).is_some() {
                return Err(format!("duplicate country ID {}", c.id.0));
            }
            if c.name.trim().is_empty() || c.code.trim().is_empty() {
                return Err(format!("country {} missing name or code", c.id.0));
            }
            if !country_codes.insert(c.code.clone()) {
                return Err(format!("duplicate country code {}", c.code));
            }
            if c.factories == 0 {
                return Err(format!("country {} has no factories", c.id.0));
            }
        }

        provinces.sort_unstable_by_key(|p| p.id);
        let mut province_indices = HashMap::with_capacity(provinces.len());
        let mut centers = HashSet::with_capacity(provinces.len());
        let mut owned_counts: BTreeMap<CountryId, usize> = BTreeMap::new();
        for (idx, p) in provinces.iter().enumerate() {
            if province_indices.insert(p.id, idx).is_some() {
                return Err(format!("duplicate province ID {}", p.id.0));
            }
            if p.name.trim().is_empty() {
                return Err(format!("province {} has no name", p.id.0));
            }
            if !centers.insert(p.center) {
                return Err(format!("duplicate map center for province {}", p.id.0));
            }
            if !country_indices.contains_key(&p.owner) {
                return Err(format!(
                    "unknown owner {} on province {}",
                    p.owner.0, p.id.0
                ));
            }
            if let Some(ctrl) = p.controller
                && !country_indices.contains_key(&ctrl)
            {
                return Err(format!(
                    "unknown controller {} on province {}",
                    ctrl.0, p.id.0
                ));
            }
            *owned_counts.entry(p.owner).or_insert(0) += 1;
        }

        for c in &countries {
            let Some(&depot_idx) = province_indices.get(&c.depot) else {
                return Err(format!(
                    "country {} depot {} does not exist",
                    c.id.0, c.depot.0
                ));
            };
            if provinces[depot_idx].owner != c.id {
                return Err(format!(
                    "country {} depot {} is not legally owned by that country",
                    c.id.0, c.depot.0
                ));
            }
            if owned_counts.get(&c.id).copied().unwrap_or(0) == 0 {
                return Err(format!("country {} owns no provinces", c.id.0));
            }
        }

        let mut neighbors = vec![vec![]; provinces.len()];
        let mut link_set = BTreeSet::new();
        for [a, b] in links {
            if a == b {
                return Err(format!("self-link at province {}", a.0));
            }
            let &ia = province_indices
                .get(&a)
                .ok_or_else(|| format!("unknown province {}", a.0))?;
            let &ib = province_indices
                .get(&b)
                .ok_or_else(|| format!("unknown province {}", b.0))?;
            let pair = canonical_link(a, b);
            if !link_set.insert(pair) {
                return Err(format!("duplicate link {} - {}", pair.0.0, pair.1.0));
            }
            neighbors[ia].push(b);
            neighbors[ib].push(a);
        }
        for adj in &mut neighbors {
            adj.sort_unstable();
        }

        let mut rail_set = BTreeSet::new();
        for [a, b] in rails {
            let pair = canonical_link(a, b);
            if !link_set.contains(&pair) {
                return Err(format!(
                    "rail link {} - {} is not a valid map link",
                    a.0, b.0
                ));
            }
            rail_set.insert(pair);
        }

        let mut port_set = BTreeSet::new();
        for p in ports {
            if !province_indices.contains_key(&p) {
                return Err(format!("unknown port province {}", p.0));
            }
            port_set.insert(p);
        }

        sea_lanes.sort_unstable_by_key(|l| l.id);
        let mut sea_lane_indices = HashMap::with_capacity(sea_lanes.len());
        let mut sea_lane_links = BTreeMap::new();
        let mut all_neighbors = neighbors.clone();
        for (idx, lane) in sea_lanes.iter().enumerate() {
            if sea_lane_indices.insert(lane.id, idx).is_some() {
                return Err(format!("duplicate sea lane ID {}", lane.id.0));
            }
            if lane.name.trim().is_empty() {
                return Err(format!("sea lane {} has no name", lane.id.0));
            }
            if lane.hours == 0 || lane.capacity == 0 {
                return Err(format!(
                    "sea lane {} must have positive hours and capacity",
                    lane.id.0
                ));
            }
            let [a, b] = lane.endpoints;
            if a == b {
                return Err(format!(
                    "sea lane {} self-links province {}",
                    lane.id.0, a.0
                ));
            }
            let &ia = province_indices
                .get(&a)
                .ok_or_else(|| format!("sea lane {} unknown province {}", lane.id.0, a.0))?;
            let &ib = province_indices
                .get(&b)
                .ok_or_else(|| format!("sea lane {} unknown province {}", lane.id.0, b.0))?;
            let pair = canonical_link(a, b);
            if link_set.contains(&pair) {
                return Err(format!(
                    "sea lane {} duplicates land link {} - {}",
                    lane.id.0, pair.0.0, pair.1.0
                ));
            }
            if sea_lane_links.insert(pair, lane.id).is_some() {
                return Err(format!(
                    "duplicate sea lane between {} and {}",
                    pair.0.0, pair.1.0
                ));
            }
            all_neighbors[ia].push(b);
            all_neighbors[ib].push(a);
        }
        for adj in &mut all_neighbors {
            adj.sort_unstable();
        }

        for &[a, b] in &initial_wars {
            if a == b {
                return Err("initial war cannot pit a country against itself".into());
            }
            if !country_indices.contains_key(&a) || !country_indices.contains_key(&b) {
                return Err("initial war references unknown country".into());
            }
        }

        // Verify the combined land + sea theater graph is connected so all countries can interact.
        if !provinces.is_empty() {
            let mut seen = vec![false; provinces.len()];
            seen[0] = true;
            let mut stack = vec![0];
            while let Some(cur) = stack.pop() {
                for id in &all_neighbors[cur] {
                    let next = province_indices[id];
                    if !seen[next] {
                        seen[next] = true;
                        stack.push(next);
                    }
                }
            }
            if let Some((idx, _)) = seen.iter().enumerate().find(|&(_, &ok)| !ok) {
                return Err(format!("disconnected province {}", provinces[idx].id.0));
            }
        }

        units.sort_unstable_by_key(|u| u.id);
        let mut unit_ids = HashSet::with_capacity(units.len());
        for u in &units {
            if !unit_ids.insert(u.id) {
                return Err(format!("duplicate unit ID {}", u.id.0));
            }
            if !country_indices.contains_key(&u.owner) {
                return Err(format!("unit {} has unknown owner {}", u.id.0, u.owner.0));
            }
            if !province_indices.contains_key(&u.at) {
                return Err(format!(
                    "unit {} starts at unknown province {}",
                    u.id.0, u.at.0
                ));
            }
            if u.code.trim().is_empty() || u.name.trim().is_empty() {
                return Err(format!("unit {} missing code or name", u.id.0));
            }
        }

        Ok(Self {
            name,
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
            initial_wars,
            units,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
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
