//! One production shift per campaign hour, after combat updates control.
use crate::{
    campaign::Formation,
    network::DEMAND,
    world::{Country, ProvinceId, Terrain, World},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FACTORIES: u8 = 4;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Product {
    Rifles,
    Kits,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum IndustryOrder {
    /// Any factories not assigned to rifles produce field kits.
    AllocateRifles(u8),
    Prioritize(Product),
}

/// The first constraint preventing the next replacement this shift.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Shortage {
    Unstaffed(Product),
    Capacity(Product),
    Steel(Product),
    Cloth,
    Manpower,
    Supply,
}

impl Shortage {
    pub fn advice(self) -> (&'static str, &'static str) {
        use Product::{Kits, Rifles};
        match self {
            Self::Unstaffed(Rifles) => (
                "Rifle queue has no factories",
                "Move a factory from field kits to rifles.",
            ),
            Self::Unstaffed(Kits) => (
                "Field kit queue has no factories",
                "Move a factory from rifles to field kits.",
            ),
            Self::Capacity(Rifles) => (
                "Rifle queue at capacity",
                "Assign another rifle factory or allow a shift to catch up.",
            ),
            Self::Capacity(Kits) => (
                "Field kit queue at capacity",
                "Assign another kit factory or allow a shift to catch up.",
            ),
            Self::Steel(Rifles) => (
                "Steel shortage in the rifle queue",
                "Give rifles first pick of steel or take plains or hills.",
            ),
            Self::Steel(Kits) => (
                "Steel shortage in the field kit queue",
                "Give kits first pick of steel or take plains or hills.",
            ),
            Self::Cloth => (
                "Cloth shortage in the field kit queue",
                "Secure forest or plains territory to supply cloth.",
            ),
            Self::Manpower => (
                "No recruits available",
                "Hold two provinces per recruit needed each hour.",
            ),
            Self::Supply => (
                "Frontline deliveries below demand",
                "Check the supply map. A brigade needs 5/5 to receive replacements.",
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Shift {
    pub steel: u32,
    pub cloth: u32,
    pub recruits: u32,
    pub rifles: u32,
    pub kits: u32,
    pub requested: u32,
    pub replaced: u32,
    pub shortage: Option<Shortage>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Industry {
    pub rifle_factories: u8,
    pub priority: Product,
    pub steel: u32,
    pub cloth: u32,
    pub manpower: u32,
    pub rifles: u32,
    pub kits: u32,
    pub total_replaced: u32,
    pub last: Shift,
}

impl Default for Industry {
    fn default() -> Self {
        Self {
            rifle_factories: FACTORIES / 2,
            priority: Product::Rifles,
            steel: 0,
            cloth: 0,
            manpower: 0,
            rifles: 0,
            kits: 0,
            total_replaced: 0,
            last: Shift::default(),
        }
    }
}

impl Industry {
    pub fn apply(&mut self, order: IndustryOrder) -> Result<(), String> {
        match order {
            IndustryOrder::AllocateRifles(count) => {
                if count > FACTORIES {
                    return Err(format!("Only {FACTORIES} factories available"));
                }
                self.rifle_factories = count;
            }
            IndustryOrder::Prioritize(product) => self.priority = product,
        }
        Ok(())
    }

    pub fn factories(&self, product: Product) -> u8 {
        match product {
            Product::Rifles => self.rifle_factories,
            Product::Kits => FACTORIES - self.rifle_factories,
        }
    }

    fn produce(&mut self, product: Product) {
        let count = u32::from(self.factories(product)).min(self.steel);
        match product {
            Product::Rifles => {
                self.steel -= count;
                self.rifles += count;
                self.last.rifles = count;
            }
            Product::Kits => {
                let built = count.min(self.cloth);
                self.steel -= built;
                self.cloth -= built;
                self.kits += built;
                self.last.kits = built;
            }
        }
    }

    fn bottleneck(&self) -> Option<Shortage> {
        if self.manpower == 0 {
            return Some(Shortage::Manpower);
        }
        let (product, built) = if self.rifles == 0 {
            (Product::Rifles, self.last.rifles)
        } else if self.kits == 0 {
            (Product::Kits, self.last.kits)
        } else {
            return None;
        };
        let assigned = self.factories(product);
        Some(if assigned == 0 {
            Shortage::Unstaffed(product)
        } else if built == u32::from(assigned) {
            Shortage::Capacity(product)
        } else if product == Product::Kits && self.cloth == 0 {
            Shortage::Cloth
        } else {
            Shortage::Steel(product)
        })
    }

    pub fn tick(
        &mut self,
        side: Country,
        units: &mut [Formation],
        control: &BTreeMap<ProvinceId, Option<Country>>,
        world: &World,
    ) {
        self.last = Shift::default();
        let mut held = 0;
        for province in world.provinces() {
            if control.get(&province.id) != Some(&Some(side)) {
                continue;
            }
            held += 1;
            match province.terrain {
                Terrain::Plains => {
                    self.last.steel += 1;
                    self.last.cloth += 1;
                }
                Terrain::Hills => self.last.steel += 1,
                Terrain::Forest => self.last.cloth += 1,
                Terrain::Urban => {}
            }
        }
        self.last.recruits = held / 2;
        self.steel += self.last.steel;
        self.cloth += self.last.cloth;
        self.manpower += self.last.recruits;

        self.produce(self.priority);
        self.produce(match self.priority {
            Product::Rifles => Product::Kits,
            Product::Kits => Product::Rifles,
        });

        // Sort temporary references, never the campaign's formation storage.
        let mut wounded: Vec<_> = units
            .iter_mut()
            .filter(|u| u.side == side && (1..100).contains(&u.strength))
            .collect();
        wounded.sort_unstable_by_key(|u| (u.strength, u.id));
        self.last.requested = wounded.len() as u32;
        for u in wounded {
            if u.supply.received < DEMAND {
                self.last.shortage.get_or_insert(Shortage::Supply);
                continue;
            }
            if let Some(reason) = self.bottleneck() {
                self.last.shortage = Some(reason);
                break;
            }
            self.rifles -= 1;
            self.kits -= 1;
            self.manpower -= 1;
            u.strength += 1;
            self.last.replaced += 1;
        }
        self.total_replaced += self.last.replaced;
    }
}
