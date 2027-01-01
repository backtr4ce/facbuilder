pub mod construction;
pub mod envelope;
pub mod export;
mod framing;
pub mod layout;
mod openings;
pub mod plan;
mod structure;
mod variation;
mod yard;

mod footprint;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const LAYERS: [&str; 8] = [
    "shell",
    "roof",
    "openings",
    "foundation",
    "supports",
    "floor",
    "partitions",
    "details",
];
pub type Position = [i32; 3];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub pos: Position,
    pub id: String,
    #[serde(default)]
    pub properties: BTreeMap<String, String>,
    pub layer: String,
}

#[derive(Serialize, Deserialize)]
pub struct Design {
    #[serde(default)]
    pub palette: BTreeMap<String, String>,
    pub blocks: Vec<Block>,
    pub zones: Vec<(i32, i32, usize)>,
    pub ports: Vec<plan::Portal>,
    pub apertures: Vec<Vec<plan::Site>>,
    pub walls: Vec<openings::WallRun>,
    pub warnings: Vec<String>,
    pub nbt: Option<String>,
}

pub fn generate(plan: &plan::Plan, catalogue: &construction::Catalogue) -> Result<Design, String> {
    let layout = layout::design(plan)?;
    let mut construction = construction::Construction::new(plan, &layout, catalogue)?;

    if layout.open_wall_cells > 0 && plan.layer("shell").enabled {
        construction.warnings.push(format!(
            "Exclusions leave {} wall cell(s) open.",
            layout.open_wall_cells
        ));
    }

    construction.masonry();
    construction.interior();
    construction.frames()?;
    construction.roofs()?;
    let (ports, apertures) = construction.openings()?.into_iter().unzip();
    let walls = openings::walls(&layout);
    construction.stacks()?;
    construction.restore_locked_layers()?;
    let skipped_edits = plan
        .edits
        .iter()
        .filter(|block| {
            let [x, _, z] = block.pos;
            !block.id.is_empty() && plan.excluded.contains(&(x, z))
        })
        .count();
    if skipped_edits > 0 {
        construction.warnings.push(format!(
            "Exclusions hide {skipped_edits} manual block edit(s)."
        ));
    }
    let warnings = std::mem::take(&mut construction.warnings);
    let palette = construction.resolved_palette();
    let blocks = construction.finish()?;
    let zones = layout
        .inside
        .into_iter()
        .map(|((x, z), zone)| (x, z, zone))
        .collect();

    Ok(Design {
        palette,
        blocks,
        zones,
        ports,
        apertures,
        walls,
        warnings,
        nbt: None,
    })
}
