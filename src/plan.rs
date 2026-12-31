use glam::IVec2;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type Site = (i32, i32);
pub const DIRECTIONS: [Site; 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

pub fn step(start: Site, direction: Site, distance: i32) -> Site {
    (IVec2::from(start) + IVec2::from(direction) * distance).into()
}

#[derive(Clone, Copy, Deserialize, Serialize, Debug, PartialEq)]
pub enum Roof {
    Auto,
    Gable,
    DoubleGable,
    Gambrel,
    Shed,
    Monitor,
    Sawtooth,
    Flat,
}

#[derive(Clone, Copy, Deserialize, Serialize, Debug)]
pub enum Profile {
    Manufacturing,
    Steam,
    Refinery,
    Sawmill,
    Warehouse,
    Railway,
    Service,
}

pub struct ProfileSpec {
    pub bay_width: i32,
    pub extra_courses: i32,
    pub roofs: [Roof; 4],
    pub stacks: usize,
}

impl Profile {
    // Clear span rhythm, extra wall courses, preferred silhouettes, stack count
    pub fn spec(self) -> ProfileSpec {
        use Roof::*;
        let (bay_width, extra_courses, roofs, stacks) = match self {
            Self::Manufacturing => (6, 3, [Monitor, Gable, Sawtooth, DoubleGable], 1),
            Self::Steam => (5, 5, [Gable, Monitor, Gambrel, DoubleGable], 2),
            Self::Refinery => (4, 6, [Flat, Shed, Sawtooth, Monitor], 3),
            Self::Sawmill => (7, 2, [Shed, Sawtooth, Monitor, Gable], 1),
            Self::Warehouse => (5, 4, [Gable, Flat, Gambrel, DoubleGable], 0),
            Self::Railway => (8, 4, [Monitor, Sawtooth, DoubleGable, Gable], 0),
            Self::Service => (4, 1, [Gable, Shed, Flat, Gambrel], 0),
        };

        ProfileSpec {
            bay_width,
            extra_courses,
            roofs,
            stacks,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Layer {
    pub enabled: bool,
    #[serde(default)]
    pub count: Option<usize>,
    #[serde(default)]
    pub beside: bool,
    pub seed: u32,
    pub amount: i32,
}

#[derive(Serialize, Deserialize)]
pub struct Zone {
    pub height: i32,
    pub roof: Roof,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Portal {
    pub at: Option<Site>,
    pub kind: String,
    pub width: i32,
    pub height: i32,
    pub sill: i32,
    pub sealed: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Plan {
    pub cells: Vec<(i32, i32, usize)>,
    pub excluded: BTreeSet<Site>,
    pub zones: BTreeMap<usize, Zone>,
    pub profile: Profile,
    pub clearance: i32,
    pub allowance: i32,
    pub expand: bool,
    pub layers: BTreeMap<String, Layer>,
    pub windows: i32,
    pub columns: bool,
    pub ports: Vec<Portal>,
    pub complexity: u8,
    pub palette: BTreeMap<String, String>,
    pub edits: Vec<crate::Block>,
    #[serde(default)]
    pub permitted: Option<BTreeSet<String>>,
    #[serde(default)]
    pub locked_blocks: BTreeMap<String, Vec<crate::Block>>,
}

impl Plan {
    pub fn layer(&self, name: &str) -> &Layer {
        &self.layers[name]
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.cells.is_empty() {
            return Err("Draw a usable interior first.".into());
        }
        if self.clearance < 2
            || self.allowance < 1
            || self.windows < 1
            || self
                .cells
                .iter()
                .any(|(x, z, _)| x.unsigned_abs() > 30_000_000 || z.unsigned_abs() > 30_000_000)
        {
            return Err("Check the clearance, allowance and world coordinates.".into());
        }
        for name in crate::LAYERS {
            if !self.layers.contains_key(name) {
                return Err(format!("Missing {name} settings"));
            }
        }
        if self
            .locked_blocks
            .keys()
            .any(|name| !crate::LAYERS.contains(&name.as_str()))
        {
            return Err("The saved design contains an unknown locked layer.".into());
        }
        if self.clearance > 384
            || self.zones.values().any(|z| z.height > 384)
            || self.layers.values().any(|l| l.amount.unsigned_abs() > 384)
        {
            return Err("Height or layer setting exceeds the Overworld build range.".into());
        }
        if self
            .ports
            .iter()
            .any(|p| p.width < 1 || p.height < 1 || p.sill < 0 || p.height > 384 || p.sill > 384)
        {
            return Err("Invalid connection dimensions.".into());
        }
        Ok(())
    }
}
