use base64::{Engine, engine::general_purpose::STANDARD};
use facbuilder::{Block, export};
use fastnbt::Value;
use flate2::read::GzDecoder;
use std::collections::BTreeMap;

#[test]
fn sparse_structure_preserves_offsets_and_distinct_states() {
    let blocks = ["north", "south", "north"].map(|facing| Block {
        pos: [-3, 1, 7],
        layer: "roof".to_owned(),
        id: "minecraft:brick_stairs".to_owned(),
        properties: BTreeMap::from([("facing".to_owned(), facing.to_owned())]),
    });
    let mut placements = blocks;
    placements[1].pos = [5, 3, -2];
    placements[2].pos = [6, 3, -2];

    let compressed = STANDARD
        .decode(export::encode(&placements).unwrap())
        .unwrap();
    let structure: BTreeMap<String, Value> =
        fastnbt::from_reader(GzDecoder::new(compressed.as_slice())).unwrap();

    assert_eq!(structure["DataVersion"], Value::Int(3955));
    assert_eq!(
        structure["size"],
        Value::List(vec![Value::Int(10), Value::Int(3), Value::Int(10)])
    );
    assert!(matches!(&structure["palette"], Value::List(states) if states.len() == 2));
    assert!(matches!(&structure["blocks"], Value::List(entries) if entries.len() == 3));
}

#[test]
fn empty_export_has_a_specific_failure() {
    assert!(matches!(
        export::encode(&[]),
        Err(export::ExportError::Empty)
    ));
}
