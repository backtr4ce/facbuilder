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
            enabled: true,
            seed: 0,
            amount: 0,
        };
        (name.to_owned(), layer)
    });

    Plan {
        cells,
        excluded: BTreeSet::new(),
        zones: BTreeMap::new(),
        profile: Profile::Manufacturing,
        clearance: 7,
        allowance: 2,
        expand: false,
        layers: BTreeMap::from(layers),
        windows: 3,
        columns: false,
        ports: Vec::new(),
        complexity: 1,
        palette: BTreeMap::new(),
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
fn impossible_clearance_and_wall_exclusions_explain_the_conflict() {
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
    plan.excluded.insert((0, -1));
    assert!(design(&plan).err().unwrap().contains("exclusion"));
}
