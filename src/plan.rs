use glam::IVec2;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const BUILD_HEIGHT: i32 = 384;
pub const WORLD_LIMIT: u32 = 30_000_000;
const MAX_YARD_DISTANCE: i32 = 64;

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

#[derive(Clone, Deserialize, Serialize, Debug)]
#[serde(try_from = "ProfileInput")]
pub struct Profile {
    pub name: String,
    #[serde(flatten)]
    pub spec: ProfileSpec,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ProfileInput {
    Legacy(String),
    Snapshot {
        name: String,
        #[serde(flatten)]
        spec: ProfileSpec,
    },
}

#[derive(Clone, Deserialize, Serialize, Debug)]
pub struct ProfileSpec {
    pub version: u32,
    pub bay_width: i32,
    pub extra_courses: i32,
    pub roofs: [Roof; 4],
    pub stacks: usize,
    pub pier: String,
    pub cornice: String,
    pub timber: bool,
    pub gallery: bool,
    pub window_width: i32,
    pub entrance: Entrance,
}

#[derive(Clone, Deserialize, Serialize, Debug)]
pub struct Entrance {
    pub kind: String,
    pub width: i32,
    pub height: i32,
}

impl TryFrom<ProfileInput> for Profile {
    type Error = String;
    fn try_from(input: ProfileInput) -> Result<Self, String> {
        match input {
            ProfileInput::Legacy(name) => Self::builtin(Some(&name)),
            ProfileInput::Snapshot { name, spec } => Ok(Self { name, spec }),
        }
    }
}

impl Profile {
    pub fn builtin(name: Option<&str>) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Library {
            #[serde(rename = "defaultProfile")]
            default_profile: String,
            profiles: BTreeMap<String, Profile>,
        }
        let mut library: Library = serde_json::from_str(include_str!("../web/profiles.json"))
            .map_err(|e| e.to_string())?;
        library
            .profiles
            .remove(name.unwrap_or(&library.default_profile))
            .ok_or_else(|| "Unknown building profile".to_owned())
    }
    pub fn spec(&self) -> &ProfileSpec {
        &self.spec
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Layer {
    pub enabled: bool,
    #[serde(default)]
    pub count: Option<usize>,
    #[serde(default)]
    pub beside: bool,
    /// Local variation, or the original seed in projects predating global seeds.
    pub seed: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frozen_seed: Option<u32>,
    pub amount: i32,
}

#[derive(Serialize, Deserialize)]
pub struct Zone {
    pub height: i32,
    pub roof: Roof,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Portal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub io: Option<Connection>,
    pub at: Option<Site>,
    pub kind: String,
    pub width: i32,
    pub height: i32,
    pub sill: i32,
    pub sealed: bool,
}

#[derive(Default, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum FrameMaterial {
    #[default]
    Auto,
    Timber,
    Metal,
    Masonry,
}

#[derive(Default, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Truss {
    #[default]
    Auto,
    Beam,
    Warren,
    Pratt,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Framing {
    pub spread_footings: bool,
    pub style: Truss,
    pub material: FrameMaterial,
    /// Zero uses the profile bay width.
    pub spacing: i32,
    /// Maximum bearing distance. Zero selects automatic column spacing.
    pub span: i32,
    /// Vertical distance between chords. Zero fits the available roof space.
    pub depth: i32,
}

#[derive(Default, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Shaft {
    #[default]
    Auto,
    Compact,
    Wide,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Connection {
    pub name: String,
    pub flow: Flow,
    #[serde(default)]
    pub side: Side,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Flow {
    Input,
    Output,
}

impl Side {
    pub fn from_normal(normal: Site) -> Self {
        match normal {
            (0, -1) => Self::North,
            (1, 0) => Self::East,
            (0, 1) => Self::South,
            (-1, 0) => Self::West,
            _ => unreachable!("cardinal wall normal"),
        }
    }
}

#[derive(Default, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Side {
    #[default]
    Auto,
    North,
    East,
    South,
    West,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stacks {
    pub side: Side,
    pub size: Shaft,
    pub gap: i32,
    /// Zero inherits the old wall margin for existing projects.
    pub yard_depth: i32,
}

#[derive(Serialize, Deserialize)]
pub struct Plan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u32>,
    #[serde(default)]
    pub framing: Framing,
    #[serde(default)]
    pub stacks: Stacks,
    #[serde(default)]
    pub yard: BTreeSet<Site>,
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
    #[serde(default)]
    pub palette_seed: Option<u32>,
    pub palette: BTreeMap<String, String>,
    pub edits: Vec<crate::Block>,
    #[serde(default)]
    pub permitted: Option<BTreeSet<String>>,
    #[serde(default)]
    pub locked_blocks: BTreeMap<String, Vec<crate::Block>>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConstraintError {
    #[error("{0}")]
    Settings(&'static str),
    #[error("Invalid profile {0}. Check version, proportions, roof styles and material roles.")]
    Profile(String),
    #[error("Zone {0} eaves violate clearance")]
    Clearance(usize),
    #[error("Interior overlaps exclusion at {0}, {1}")]
    Exclusion(i32, i32),
    #[error("Two zones claim the same interior at {0}, {1}")]
    Overlap(i32, i32),
    #[error("Only 0 of {0} requested chimneys fit. {1}")]
    NoStackSite(usize, &'static str),
    #[error("Requested {0} roof chimneys but only {1} interior sites exist.")]
    StackCapacity(usize, usize),
}

impl Plan {
    pub fn preflight(&self) -> Result<(), ConstraintError> {
        let spec = self.profile.spec();
        if !(0..=BUILD_HEIGHT).contains(&self.framing.spacing)
            || !(0..=BUILD_HEIGHT).contains(&self.framing.depth)
            || !(0..=BUILD_HEIGHT).contains(&self.framing.span)
            || self.framing.span == 1
        {
            return Err(ConstraintError::Settings(
                "Frame spacing and depth must be 0–384. Use 0 or 2–384 for the clear span.",
            ));
        }
        if !(0..=MAX_YARD_DISTANCE).contains(&self.stacks.yard_depth)
            || !(0..=MAX_YARD_DISTANCE).contains(&self.stacks.gap)
            || self
                .yard
                .iter()
                .any(|&(x, z)| x.unsigned_abs() > WORLD_LIMIT || z.unsigned_abs() > WORLD_LIMIT)
        {
            return Err(ConstraintError::Settings(
                "Use a chimney gap and exterior depth of 0–64 within world coordinates.",
            ));
        }
        if self.layers.get("supports").is_some_and(|s| s.enabled)
            && self.framing.spread_footings
            && !self.columns
        {
            return Err(ConstraintError::Settings(
                "Spread footings need interior columns.",
            ));
        }
        if self.layers.get("supports").is_some_and(|s| s.enabled)
            && self.framing.style == Truss::Beam
            && self.framing.depth > 0
        {
            return Err(ConstraintError::Settings(
                "A beam has no upper chord. Set truss depth to zero or choose a truss.",
            ));
        }
        if spec.version != 1
            || self.profile.name.trim().is_empty()
            || !(2..=BUILD_HEIGHT).contains(&spec.bay_width)
            || !(0..=BUILD_HEIGHT).contains(&spec.extra_courses)
            || !(1..=BUILD_HEIGHT).contains(&spec.window_width)
            || spec.roofs.contains(&Roof::Auto)
            || !matches!(
                spec.pier.as_str(),
                "iron" | "base" | "wood" | "brick" | "trim"
            )
            || !matches!(spec.cornice.as_str(), "trim" | "wood" | "roof")
            || spec.entrance.width < 1
            || spec.entrance.height < 1
        {
            return Err(ConstraintError::Profile(self.profile.name.clone()));
        }
        let mut sites = BTreeMap::new();
        for &(x, z, id) in &self.cells {
            if self.excluded.contains(&(x, z)) {
                return Err(ConstraintError::Exclusion(x, z));
            }
            if sites.insert((x, z), id).is_some_and(|old| old != id) {
                return Err(ConstraintError::Overlap(x, z));
            }
            if id != 0
                && self
                    .zones
                    .get(&id)
                    .is_some_and(|zone| zone.height > 0 && zone.height < self.clearance)
            {
                return Err(ConstraintError::Clearance(id));
            }
        }
        if let Some(details) = self.layers.get("details")
            && details.enabled
            && let Some(count) = details.count
            && count > 0
        {
            if !details.beside {
                if self.layers.get("roof").is_some_and(|roof| !roof.enabled) {
                    return Err(ConstraintError::NoStackSite(
                        count,
                        "Enable the roof or choose detached stacks.",
                    ));
                }
                if count > sites.len() {
                    return Err(ConstraintError::StackCapacity(count, sites.len()));
                }
            } else if self.yard.is_empty()
                && self.stacks.yard_depth == 0
                && !self.expand
                && self.allowance == 1
            {
                // Every cell in this margin is interior, wall or excluded.
                return Err(ConstraintError::NoStackSite(
                    count,
                    "Detached stacks need allowance beyond the one-block wall.",
                ));
            }
        }
        Ok(())
    }

    pub fn layer(&self, name: &str) -> Layer {
        let layer = self.layers[name];
        layer.derived(name, layer.frozen_seed.or(self.seed).unwrap_or_default())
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
                .any(|(x, z, _)| x.unsigned_abs() > WORLD_LIMIT || z.unsigned_abs() > WORLD_LIMIT)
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
        if self.clearance > BUILD_HEIGHT
            || self.zones.values().any(|z| z.height > BUILD_HEIGHT)
            || self
                .layers
                .values()
                .any(|l| l.amount.unsigned_abs() > BUILD_HEIGHT as u32)
        {
            return Err("Height or layer setting exceeds the Overworld build range.".into());
        }
        if self.ports.iter().any(|p| {
            p.width < 1
                || p.height < 1
                || p.sill < 0
                || p.height > BUILD_HEIGHT
                || p.sill > BUILD_HEIGHT
        }) {
            return Err("Invalid connection dimensions.".into());
        }
        let mut names = BTreeSet::new();
        for port in &self.ports {
            if let Some(io) = &port.io {
                if io.name.trim().is_empty() || !names.insert(io.name.trim()) {
                    return Err("Each input and output needs a unique nonempty name.".into());
                }
                if port.sealed || !self.layer("openings").enabled {
                    return Err(format!(
                        "{} needs an open passage. Enable Openings and remove decorative sealing.",
                        io.name
                    ));
                }
            }
        }
        self.preflight().map_err(|error| error.to_string())
    }
}
