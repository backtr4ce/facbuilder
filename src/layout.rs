use crate::footprint::largest_rectangle;
use crate::plan::{DIRECTIONS, Plan, Roof, Site, step};
use crate::variation::Decision;
use geo::{BoundingRect, MultiPoint, Point};
use std::collections::{BTreeMap, BTreeSet};
use symbios_shape::{Interpreter, Quat, Scope, Vec3, grammar::parse_statement};

const MAIN_EAVE_EXTRA: std::ops::RangeInclusive<i32> = 0..=4;
const WING_EAVE_EXTRA: std::ops::RangeInclusive<i32> = 0..=2;
const RIDGE_WIDTH: std::ops::RangeInclusive<i32> = 2..=6;
const BAY_ADJUSTMENT: std::ops::RangeInclusive<i32> = -1..=2;

type ZoneMap = BTreeMap<Site, usize>;

const MIN_SPAN_FOR_PITCHED_ROOF: i32 = 4;

pub struct Mass {
    pub id: usize,
    pub low: Site,
    pub high: Site,
    pub eave: i32,
    pub roof: Roof,
    pub along_x: bool,
    pub pitch: i32,
    pub ridge_width: i32,
    pub reverse: bool,
}
impl Mass {
    pub fn section(&self, p: Site) -> (i32, i32, i32) {
        let (u, v, w) = if self.along_x {
            (p.1 - self.low.1, p.0 - self.low.0, self.high.1 - self.low.1)
        } else {
            (p.0 - self.low.0, p.1 - self.low.1, self.high.0 - self.low.0)
        };
        (u, v, w)
    }

    pub fn rise(&self, p: Site) -> i32 {
        let (across, _, span) = self.section(p);
        let edge = across.min(span - across).max(0);
        let across = if self.reverse { span - across } else { across };
        match self.roof {
            Roof::Shed => across.clamp(0, span) / (self.pitch + 1),
            Roof::Sawtooth => across.clamp(0, span).rem_euclid(3 * self.pitch + 1) / self.pitch,
            Roof::Monitor => {
                (edge / self.pitch).min(3)
                    + if (across * 2 - span).abs() <= self.ridge_width {
                        2
                    } else {
                        0
                    }
            }
            Roof::Gambrel => {
                let knee = (span / 6).clamp(1, 4);
                edge.min(knee) + (edge - knee).max(0) / (self.pitch + 1)
            }
            Roof::DoubleGable => {
                let valley = (across - span / 2).abs();
                edge.min(valley) / self.pitch
            }
            Roof::Flat => 0,
            _ => edge / self.pitch,
        }
    }

    pub fn top(&self, p: Site) -> i32 {
        self.eave + self.rise(p)
    }
}

pub struct Front {
    pub wall: Vec<Site>,
    pub outward: Site,
    pub zone: usize,
    pub bays: Vec<std::ops::Range<usize>>,
}
pub struct Layout {
    pub yard: BTreeSet<Site>,
    pub inside: BTreeMap<Site, usize>,
    pub skin: BTreeMap<Site, usize>,
    pub masses: BTreeMap<usize, Mass>,
    pub fronts: Vec<Front>,
    pub open_wall_cells: usize,
}

fn bays(length: usize, spacing: i32) -> Result<Vec<std::ops::Range<usize>>, String> {
    let count = (length as f64 / f64::from(spacing)).round().max(1.) as usize;
    let mut engine = Interpreter::new();
    let rule = format!(
        "Facade --> Repeat(X, {}) {{ Bay }}",
        length as f64 / count as f64
    );
    for line in [&rule, r#"Bay --> I("panel")"#] {
        engine
            .add_statement(parse_statement(line).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    }
    let scope = Scope::new(Vec3::ZERO, Quat::IDENTITY, Vec3::new(length as f64, 1., 1.));
    let model = engine.derive(scope, "Facade").map_err(|e| e.to_string())?;
    let mut offset = 0.;
    Ok(model
        .terminals
        .iter()
        .map(|t| {
            let start = f64::round(offset) as usize;
            offset += t.scope.size.x;
            start..offset.round() as usize
        })
        .collect())
}

fn assign_zones(plan: &Plan) -> Result<(ZoneMap, BTreeSet<usize>), String> {
    let mut inside = BTreeMap::new();
    let mut unassigned = BTreeSet::new();
    for &(x, z, id) in &plan.cells {
        if id == 0 {
            unassigned.insert((x, z));
        } else {
            inside.insert((x, z), id);
        }
    }
    let explicit: BTreeSet<_> = inside.values().copied().collect();
    let mut narrow = BTreeSet::new();
    let mut id = 1;
    while !unassigned.is_empty() {
        while explicit.contains(&id) {
            id += 1;
        }
        let (minimum, maximum) = largest_rectangle(&unassigned);
        let width = maximum.0 - minimum.0 + 1;
        let depth = maximum.1 - minimum.1 + 1;
        let is_narrow = width.min(depth) < MIN_SPAN_FOR_PITCHED_ROOF;
        for x in minimum.0..=maximum.0 {
            for z in minimum.1..=maximum.1 {
                unassigned.remove(&(x, z));
                if is_narrow {
                    narrow.insert((x, z));
                } else {
                    inside.insert((x, z), id);
                }
            }
        }
        if !is_narrow {
            id += 1;
        }
    }

    // Adjacent slivers form a single low wing with a continuous roof line.
    let mut low_wings = BTreeSet::new();
    while let Some(first) = narrow.pop_first() {
        while explicit.contains(&id) {
            id += 1;
        }
        low_wings.insert(id);
        let mut pending = vec![first];
        while let Some(site) = pending.pop() {
            inside.insert(site, id);
            for direction in DIRECTIONS {
                let neighbor = step(site, direction, 1);
                if narrow.remove(&neighbor) {
                    pending.push(neighbor);
                }
            }
        }
        id += 1;
    }

    Ok((inside, low_wings))
}

fn derive_masses(
    plan: &Plan,
    inside: &ZoneMap,
    low_wings: &BTreeSet<usize>,
) -> Result<BTreeMap<usize, Mass>, String> {
    let mut groups = BTreeMap::<usize, Vec<Point<i32>>>::new();
    for (&(x, z), &id) in inside {
        groups.entry(id).or_default().push(Point::new(x, z));
    }
    let profile = plan.profile.spec();
    let main = *groups.iter().max_by_key(|(_, v)| v.len()).unwrap().0;
    let mut masses = BTreeMap::new();
    for (id, points) in groups {
        let bounds = MultiPoint(points).bounding_rect().unwrap();
        let zone = plan.zones.get(&id);
        let roof_settings = plan.layer("roof");
        let shell = plan.layer("shell");
        let mut roof = zone.map_or(Roof::Auto, |zone| zone.roof);
        if roof == Roof::Auto {
            let styles = if id == main {
                profile.roofs
            } else {
                [Roof::Flat, Roof::Shed, Roof::Gable, Roof::Gambrel]
            };
            roof = if roof_settings.seed == 0 {
                styles[0]
            } else {
                roof_settings.pick(Decision::RoofForm, id, styles)
            };
        }

        if low_wings.contains(&id) && zone.is_none_or(|zone| zone.roof == Roof::Auto) {
            roof = Roof::Flat;
        }

        let extra = if id == main && !low_wings.contains(&id) {
            profile.extra_courses + shell.sample(Decision::Eaves, id, MAIN_EAVE_EXTRA)
        } else {
            shell.sample(Decision::Eaves, id, WING_EAVE_EXTRA)
        };
        let mut eave = plan.clearance + extra;
        if let Some(z) = zone
            && z.height > 0
        {
            eave = z.height;
        }
        if eave < plan.clearance {
            return Err(format!("Zone {id} eaves violate clearance"));
        }
        masses.insert(
            id,
            Mass {
                id,
                low: bounds.min().x_y(),
                high: bounds.max().x_y(),
                eave,
                roof,
                along_x: bounds.width() >= bounds.height(),
                pitch: roof_settings.amount.max(1),
                ridge_width: roof_settings.sample(Decision::RidgeWidth, id, RIDGE_WIDTH),
                reverse: roof_settings.pick(Decision::RoofDirection, id, [false, true]),
            },
        );
    }

    Ok(masses)
}

fn exterior_walls(
    plan: &Plan,
    inside: &ZoneMap,
    masses: &BTreeMap<usize, Mass>,
) -> (ZoneMap, usize) {
    let mut skin = BTreeMap::new();
    let mut open_wall = BTreeSet::new();
    let mut direct = BTreeSet::new();
    for (&p, &id) in inside {
        for x in -1..=1 {
            for z in -1..=1 {
                let q = step(p, (x, z), 1);
                if inside.contains_key(&q) {
                    continue;
                }
                if plan.excluded.contains(&q) {
                    if x == 0 || z == 0 {
                        open_wall.insert(q);
                    }
                    continue;
                }
                // A diagonal corner must never steal the last cell of an adjoining facade.
                if x == 0 || z == 0 {
                    if direct.insert(q) {
                        skin.insert(q, id);
                    }
                } else if direct.contains(&q) {
                    continue;
                }
                let old = skin.entry(q).or_insert(id);
                if masses[old].top(q) < masses[&id].top(q) {
                    *old = id;
                }
            }
        }
    }

    (skin, open_wall.len())
}

fn exposed_fronts(plan: &Plan, inside: &ZoneMap, skin: &ZoneMap) -> Result<Vec<Front>, String> {
    let mut fronts = vec![];
    let shell = plan.layer("shell");
    let base_width = plan.profile.spec().bay_width + shell.amount;
    for outward in DIRECTIONS {
        let tangent = (-outward.1, outward.0);
        let mut edges: BTreeSet<_> = inside
            .keys()
            .map(|&p| step(p, outward, 1))
            .filter(|q| skin.contains_key(q))
            .collect();
        while let Some(mut p) = edges.first().copied() {
            let zone = skin[&p];
            while edges.contains(&step(p, tangent, -1)) && skin[&step(p, tangent, -1)] == zone {
                p = step(p, tangent, -1);
            }
            let mut wall = vec![];
            while skin.get(&p) == Some(&zone) && edges.remove(&p) {
                wall.push(p);
                p = step(p, tangent, 1);
            }
            let adjustment = shell.sample(Decision::BayWidth, zone, BAY_ADJUSTMENT);
            let rhythm = (base_width + adjustment).max(4);
            fronts.push(Front {
                bays: bays(wall.len(), rhythm)?,
                wall,
                outward,
                zone,
            });
        }
    }
    fronts.sort_by_key(|f| std::cmp::Reverse(f.wall.len()));

    Ok(fronts)
}

pub fn design(plan: &Plan) -> Result<Layout, String> {
    plan.validate()?;
    let (inside, low_wings) = assign_zones(plan)?;
    let masses = derive_masses(plan, &inside, &low_wings)?;
    let (skin, open_wall_cells) = exterior_walls(plan, &inside, &masses);
    let fronts = exposed_fronts(plan, &inside, &skin)?;

    let details = plan.layer("details");
    let yard = if details.enabled && details.beside {
        crate::yard::exterior(plan)?
    } else {
        BTreeSet::new()
    };
    Ok(Layout {
        yard,
        inside,
        skin,
        masses,
        fronts,
        open_wall_cells,
    })
}
