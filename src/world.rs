//! Static scenario data, independent of the legacy campaign save and renderer.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Authored ID, never a vector index. Reordering the source file is safe.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct ProvinceId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Country {
    Alder,
    Veyra,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Terrain {
    Plains,
    Forest,
    Hills,
    Urban,
}

#[derive(Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Province {
    pub id: ProvinceId,
    pub name: String,
    /// Map-space anchor, independent of screen size.
    pub center: [u32; 2],
    pub terrain: Terrain,
    pub owner: Country,
    /// Initial occupying country. None indicates contested territory.
    pub controller: Option<Country>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    depot: ProvinceId,
    objective: ProvinceId,
    provinces: Vec<Province>,
    links: Vec<[ProvinceId; 2]>,
}

#[derive(Debug)]
pub struct World {
    depot: ProvinceId,
    objective: ProvinceId,
    provinces: Vec<Province>,
    // Only look up IDs through the hash table. Iteration follows sorted vectors.
    indices: HashMap<ProvinceId, usize>,
    neighbors: Vec<Vec<ProvinceId>>,
}

impl World {
    /// Embed the original scenario so standalone builds need no asset directory.
    pub fn kestrel() -> Result<Self, String> {
        Self::from_json(include_str!("../scenarios/kestrel.json"))
    }

    /// Expand the original two corridors with crossroads and feeder roads.
    /// Keep a province's ID tied to its coordinates, never the loop index of
    /// the included cells. The six skipped sites lie on existing diagonals.
    pub fn regional() -> Result<Self, String> {
        let mut scenario: Scenario =
            serde_json::from_str(include_str!("../scenarios/kestrel.json"))
                .map_err(|e| e.to_string())?;
        let roots = [
            "Birch", "Thorn", "Elm", "Marsh", "Oak", "West", "Lark", "East", "Finch", "Slate",
            "Grey", "Hare", "Fox",
        ];
        let endings = [
            "crest", "holt", "wick", "mere", "ford", "well", "brook", "mill", "stead",
        ];
        let mut grid = [[None; 13]; 9];
        for p in &scenario.provinces {
            let [x, y] = p.center;
            grid[y as usize][x as usize] = Some(p.id);
        }
        for (y, ending) in endings.iter().enumerate() {
            for (x, root) in roots.iter().enumerate() {
                if matches!((x, y), (1 | 11, 2 | 4) | (3 | 9, 6)) {
                    continue;
                }
                let id = *grid[y][x].get_or_insert_with(|| {
                    let id = ProvinceId(1000 + (y * 13 + x) as u32);
                    let owner = if x < 6 || (x == 6 && y >= 4) {
                        Country::Alder
                    } else {
                        Country::Veyra
                    };
                    let terrain = match (x, y) {
                        (0 | 4 | 8 | 12, 4 | 8) | (6, 3) => Terrain::Urban,
                        (7..=12, 0..=2) | (0..=2, 6..=8) => Terrain::Hills,
                        (0..=5, 0..=1) | (7..=10, 5..=7) | (3..=4, 3..=4) => Terrain::Forest,
                        _ => Terrain::Plains,
                    };
                    scenario.provinces.push(Province {
                        id,
                        name: format!("{root}{ending}"),
                        center: [x as u32, y as u32],
                        terrain,
                        owner,
                        controller: Some(owner),
                    });
                    id
                });
                if x > 0
                    && let Some(west) = grid[y][x - 1]
                {
                    scenario.links.push([id, west]);
                }
                if y > 0
                    && let Some(north) = grid[y - 1][x]
                {
                    scenario.links.push([id, north]);
                }
            }
        }
        Self::validate(scenario)
    }

    pub fn from_json(input: &str) -> Result<Self, String> {
        Self::validate(serde_json::from_str(input).map_err(|e| e.to_string())?)
    }

    fn validate(scenario: Scenario) -> Result<Self, String> {
        let Scenario {
            depot,
            objective,
            mut provinces,
            links,
        } = scenario;
        provinces.sort_unstable_by_key(|province| province.id);
        let mut indices = HashMap::with_capacity(provinces.len());
        let mut centers = HashSet::with_capacity(provinces.len());
        for (index, province) in provinces.iter().enumerate() {
            let id = province.id;
            if indices.insert(id, index).is_some() {
                return Err(format!("duplicate province ID {}", id.0));
            }
            if province.name.trim().is_empty() {
                return Err(format!("province {} has no name", id.0));
            }
            if !centers.insert(province.center) {
                return Err(format!("duplicate map center for province {}", id.0));
            }
        }
        let index = |id: ProvinceId| {
            indices
                .get(&id)
                .copied()
                .ok_or_else(|| format!("unknown province {}", id.0))
        };
        let start = index(depot)?;
        let end = index(objective)?;
        if start == end {
            return Err("depot and objective must be distinct".into());
        }

        let mut neighbors = vec![vec![]; provinces.len()];
        for [a, b] in links {
            if a == b {
                return Err(format!("self-link at province {}", a.0));
            }
            neighbors[index(a)?].push(b);
            neighbors[index(b)?].push(a);
        }
        for (province, adjacent) in provinces.iter().zip(&mut neighbors) {
            adjacent.sort_unstable();
            if let Some(pair) = adjacent.windows(2).find(|pair| pair[0] == pair[1]) {
                return Err(format!("duplicate link {} - {}", province.id.0, pair[0].0));
            }
        }

        let mut seen = vec![false; provinces.len()];
        seen[start] = true;
        let mut pending = vec![start];
        while let Some(current) = pending.pop() {
            for id in &neighbors[current] {
                let next = indices[id];
                if !seen[next] {
                    seen[next] = true;
                    pending.push(next);
                }
            }
        }
        if !seen[end] {
            return Err(format!(
                "unreachable objective {} from depot {}",
                objective.0, depot.0
            ));
        }
        Ok(Self {
            depot,
            objective,
            provinces,
            indices,
            neighbors,
        })
    }

    pub fn depot(&self) -> ProvinceId {
        self.depot
    }
    pub fn objective(&self) -> ProvinceId {
        self.objective
    }
    pub fn provinces(&self) -> &[Province] {
        &self.provinces
    }
    pub fn province(&self, id: ProvinceId) -> Option<&Province> {
        Some(&self.provinces[*self.indices.get(&id)?])
    }
    pub fn neighbors(&self, id: ProvinceId) -> Option<&[ProvinceId]> {
        Some(&self.neighbors[*self.indices.get(&id)?])
    }
}
