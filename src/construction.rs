//! Resolve architectural components into a single, validated block per coordinate.

use crate::layout::Layout;
use crate::plan::{Plan, Site};
use crate::{Block, Position};
use rayon::prelude::*;
use rstar::{AABB, RTree};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct Catalogue {
    #[serde(default)]
    pub optional: BTreeSet<String>,
    pub roles: BTreeMap<String, Vec<String>>,
    pub families: BTreeMap<String, BTreeMap<String, String>>,
    blocks: BTreeMap<String, Item>,
}

const MIN_TRIM_CONTRAST: f32 = 0.16;
const MAX_DARK_MATERIAL_LIGHTNESS: f32 = 0.54;
const SHADE_LIGHTNESS: std::ops::RangeInclusive<f32> = 0.015..=0.14;
const SHADE_TARGET: f32 = 0.07;
const MAX_CHROMA_SHIFT: f32 = 0.055;

impl Catalogue {
    pub fn choices(&self) -> BTreeMap<String, Vec<String>> {
        let mut roles = self.roles.clone();
        let floor: BTreeSet<_> = ["base", "wood", "brick"]
            .into_iter()
            .flat_map(|key| self.roles[key].iter().cloned())
            .collect();
        for role in ["floor", "joints"] {
            roles.insert(role.into(), floor.iter().cloned().collect());
        }
        for (role, key) in [
            ("shadow", "brick"),
            ("highlight", "brick"),
            ("frames", "trim"),
            ("slabs", "trim"),
            ("stairs", "trim"),
            ("caps", "trim"),
        ] {
            roles.insert(role.into(), self.roles[key].clone());
        }
        roles
    }

    fn enabled(&self, plan: &Plan, name: &str) -> bool {
        plan.permitted.as_ref().map_or_else(
            || !self.optional.contains(name),
            |names| names.contains(name),
        )
    }

    fn resolve(&self, plan: &Plan) -> Result<BTreeMap<String, &BTreeMap<String, String>>, String> {
        let mut palette = BTreeMap::new();
        // Resolve masonry first so the trim can contrast with its actual lightness.
        for role in std::iter::once("brick").chain(
            self.roles
                .keys()
                .map(String::as_str)
                .filter(|r| *r != "brick"),
        ) {
            let options: Vec<_> = self.roles[role]
                .iter()
                .filter(|id| self.enabled(plan, id))
                .collect();
            let Some(&first) = options.first() else {
                return Err(format!(
                    "No permitted material for {role}. Enable a compatible family."
                ));
            };
            let selected = if let Some(id) = plan.palette.get(role) {
                if !options.contains(&id) {
                    return Err(format!("{id} is not a permitted material for {role}"));
                }
                id
            } else if let Some(seed) = plan.palette_seed.or(plan.seed) {
                let mut pool = options.clone();
                match role {
                    "brick" => {
                        pool.retain(|id| !id.contains("cracked") && !id.contains("chiseled"))
                    }
                    "trim" => {
                        let wall: &BTreeMap<String, String> = palette["brick"];
                        let light = self.blocks[&wall["full"]].oklab[0];
                        let chroma = |id: &String| {
                            let [_, a, b] = self.blocks[id].oklab;
                            a.hypot(b)
                        };
                        pool.sort_by(|a, b| chroma(a).total_cmp(&chroma(b)));
                        pool.retain(|id| {
                            (self.blocks[*id].oklab[0] - light).abs() >= MIN_TRIM_CONTRAST
                        });
                    }
                    "roof" => {
                        pool.retain(|id| self.blocks[*id].oklab[0] <= MAX_DARK_MATERIAL_LIGHTNESS)
                    }
                    "base" | "iron" if plan.seed.is_some() => {
                        pool.retain(|id| {
                            self.blocks[*id].oklab[0] <= MAX_DARK_MATERIAL_LIGHTNESS
                                && !id.contains("cracked")
                        });
                    }
                    "wood" => (),
                    _ => pool.truncate(1),
                }
                if pool.is_empty() {
                    pool = options;
                }
                if plan.seed.is_some() && role == "brick" {
                    // Start with the profile default, then alternate darker and
                    // lighter masonry rather than stepping through near-duplicates.
                    let mut index = seed as usize % pool.len();
                    if index > 0 {
                        pool[1..].sort_by(|a, b| {
                            self.blocks[*a].oklab[0].total_cmp(&self.blocks[*b].oklab[0])
                        });
                        index = if index.is_multiple_of(2) {
                            pool.len() - index / 2
                        } else {
                            index.div_ceil(2)
                        };
                    }
                    pool[index]
                } else {
                    pool[seed as usize % pool.len()]
                }
            } else {
                first
            };
            palette.insert(role.to_owned(), &self.families[selected]);
        }
        let choices = self.choices();
        for (role, id) in &plan.palette {
            if !choices.get(role).is_some_and(|ids| ids.contains(id)) || !self.enabled(plan, id) {
                return Err(format!("Invalid material {id} for {role}"));
            }
            palette.insert(role.clone(), &self.families[id]);
        }
        for (role, default) in [("floor", "wood"), ("joints", "base")] {
            if palette.contains_key(role) {
                continue;
            }
            let selected = if let Some(seed) = plan.palette_seed.or(plan.seed) {
                let pool: Vec<_> = choices[role]
                    .iter()
                    .filter(|id| {
                        self.enabled(plan, id)
                            && !id.contains("cracked")
                            && !id.contains("chiseled")
                            && (role != "joints" || **id != palette["floor"]["full"])
                    })
                    .collect();
                if pool.is_empty() {
                    palette[default]
                } else {
                    let index = if role == "floor" {
                        seed as usize
                    } else {
                        (seed as usize).wrapping_add(pool.len() / 2)
                    };
                    &self.families[pool[index % pool.len()]]
                }
            } else {
                palette[default]
            };
            palette.insert(role.into(), selected);
        }
        Ok(palette)
    }
}

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    oklab: [f32; 3],
    shape: String,
    state: BlockState,
}

#[derive(Deserialize)]
struct BlockState {
    #[serde(default)]
    variants: BTreeMap<String, serde_json::Value>,
}

impl Item {
    fn validate_state(&self, block: &Block) -> Result<(), String> {
        if block.id == "minecraft:iron_bars" {
            // Resolved after all edits, from the four actual neighbors.
            return Ok(());
        }

        let mut properties = block.properties.clone();
        if self.shape != "full" {
            if properties.remove("waterlogged").as_deref() != Some("false") {
                return Err(format!("{} requires a dry state", block.id));
            }
            if properties.get("type").is_some_and(|kind| kind == "double") {
                return Err("Double slabs require two items".into());
            }
        }

        let key = properties
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join(",");
        if !self.state.variants.contains_key(&key) {
            return Err(format!(
                "Unsupported state for {} at {:?}",
                block.id, block.pos
            ));
        }
        Ok(())
    }
}

pub struct Construction<'a> {
    pub plan: &'a Plan,
    pub layout: &'a Layout,
    pub warnings: Vec<String>,
    catalogue: &'a Catalogue,
    palette: BTreeMap<String, &'a BTreeMap<String, String>>,
    permitted: BTreeSet<&'a str>,
    footprint: RTree<[i64; 2]>,
    blocks: BTreeMap<Position, Block>,
    pub(crate) io_passages: BTreeMap<Position, String>,
    pub(crate) clear_approaches: BTreeSet<Position>,
}

#[derive(Clone, Copy)]
pub enum Shape {
    Full,
    Slab { upper: bool },
    Stair { facing: Site, inverted: bool },
}

impl Shape {
    fn variant(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Slab { .. } => "slab",
            Self::Stair { .. } => "stairs",
        }
    }

    fn properties(self) -> BTreeMap<String, String> {
        let mut properties = BTreeMap::new();
        if matches!(self, Self::Full) {
            return properties;
        }

        properties.insert("waterlogged".into(), "false".into());
        match self {
            Self::Slab { upper } => {
                let half = if upper { "top" } else { "bottom" };
                properties.insert("type".into(), half.into());
            }
            Self::Stair { facing, inverted } => {
                let direction = match facing {
                    (1, 0) => "east",
                    (-1, 0) => "west",
                    (0, 1) => "south",
                    (0, -1) => "north",
                    _ => unreachable!("stairs must face a cardinal direction"),
                };
                let half = if inverted { "top" } else { "bottom" };
                properties.insert("half".into(), half.into());
                properties.insert("facing".into(), direction.into());
                properties.insert("shape".into(), "straight".into());
            }
            Self::Full => unreachable!(),
        }
        properties
    }
}

impl<'a> Construction<'a> {
    pub fn new(
        plan: &'a Plan,
        layout: &'a Layout,
        catalogue: &'a Catalogue,
    ) -> Result<Self, String> {
        let palette = catalogue.resolve(plan)?;
        let permitted = catalogue
            .families
            .iter()
            .filter(|(name, _)| catalogue.enabled(plan, name))
            .flat_map(|(_, shapes)| shapes.values().map(String::as_str))
            .collect();

        let points = layout
            .inside
            .keys()
            .map(|&(x, z)| [i64::from(x), i64::from(z)])
            .collect();

        Ok(Self {
            plan,
            layout,
            warnings: Vec::new(),
            catalogue,
            palette,
            permitted,
            footprint: RTree::bulk_load(points),
            blocks: BTreeMap::new(),
            io_passages: BTreeMap::new(),
            clear_approaches: BTreeSet::new(),
        })
    }

    pub(crate) fn resolved_palette(&self) -> BTreeMap<String, String> {
        self.palette
            .iter()
            .map(|(role, family)| (role.clone(), family["full"].clone()))
            .collect()
    }

    fn permitted(&self, site: Site) -> bool {
        if self.plan.excluded.contains(&site) {
            return false;
        }
        let [x, z] = [i64::from(site.0), i64::from(site.1)];
        let margin = i64::from(self.plan.allowance) + i64::from(self.plan.expand);
        let neighborhood = AABB::from_corners([x - margin, z - margin], [x + margin, z + margin]);

        self.footprint
            .locate_in_envelope(neighborhood)
            .next()
            .is_some()
    }

    pub(crate) fn occupied_sites(&self) -> BTreeSet<Site> {
        self.blocks
            .keys()
            .chain(&self.clear_approaches)
            .map(|&[x, _, z]| (x, z))
            .collect()
    }

    pub(crate) fn can_project(&self, site: Site, level: i32) -> bool {
        let position = [site.0, level, site.1];
        (if self.plan.layer("details").beside {
            self.layout.yard.contains(&site)
        } else {
            self.permitted(site)
        }) && !self.blocks.contains_key(&position)
            && !self.clear_approaches.contains(&position)
    }

    pub fn exterior(&self, site: Site) -> bool {
        !self.layout.inside.contains_key(&site)
            && !self.layout.skin.contains_key(&site)
            && self.permitted(site)
    }

    pub fn place(&mut self, layer: &str, site: Site, height: i32, role: &str, shape: Shape) {
        if !self.plan.layer(layer).enabled {
            return;
        }
        let pos = [site.0, height, site.1];
        let role = match (layer, role, shape) {
            ("details", "trim", Shape::Slab { .. }) if self.palette.contains_key("caps") => "caps",
            ("openings", "trim", _) if self.palette.contains_key("frames") => "frames",
            (_, "trim", Shape::Slab { .. }) if self.palette.contains_key("slabs") => "slabs",
            (_, "trim", Shape::Stair { .. }) if self.palette.contains_key("stairs") => "stairs",
            _ => role,
        };
        let block = Block {
            pos,
            id: self.palette[role][shape.variant()].clone(),
            properties: shape.properties(),
            layer: layer.to_owned(),
        };
        self.blocks.insert(pos, block);
    }

    /// Limit shading to nearby masonry tones with similar chroma.
    pub(crate) fn brick_shades(&self) -> [String; 2] {
        let primary = &self.palette["brick"]["full"];
        let [light, a, b] = self.catalogue.blocks[primary].oklab;
        [false, true].map(|lighter| {
            if let Some(family) = self
                .palette
                .get(if lighter { "highlight" } else { "shadow" })
            {
                return family["full"].clone();
            }
            self.catalogue.roles["brick"]
                .iter()
                .filter(|name| self.permitted.contains(name.as_str()))
                .filter_map(|name| {
                    let [tone, x, y] = self.catalogue.blocks[name].oklab;
                    let delta = tone - light;
                    let chroma = (x - a).hypot(y - b);
                    (lighter == (delta > 0.)
                        && SHADE_LIGHTNESS.contains(&delta.abs())
                        && chroma < MAX_CHROMA_SHIFT)
                        .then_some(((delta.abs() - SHADE_TARGET).abs() + chroma, name))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map_or(primary, |(_, name)| name)
                .clone()
        })
    }

    pub(crate) fn masonry_course(&mut self, site: Site, height: i32, accent: Option<&String>) {
        self.place("shell", site, height, "brick", Shape::Full);
        if let Some(id) = accent
            && let Some(block) = self.blocks.get_mut(&[site.0, height, site.1])
        {
            id.clone_into(&mut block.id);
        }
    }

    pub fn remove(&mut self, site: Site, height: i32) {
        self.blocks.remove(&[site.0, height, site.1]);
    }

    fn check_block(&self, block: &Block) -> Result<(), String> {
        let [x, y, z] = block.pos;
        let site = (x, z);
        let detached = block.layer == "details" && self.plan.layer("details").beside;
        let allowed = if detached {
            self.layout.yard.contains(&site)
        } else {
            self.permitted(site)
        };
        if !allowed {
            return Err(format!("Outside allowance or in exclusion at {x}, {z}"));
        }

        let column = self.plan.columns && block.layer == "supports";
        if self.layout.inside.contains_key(&site)
            && (0..self.plan.clearance).contains(&y)
            && !column
        {
            return Err(format!(
                "{} obstructs clearance at {x}, {y}, {z}",
                block.layer
            ));
        }

        let item = self
            .catalogue
            .blocks
            .get(&block.id)
            .ok_or_else(|| format!("Unverified material {}", block.id))?;
        if !self.permitted.contains(block.id.as_str()) {
            return Err(format!(
                "{} is outside the permitted material list",
                block.id
            ));
        }
        item.validate_state(block)
    }

    fn connect_bars(&mut self) {
        let mut connections = Vec::new();
        for (&[x, y, z], block) in &self.blocks {
            if block.id != "minecraft:iron_bars" {
                continue;
            }

            let mut properties = BTreeMap::from([("waterlogged".into(), "false".into())]);
            for (side, (dx, dz)) in ["north", "east", "south", "west"]
                .into_iter()
                .zip(crate::plan::DIRECTIONS)
            {
                let neighbor = self
                    .blocks
                    .get(&[x.saturating_add(dx), y, z.saturating_add(dz)]);
                let connects = neighbor
                    .and_then(|other| self.catalogue.blocks.get(&other.id))
                    .is_some_and(|item| item.shape == "full");
                properties.insert(side.to_owned(), connects.to_string());
            }
            connections.push((block.pos, properties));
        }
        for (position, properties) in connections {
            if let Some(block) = self.blocks.get_mut(&position) {
                block.properties = properties;
            }
        }
    }

    pub(crate) fn restore_locked_layers(&mut self) -> Result<(), String> {
        let locked = &self.plan.locked_blocks;
        self.blocks
            .retain(|_, block| !locked.contains_key(&block.layer));

        for (layer, snapshot) in locked {
            let mut affected = BTreeSet::new();
            let mut excluded = 0;
            for block in snapshot {
                if block.layer != *layer {
                    return Err(format!("Invalid block ownership in locked layer {layer}"));
                }

                let [x, _, z] = block.pos;
                if self.plan.excluded.contains(&(x, z)) {
                    excluded += 1;
                    continue;
                }

                if self.clear_approaches.contains(&block.pos) {
                    return Err(format!(
                        "The locked {layer} obstructs an entrance at {:?}. Move the entrance or unlock the layer.",
                        block.pos
                    ));
                }

                if let Some(existing) = self.blocks.insert(block.pos, block.clone()) {
                    if locked.contains_key(&existing.layer) {
                        return Err(format!("Locked layers overlap at {:?}", block.pos));
                    }
                    affected.insert(existing.layer);
                }
            }
            if excluded > 0 {
                self.warnings.push(format!(
                    "Exclusions hide {excluded} locked {layer} block(s)."
                ));
            }
            if !affected.is_empty() {
                self.warnings.push(format!(
                    "Locked {layer} takes precedence over {} at shared positions.",
                    affected.into_iter().collect::<Vec<_>>().join(", ")
                ));
            }
        }
        Ok(())
    }

    pub fn finish(mut self) -> Result<Vec<Block>, String> {
        for edit in &self.plan.edits {
            let [x, _, z] = edit.pos;
            if self.plan.excluded.contains(&(x, z)) {
                continue;
            }
            if edit.id.is_empty() {
                self.blocks.remove(&edit.pos);
            } else {
                let mut block = edit.clone();
                block.layer = "manual".to_owned();
                self.blocks.insert(block.pos, block);
            }
        }

        for (pos, name) in &self.io_passages {
            if self.blocks.contains_key(pos) {
                return Err(format!(
                    "Connection {name} is blocked at {pos:?}. Move it or clear the obstruction."
                ));
            }
        }
        self.connect_bars();
        let mut blocks: Vec<_> = std::mem::take(&mut self.blocks).into_values().collect();
        blocks
            .par_iter()
            .try_for_each(|block| self.check_block(block))?;
        blocks.sort_unstable_by_key(|block| {
            let [x, y, z] = block.pos;
            (y, z, x)
        });

        if let (Some(bottom), Some(top)) = (blocks.first(), blocks.last())
            && i64::from(top.pos[1]) - i64::from(bottom.pos[1])
                >= i64::from(crate::plan::BUILD_HEIGHT)
        {
            return Err("Structure exceeds the 384-block Overworld build range".into());
        }
        Ok(blocks)
    }
}
