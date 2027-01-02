//! Side-specific doctrine, brigade design and one research slot per campaign.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Technology {
    Radios,
    Works,
}

impl Technology {
    pub fn duration(self) -> u32 {
        match self {
            Self::Radios => 6,
            Self::Works => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Doctrine {
    #[default]
    Balanced,
    Maneuver,
    Entrench,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Kit {
    #[default]
    Rifles,
    Assault,
    Sappers,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum StaffOrder {
    Research(Technology),
    Doctrine(Doctrine),
    Design(usize, Kit),
    Group(bool),
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Staff {
    pub grouped: bool,
    pub doctrine: Doctrine,
    pub design: [Kit; 2],
    pub research: Option<Technology>,
    pub progress: u32,
}

impl Staff {
    pub fn apply(&mut self, order: StaffOrder) -> Result<(), String> {
        match order {
            StaffOrder::Research(tech) => {
                if self.research.is_some() {
                    return Err("One project per campaign".into());
                }
                self.research = Some(tech);
            }
            StaffOrder::Doctrine(doctrine) => self.doctrine = doctrine,
            StaffOrder::Design(local_id, kit) => {
                *self.design.get_mut(local_id).ok_or("Unknown brigade")? = kit;
            }
            StaffOrder::Group(linked) => self.grouped = linked,
        }
        Ok(())
    }

    /// Called after combat. A project finishing this hour affects the next battle.
    pub fn tick(&mut self) {
        if let Some(tech) = self.research {
            self.progress = (self.progress + 1).min(tech.duration());
        }
    }

    pub fn bonus(&self, local_id: usize, holding: bool) -> u32 {
        let Some(kit) = self.design.get(local_id) else {
            return 0;
        };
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
