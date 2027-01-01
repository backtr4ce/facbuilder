//! Java Edition structure files for the 1.21.1 Create schematic loader.

use crate::{Block, Position};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::{Compression, write::GzEncoder};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("No blocks to export")]
    Empty,
    #[error("Structure axis exceeds NBT integer range")]
    Axis(#[from] std::num::TryFromIntError),
    #[error("Bounding volume exceeds signed 32-bit indexing")]
    Volume,
    #[error("Cannot serialize schematic: {0}")]
    Serialize(#[from] fastnbt::error::Error),
    #[error("Cannot compress schematic: {0}")]
    Compress(#[from] std::io::Error),
    #[error("{0} bytes exceeds the profile’s 256 KB schematic limit")]
    UploadLimit(usize),
}

const DATA_VERSION: i32 = 3955;
// Create's ClientSchematicLoader and ServerSchematicLoader use decimal KB.
const MAX_UPLOAD_BYTES: usize = 256_000;

#[derive(Serialize)]
struct Structure<'a> {
    #[serde(rename = "DataVersion")]
    version: i32,
    size: Position,
    entities: Vec<fastnbt::Value>,
    palette: Vec<BlockState<'a>>,
    blocks: Vec<Placement>,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "PascalCase")]
struct BlockState<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    properties: &'a BTreeMap<String, String>,
}

#[derive(Serialize)]
struct Placement {
    pos: Position,
    state: i32,
}

struct Bounds {
    origin: Position,
    size: Position,
}

impl Bounds {
    fn enclosing(blocks: &[Block]) -> Result<Self, ExportError> {
        let first = blocks.first().ok_or(ExportError::Empty)?;
        let mut origin = first.pos;
        let mut maximum = first.pos;

        for block in blocks {
            for axis in 0..3 {
                origin[axis] = origin[axis].min(block.pos[axis]);
                maximum[axis] = maximum[axis].max(block.pos[axis]);
            }
        }

        let mut size = [0; 3];
        let mut volume = 1_i32;
        for axis in 0..3 {
            let span = i64::from(maximum[axis]) - i64::from(origin[axis]) + 1;
            size[axis] = i32::try_from(span)?;
            volume = volume.checked_mul(size[axis]).ok_or(ExportError::Volume)?;
        }

        Ok(Self { origin, size })
    }

    fn relative(&self, position: Position) -> Position {
        std::array::from_fn(|axis| position[axis] - self.origin[axis])
    }
}

impl<'a> Structure<'a> {
    fn from_blocks(blocks: &'a [Block]) -> Result<Self, ExportError> {
        let bounds = Bounds::enclosing(blocks)?;
        let mut palette = Vec::new();
        let mut indices = BTreeMap::new();
        let mut placements = Vec::with_capacity(blocks.len());

        for block in blocks {
            let state = BlockState {
                name: &block.id,
                properties: &block.properties,
            };
            let index = indices.entry(state).or_insert_with(|| {
                let next = palette.len() as i32;
                palette.push(state);
                next
            });

            placements.push(Placement {
                pos: bounds.relative(block.pos),
                state: *index,
            });
        }

        Ok(Self {
            version: DATA_VERSION,
            size: bounds.size,
            entities: Vec::new(),
            palette,
            blocks: placements,
        })
    }
}

pub fn encode(blocks: &[Block]) -> Result<String, ExportError> {
    let structure = Structure::from_blocks(blocks)?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    fastnbt::to_writer(&mut encoder, &structure)?;
    let compressed = encoder.finish()?;

    if compressed.len() > MAX_UPLOAD_BYTES {
        return Err(ExportError::UploadLimit(compressed.len()));
    }

    Ok(STANDARD.encode(compressed))
}
