use facbuilder::layout::design;
use facbuilder::plan::{Layer, Plan, Profile, Roof, Zone};
use std::collections::{BTreeMap, BTreeSet};

fn workshop() -> Plan {
    let mut cells = Vec::new();
    for x in -8..10 {
        let depth = if x < 0 { 13 } else { 9 };
        for z in 0..depth {
            cells.push((x, z, 0));
        }
    }

    let layers = facbuilder::LAYERS.map(|name| {
        let layer = Layer {
            frozen_seed: None,
            enabled: true,
            count: None,
            beside: false,
            seed: 0,
            amount: 0,
        };
        (name.to_owned(), layer)
    });

    Plan {
        seed: None,
        framing: Default::default(),
        stacks: Default::default(),
        yard: Default::default(),
        cells,
        excluded: BTreeSet::new(),
        zones: BTreeMap::new(),
        profile: Profile::builtin(None).unwrap(),
        clearance: 7,
        allowance: 2,
        expand: false,
        layers: BTreeMap::from(layers),
        windows: 3,
        columns: false,
        ports: Vec::new(),
        complexity: 1,
        palette_seed: None,
        palette: BTreeMap::new(),
        permitted: None,
        locked_blocks: BTreeMap::new(),
        edits: Vec::new(),
    }
}

#[test]
fn irregular_hall_and_annex_have_contiguous_bays_outside_the_work_area() {
    let plan = workshop();
    let layout = design(&plan).unwrap();

    assert_eq!(layout.inside.len(), plan.cells.len());
    assert_eq!(layout.masses.len(), 2);
    assert_eq!(layout.masses[&1].roof, Roof::Monitor);
    assert!(layout.masses[&1].eave > layout.masses[&2].eave);

    for front in layout.fronts {
        let covered: Vec<_> = front.bays.into_iter().flatten().collect();
        assert_eq!(covered, (0..front.wall.len()).collect::<Vec<_>>());
        for position in front.wall {
            assert!(layout.skin.contains_key(&position));
            assert!(!layout.inside.contains_key(&position));
        }
    }
}

#[test]
fn impossible_clearance_is_rejected_and_exclusions_leave_open_edges() {
    let mut plan = workshop();
    plan.zones.insert(
        1,
        Zone {
            height: 6,
            roof: Roof::Flat,
        },
    );
    assert!(design(&plan).err().unwrap().contains("clearance"));

    plan.zones.clear();
    plan.excluded.insert((-9, -1));
    let corner = design(&plan).unwrap();
    assert!(!corner.skin.contains_key(&(-9, -1)));

    plan.excluded.insert((0, -1));
    let edge = design(&plan).unwrap();
    assert_eq!(edge.open_wall_cells, 1);
    assert!(!edge.skin.contains_key(&(0, -1)));

    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let result = facbuilder::generate(&plan, &catalogue).unwrap();
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.contains("wall cell"))
    );
    assert!(result.blocks.iter().all(|block| {
        let [x, _, z] = block.pos;
        !plan.excluded.contains(&(x, z))
    }));
}

#[test]
fn placement_checks_the_final_result_after_manual_edits() {
    use facbuilder::Block;
    use facbuilder::construction::{Construction, Shape};

    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    let layout = design(&plan).unwrap();
    let mut building = Construction::new(&plan, &layout, &catalogue).unwrap();

    building.place(
        "roof",
        (0, 0),
        plan.clearance,
        "roof",
        Shape::Stair {
            facing: (1, 0),
            inverted: false,
        },
    );
    let blocks = building.finish().unwrap();
    assert_eq!(blocks[0].id, default_material("roof", "stairs"));
    assert_eq!(blocks[0].properties["facing"], "east");

    plan.edits.push(Block {
        pos: [0, 2, 0],
        id: "minecraft:bricks".into(),
        properties: BTreeMap::new(),
        layer: "manual".into(),
    });
    let building = Construction::new(&plan, &layout, &catalogue).unwrap();
    assert!(building.finish().unwrap_err().contains("clearance"));

    plan.edits[0].pos = [12, 2, 0];
    let strict = Construction::new(&plan, &layout, &catalogue).unwrap();
    assert!(strict.finish().unwrap_err().contains("allowance"));

    plan.expand = true;
    let expanded = Construction::new(&plan, &layout, &catalogue).unwrap();
    assert_eq!(expanded.finish().unwrap().len(), 1);
}

#[test]
fn complete_envelope_covers_the_interior_without_entering_clearance() {
    use facbuilder::construction::Construction;

    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let plan = workshop();
    let layout = design(&plan).unwrap();
    let mut building = Construction::new(&plan, &layout, &catalogue).unwrap();
    building.masonry();
    building.roofs().unwrap();
    let blocks = building.finish().unwrap();

    let mut covered = BTreeSet::new();
    for block in &blocks {
        let [x, y, z] = block.pos;
        if layout.inside.contains_key(&(x, z)) {
            assert!(y >= plan.clearance);
            covered.insert((x, z));
        }
    }
    assert_eq!(covered.len(), plan.cells.len());
    assert!(blocks.iter().any(|block| block.id.ends_with("_stairs")));
    assert!(blocks.iter().any(|block| block.id.ends_with("_slab")));
}

#[test]
fn freight_portal_interrupts_bays_and_preserves_a_clear_approach() {
    use facbuilder::construction::Construction;
    use facbuilder::plan::Portal;

    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.layers.get_mut("openings").unwrap().amount = 100;
    plan.ports.push(Portal {
        io: None,
        at: Some((0, -1)),
        kind: "Freight".into(),
        width: 5,
        height: 5,
        sill: 0,
        sealed: false,
    });
    let layout = design(&plan).unwrap();
    let mut building = Construction::new(&plan, &layout, &catalogue).unwrap();
    building.masonry();
    let proposals = building.openings().unwrap();
    assert_eq!(proposals[0].0.at, Some((0, -1)));
    let blocks = building.finish().unwrap();

    for block in &blocks {
        let [x, y, z] = block.pos;
        assert!(!(x.abs() <= 2 && y < 5 && matches!(z, -1 | -2)));
    }
    assert!(
        blocks
            .iter()
            .any(|block| block.id == default_material("glass", "full"))
    );
    assert!(blocks.iter().any(|block| block.pos == [0, 5, -1]));
}

#[test]
fn changing_floor_seed_preserves_roofs_and_manual_placements() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.edits.push(facbuilder::Block {
        pos: [0, 1, -1],
        id: "minecraft:bricks".into(),
        layer: "manual".into(),
        properties: BTreeMap::new(),
    });

    let first = facbuilder::generate(&plan, &catalogue).unwrap();
    plan.layers.get_mut("floor").unwrap().seed += 1;
    let second = facbuilder::generate(&plan, &catalogue).unwrap();

    let materials = |design: &facbuilder::Design, layer: &str| {
        design
            .blocks
            .iter()
            .filter(|block| block.layer == layer)
            .map(|block| (block.pos, block.id.clone()))
            .collect::<Vec<_>>()
    };
    assert_ne!(materials(&first, "floor"), materials(&second, "floor"));
    assert_eq!(materials(&first, "roof"), materials(&second, "roof"));
    assert_eq!(materials(&second, "manual").len(), 1);
}

#[test]
fn edited_multipart_states_follow_neighbors_and_block_permissions() {
    use facbuilder::Block;

    let mut plan = workshop();
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    plan.edits.push(Block {
        pos: [0, 1, -1],
        id: "minecraft:iron_bars".into(),
        layer: "manual".into(),
        properties: BTreeMap::new(),
    });
    let result = facbuilder::generate(&plan, &catalogue).unwrap();
    let bars = result
        .blocks
        .iter()
        .find(|block| block.pos == [0, 1, -1])
        .unwrap();
    assert_eq!(bars.properties["east"], "true");
    assert_eq!(bars.properties["south"], "false");

    plan.permitted = Some(BTreeSet::from(["minecraft:bricks".to_owned()]));
    let rejected = facbuilder::generate(&plan, &catalogue);
    assert!(rejected.err().unwrap().contains("permitted material"));
}

#[test]
fn alternatives_change_real_geometry_without_a_three_seed_cycle() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.layers.get_mut("openings").unwrap().amount = 100;
    plan.layers.get_mut("roof").unwrap().amount = 2;

    let mut layouts = Vec::new();
    for seed in 0..24 {
        for layer in plan.layers.values_mut() {
            layer.seed = seed;
        }

        let design = facbuilder::generate(&plan, &catalogue).unwrap();
        let structure: BTreeSet<_> = design
            .blocks
            .iter()
            .filter(|block| matches!(block.layer.as_str(), "shell" | "roof" | "openings"))
            .map(|block| (block.pos, block.layer.clone()))
            .collect();
        assert!(
            !layouts.contains(&structure),
            "repeated layout at seed {seed}"
        );
        if seed >= 3 {
            let earlier = &layouts[seed as usize - 3];
            let changes = structure.symmetric_difference(earlier).count();
            assert!(
                changes > structure.len() / 10,
                "only {changes} changes at seed {seed}"
            );
        }
        layouts.push(structure);
    }

    for layer in plan.layers.values_mut() {
        layer.seed = 0;
    }
    let replay = facbuilder::generate(&plan, &catalogue).unwrap();
    let repeated = replay
        .blocks
        .into_iter()
        .filter(|block| matches!(block.layer.as_str(), "shell" | "roof" | "openings"))
        .map(|block| (block.pos, block.layer))
        .collect::<BTreeSet<_>>();
    assert_eq!(repeated, layouts[0]);
}

#[test]
fn stepped_footprint_shares_one_low_roof_across_adjacent_slivers() {
    let mut plan = workshop();
    plan.cells.clear();
    for z in 0..25 {
        for x in 0..18 + z % 3 {
            let zone = if x < 17 { 1 } else { 0 };
            plan.cells.push((x, z, zone));
        }
    }
    plan.layers.get_mut("roof").unwrap().seed = 2;
    let layout = design(&plan).unwrap();

    let stepped_edge: BTreeSet<_> = (8..25).map(|z| layout.inside[&(17 + z % 3, z)]).collect();
    assert_eq!(stepped_edge.len(), 1);
    let wing = &layout.masses[stepped_edge.first().unwrap()];
    assert_eq!(wing.roof, Roof::Flat);

    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let generated = facbuilder::generate(&plan, &catalogue).unwrap();
    let roof_at_eave: BTreeSet<_> = generated
        .blocks
        .iter()
        .filter(|block| block.layer == "roof" && block.pos[1] == wing.eave)
        .map(|block| (block.pos[0], block.pos[2]))
        .collect();
    for (&site, &zone) in &layout.inside {
        if zone == wing.id {
            assert!(roof_at_eave.contains(&site));
        }
    }
}

#[test]
fn locked_foundation_rejects_an_entrance_that_would_cut_through_it() {
    use facbuilder::plan::Portal;

    let mut plan = workshop();
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let before = facbuilder::generate(&plan, &catalogue).unwrap();
    let foundation: Vec<_> = before
        .blocks
        .into_iter()
        .filter(|block| block.layer == "foundation")
        .collect();
    plan.locked_blocks
        .insert("foundation".into(), foundation.clone());
    plan.ports.push(Portal {
        io: None,
        at: Some((0, -1)),
        kind: "Freight".into(),
        width: 5,
        height: 5,
        sill: 0,
        sealed: false,
    });

    let result = facbuilder::generate(&plan, &catalogue).err().unwrap();
    assert!(result.contains("locked foundation"));

    plan.ports.clear();
    plan.layers.get_mut("foundation").unwrap().seed += 1;
    let updated = facbuilder::generate(&plan, &catalogue).unwrap();
    let kept: Vec<_> = updated
        .blocks
        .into_iter()
        .filter(|block| block.layer == "foundation")
        .collect();
    assert_eq!(kept, foundation);
}

#[test]
fn two_detached_stacks_fit_within_the_configured_exterior_allowance() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    let details = plan.layers.get_mut("details").unwrap();
    details.count = Some(2);
    details.beside = true;
    plan.allowance = 5;

    let layout = design(&plan).unwrap();
    let result = facbuilder::generate(&plan, &catalogue).unwrap();
    assert!(result.warnings.is_empty());
    let bases: Vec<_> = result
        .blocks
        .iter()
        .filter(|block| block.layer == "details" && block.pos[1] == 0)
        .collect();
    assert_eq!(bases.len(), 18);
    for block in bases {
        let [x, _, z] = block.pos;
        assert!(!layout.inside.contains_key(&(x, z)));
        assert!(!layout.skin.contains_key(&(x, z)));
    }
}

#[test]
fn seeded_window_patterns_vary_with_a_fixed_shell() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.layers.get_mut("openings").unwrap().amount = 100;
    let signatures: BTreeSet<Vec<_>> = (0..24)
        .map(|seed| {
            plan.layers.get_mut("openings").unwrap().seed = seed;
            let result = facbuilder::generate(&plan, &catalogue).unwrap();
            result
                .blocks
                .into_iter()
                .filter(|block| {
                    block.layer == "openings" && block.id == default_material("glass", "full")
                })
                .map(|block| block.pos)
                .collect()
        })
        .collect();
    assert!(signatures.len() >= 5);
}

#[test]
fn an_unplaceable_connection_rejects_the_design() {
    use facbuilder::plan::Portal;

    let mut plan = workshop();
    plan.ports.push(Portal {
        io: None,
        at: Some((80, 80)),
        kind: "Pedestrian".into(),
        width: 2,
        height: 3,
        sill: 0,
        sealed: false,
    });
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    assert!(
        facbuilder::generate(&plan, &catalogue)
            .err()
            .unwrap()
            .contains("Pedestrian opening")
    );
}

#[test]
fn tight_chimney_placements_fall_back_and_switch_back_to_the_roof() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.layers.get_mut("details").unwrap().count = Some(1);
    plan.layers.get_mut("details").unwrap().beside = true;

    let outside = facbuilder::generate(&plan, &catalogue).unwrap();
    assert!(outside.warnings.is_empty());
    assert_eq!(
        outside
            .blocks
            .iter()
            .filter(|block| block.layer == "details" && block.pos[1] == 0)
            .count(),
        1
    );

    plan.layers.get_mut("details").unwrap().beside = false;
    let roof = facbuilder::generate(&plan, &catalogue).unwrap();
    assert!(roof.blocks.iter().any(|block| block.layer == "details"));
    assert!(
        roof.blocks
            .iter()
            .filter(|block| block.layer == "details")
            .all(|block| block.pos[1] >= plan.clearance)
    );
}

#[test]
fn an_explicit_chimney_request_that_cannot_fit_is_rejected() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.layers.get_mut("details").unwrap().count = Some(2);
    plan.layers.get_mut("details").unwrap().beside = true;
    plan.allowance = 1;
    let error = facbuilder::generate(&plan, &catalogue).err().unwrap();
    assert!(error.contains("Only 0 of 2 requested chimneys fit"));
}

#[test]
fn closely_spaced_chimneys_keep_every_roof_coordinate_in_the_roof_layer() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.layers.get_mut("details").unwrap().enabled = false;
    let without = facbuilder::generate(&plan, &catalogue).unwrap();
    let details = plan.layers.get_mut("details").unwrap();
    details.enabled = true;
    details.count = Some(4);
    let with = facbuilder::generate(&plan, &catalogue).unwrap();

    let roof_coordinates = |design: &facbuilder::Design| {
        design
            .blocks
            .iter()
            .filter(|block| block.layer == "roof")
            .map(|block| block.pos)
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(roof_coordinates(&with), roof_coordinates(&without));
}

fn default_material(role: &str, shape: &str) -> String {
    static INDEX: std::sync::LazyLock<serde_json::Value> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("../public/catalogue.json")).unwrap()
    });
    let name = INDEX["roles"][role][0].as_str().unwrap();
    INDEX["families"][name][shape].as_str().unwrap().to_owned()
}

#[test]
fn versioned_profiles_survive_serialization_and_reject_unsafe_roles() {
    let mut plan = workshop();
    plan.profile = serde_json::from_str(r#""Railway""#).unwrap();
    plan.profile.name = "Exchange".into();
    plan.profile.spec.bay_width = 9;
    let saved = serde_json::to_string(&plan).unwrap();
    let mut restored: Plan = serde_json::from_str(&saved).unwrap();
    assert_eq!(restored.profile.spec.bay_width, 9);
    assert_eq!(restored.profile.name, "Exchange");
    restored.validate().unwrap();
    restored.profile.spec.cornice = "glass".into();
    assert!(restored.validate().is_err());
}

#[test]
fn required_rooftop_stacks_need_a_roof() {
    let mut plan = workshop();
    plan.layers.get_mut("details").unwrap().count = Some(1);
    plan.layers.get_mut("roof").unwrap().enabled = false;
    assert!(plan.validate().unwrap_err().contains("Enable the roof"));
    plan.layers.get_mut("details").unwrap().count = None;
    plan.validate().unwrap();
}

#[test]
fn refinery_stacks_share_a_line_and_have_recessed_masonry() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.cells = (0..30)
        .flat_map(|x| (0..15).map(move |z| (x, z, 1)))
        .collect();
    plan.profile = Profile::builtin(Some("Refinery")).unwrap();
    plan.layers.get_mut("details").unwrap().amount = 10;
    let design = facbuilder::generate(&plan, &catalogue).unwrap();
    let details: Vec<_> = design
        .blocks
        .iter()
        .filter(|b| b.layer == "details")
        .collect();
    let crown = details.iter().map(|b| b.pos[1]).max().unwrap();
    let caps: Vec<_> = details.iter().filter(|b| b.pos[1] == crown).collect();
    assert_eq!(caps.len(), 24);
    let rows: BTreeSet<_> = caps.iter().map(|b| b.pos[2]).collect();
    assert_eq!(rows.len(), 3);
    assert!(details.iter().any(|b| b.properties.contains_key("facing")));
}

#[test]
fn frame_grid_minimizes_bearings_and_respects_clearance() {
    use facbuilder::plan::Truss;
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.cells = (0..18)
        .flat_map(|x| (0..11).map(move |z| (x, z, 1)))
        .collect();
    plan.zones.insert(
        1,
        Zone {
            height: 14,
            roof: Roof::Flat,
        },
    );
    plan.framing.spacing = 6;
    plan.framing.span = 5;
    plan.framing.depth = 4;
    plan.framing.style = Truss::Warren;
    plan.layers.get_mut("supports").unwrap().amount = 4;
    let error = facbuilder::generate(&plan, &catalogue).err().unwrap();
    assert!(error.contains("Allow columns"), "{error}");
    plan.columns = true;
    let design = facbuilder::generate(&plan, &catalogue).unwrap();
    let posts: BTreeSet<_> = design
        .blocks
        .iter()
        .filter(|b| b.layer == "supports" && b.pos[1] == 0)
        .map(|b| (b.pos[0], b.pos[2]))
        .collect();
    assert_eq!(posts.len(), 6);
    assert_eq!(posts.iter().map(|p| p.1).collect::<BTreeSet<_>>().len(), 2);
    for b in &design.blocks {
        if b.layer == "supports" && b.pos[1] < plan.clearance {
            assert!(posts.contains(&(b.pos[0], b.pos[2])));
        }
    }
    plan.framing.spread_footings = true;
    let spread = facbuilder::generate(&plan, &catalogue).unwrap();
    let pads: BTreeSet<_> = spread
        .blocks
        .iter()
        .filter(|b| b.layer == "supports" && b.pos[1] == 0)
        .map(|b| (b.pos[0], b.pos[2]))
        .collect();
    assert_eq!(pads.len(), posts.len() * 9);
    for &(x, z) in &pads {
        assert!(spread.zones.contains(&(x, z, 1)));
    }
    plan.framing.spread_footings = false;
    plan.framing.style = Truss::Pratt;
    let pratt = facbuilder::generate(&plan, &catalogue).unwrap();
    assert_ne!(pratt.blocks, design.blocks);
    plan.framing.depth = 8;
    assert!(
        facbuilder::generate(&plan, &catalogue)
            .err()
            .unwrap()
            .contains("Raise the eaves")
    );
}

#[test]
fn detached_stacks_use_painted_exterior_and_never_enclosed_courtyards() {
    use facbuilder::plan::Shaft;
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.layers.get_mut("supports").unwrap().enabled = false;
    plan.cells = (0..20)
        .flat_map(|x| {
            (0..20)
                .filter(move |z| !(4..16).contains(&x) || !(4..16).contains(z))
                .map(move |z| (x, z, 1))
        })
        .collect();
    let details = plan.layers.get_mut("details").unwrap();
    details.beside = true;
    details.count = Some(1);
    plan.stacks.size = Shaft::Wide;
    plan.allowance = 1;
    plan.yard = (6..12).flat_map(|x| (6..12).map(move |z| (x, z))).collect();
    assert!(facbuilder::generate(&plan, &catalogue).is_err());
    plan.yard
        .extend((25..28).flat_map(|x| (6..9).map(move |z| (x, z))));
    let design = facbuilder::generate(&plan, &catalogue).unwrap();
    let stacks: Vec<_> = design
        .blocks
        .iter()
        .filter(|b| b.layer == "details")
        .collect();
    assert_eq!(stacks.iter().filter(|b| b.pos[1] == 0).count(), 9);
    assert!(
        stacks
            .iter()
            .all(|b| (25..28).contains(&b.pos[0]) && (6..9).contains(&b.pos[2]))
    );
    plan.excluded.insert((25, 6));
    assert!(facbuilder::generate(&plan, &catalogue).is_err());
}

#[test]
fn freight_door_headers_vary_without_moving_the_opening() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.cells = (0..36)
        .flat_map(|x| (0..14).map(move |z| (x, z, 1)))
        .collect();
    plan.ports.push(facbuilder::plan::Portal {
        io: None,
        at: Some((16, -1)),
        kind: "Freight".into(),
        width: 5,
        height: 4,
        sill: 0,
        sealed: false,
    });
    let headers: BTreeSet<_> = (0..16)
        .map(|seed| {
            plan.layers.get_mut("openings").unwrap().seed = seed;
            let result = facbuilder::generate(&plan, &catalogue).unwrap();
            assert_eq!(result.ports[0].at, Some((16, -1)));
            result
                .blocks
                .into_iter()
                .find(|block| block.pos == [16, 4, -1])
                .unwrap()
                .id
        })
        .collect();
    assert_eq!(headers.len(), 3);
}

#[test]
fn stack_lips_are_complete_or_flush_in_tight_yards() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    let details = plan.layers.get_mut("details").unwrap();
    details.beside = true;
    details.count = Some(1);
    plan.stacks.size = facbuilder::plan::Shaft::Wide;
    for (depth, slabs) in [(4, 0), (5, 12)] {
        plan.yard = (20..25)
            .flat_map(|x| (0..depth).map(move |z| (x, z)))
            .collect();
        let design = facbuilder::generate(&plan, &catalogue).unwrap();
        assert_eq!(
            design
                .blocks
                .iter()
                .filter(|b| b.layer == "details"
                    && b.properties.get("type").is_some_and(|t| t == "top"))
                .count(),
            slabs
        );
    }
}

#[test]
fn permitted_colors_vary_without_changing_positions_or_pinned_roles() {
    let catalogue: facbuilder::construction::Catalogue =
        serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.layers.get_mut("openings").unwrap().amount = 100;
    plan.permitted = Some(
        catalogue
            .families
            .keys()
            .filter(|id| !id.contains("sandstone") && !catalogue.optional.contains(*id))
            .cloned()
            .collect(),
    );
    let fixed = catalogue.roles["wood"][0].clone();
    plan.palette.insert("wood".into(), fixed.clone());
    let mut positions = BTreeSet::new();
    let mut walls = BTreeSet::new();
    for seed in 0..8 {
        plan.palette_seed = Some(seed);
        let design = facbuilder::generate(&plan, &catalogue).unwrap();
        assert_eq!(design.palette["wood"], fixed);
        walls.insert(design.palette["brick"].clone());
        assert!(design.blocks.iter().all(|b| !b.id.contains("sandstone")));
        positions.insert(design.blocks.iter().map(|b| b.pos).collect::<BTreeSet<_>>());
    }
    assert_eq!(positions.len(), 1);
    assert!(walls.len() >= 4);
}

#[test]
fn global_seed_replays_palette_geometry_and_locked_streams() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.layers.get_mut("openings").unwrap().amount = 100;
    plan.layers.get_mut("floor").unwrap().frozen_seed = Some(13);
    let floor = plan.layer("floor").seed;
    plan.seed = Some(41);
    let first = facbuilder::generate(&plan, &catalogue).unwrap();
    let streams: BTreeSet<_> = facbuilder::LAYERS
        .map(|key| plan.layer(key).seed)
        .into_iter()
        .collect();
    assert_eq!(streams.len(), facbuilder::LAYERS.len());
    plan.seed = Some(42);
    let second = facbuilder::generate(&plan, &catalogue).unwrap();
    assert_ne!(first.palette["brick"], second.palette["brick"]);
    assert_ne!(
        first.blocks.iter().map(|b| b.pos).collect::<Vec<_>>(),
        second.blocks.iter().map(|b| b.pos).collect::<Vec<_>>()
    );
    assert_eq!(plan.layer("floor").seed, floor);
    plan.seed = Some(41);
    let saved = serde_json::to_vec(&plan).unwrap();
    let replay =
        facbuilder::generate(&serde_json::from_slice(&saved).unwrap(), &catalogue).unwrap();
    assert_eq!(first.blocks, replay.blocks);
    assert_eq!(first.palette, replay.palette);
}

#[test]
fn automatic_columns_reach_a_hundred_block_roof_and_tighten_with_height() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.cells = (0..21)
        .flat_map(|x| (0..15).map(move |z| (x, z, 1)))
        .collect();
    plan.columns = true;
    plan.framing.style = facbuilder::plan::Truss::Warren;
    let mut counts = Vec::new();
    for height in [14, 100] {
        plan.zones.insert(
            1,
            Zone {
                height,
                roof: Roof::Flat,
            },
        );
        let design = facbuilder::generate(&plan, &catalogue).unwrap();
        let frame: BTreeSet<_> = design
            .blocks
            .iter()
            .filter(|b| b.layer == "supports")
            .map(|b| b.pos)
            .collect();
        let posts: Vec<_> = frame.iter().filter(|p| p[1] == 0).collect();
        assert!(!posts.is_empty());
        for &&[x, _, z] in &posts {
            for y in 0..height {
                assert!(frame.contains(&[x, y, z]), "Missing column at {x},{y},{z}");
            }
        }
        counts.push(posts.len());
    }
    assert!(counts[1] > counts[0]);
    plan.columns = false;
    let clear = facbuilder::generate(&plan, &catalogue).unwrap();
    assert!(
        !clear
            .blocks
            .iter()
            .any(|b| b.layer == "supports" && b.pos[1] < plan.clearance)
    );
}

#[test]
fn shared_wall_door_clears_both_rooms_and_height_changes_keep_clean_edges() {
    use facbuilder::plan::Portal;
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.cells = (0..21)
        .filter(|&x| x != 10)
        .flat_map(|x| (0..12).map(move |z| (x, z, if x < 10 { 1 } else { 2 })))
        .collect();
    plan.zones.insert(
        1,
        Zone {
            height: 18,
            roof: Roof::Flat,
        },
    );
    plan.zones.insert(
        2,
        Zone {
            height: 10,
            roof: Roof::Flat,
        },
    );
    plan.ports.push(Portal {
        at: Some((10, 6)),
        width: 2,
        height: 3,
        sill: 0,
        kind: "Pedestrian".into(),
        sealed: false,
        io: None,
    });
    let result = facbuilder::generate(&plan, &catalogue).unwrap();
    assert_eq!(result.apertures[0].len(), 2);
    for &(_, z) in &result.apertures[0] {
        assert!(
            !result.blocks.iter().any(|b| (9..=11).contains(&b.pos[0])
                && b.pos[2] == z
                && (0..3).contains(&b.pos[1]))
        );
    }
    plan.ports.clear();
    plan.cells.extend((0..12).map(|z| (10, z, 2)));
    let layout = design(&plan).unwrap();
    assert_eq!(layout.skin[&(9, -1)], 1);
    assert_eq!(layout.skin[&(10, -1)], 2);
}

#[test]
fn floor_and_joint_choices_are_independent_of_wall_and_wood_choices() {
    let catalogue = serde_json::from_str(include_str!("../public/catalogue.json")).unwrap();
    let mut plan = workshop();
    plan.seed = Some(17);
    plan.layers.get_mut("floor").unwrap().amount = 4;
    plan.palette
        .insert("floor".into(), "minecraft:stone_bricks".into());
    plan.palette
        .insert("joints".into(), "minecraft:bricks".into());
    let result = facbuilder::generate(&plan, &catalogue).unwrap();
    let ids: BTreeSet<_> = result
        .blocks
        .iter()
        .filter(|b| b.layer == "floor")
        .map(|b| b.id.as_str())
        .collect();
    assert_eq!(
        ids,
        BTreeSet::from(["minecraft:stone_bricks", "minecraft:bricks"])
    );
}
