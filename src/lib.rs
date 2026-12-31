pub mod construction;
pub mod envelope;
pub mod export;
pub mod layout;
mod openings;
pub mod plan;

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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Block {
    pub pos: Position,
    pub id: String,
    #[serde(default)]
    pub properties: BTreeMap<String, String>,
    pub layer: String,
}
