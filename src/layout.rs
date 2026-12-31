use crate::footprint::largest_rectangle;
use crate::plan::{DIRECTIONS, Plan, Roof, Site, step};
use geo::{BoundingRect, MultiPoint, Point};
use std::collections::{BTreeMap, BTreeSet};
use symbios_shape::{Interpreter, Quat, Scope, Vec3, grammar::parse_statement};

type ZoneMap = BTreeMap<Site, usize>;

pub struct Mass {
    pub id: usize,
    pub low: Site,
    pub high: Site,
    pub eave: i32,
    pub roof: Roof,
    pub along_x: bool,
    pub pitch: i32,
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
        match self.roof {
            Roof::Shed => across.clamp(0, span) / (self.pitch + 1),
            Roof::Sawtooth => across.clamp(0, span).rem_euclid(3 * self.pitch + 1) / self.pitch,
            Roof::Monitor => {
                (edge / self.pitch).min(3) + if (across * 2 - span).abs() <= 3 { 2 } else { 0 }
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
    pub inside: BTreeMap<Site, usize>,
    pub skin: BTreeMap<Site, usize>,
    pub masses: BTreeMap<usize, Mass>,
    pub fronts: Vec<Front>,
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

fn assign_zones(plan: &Plan) -> Result<ZoneMap, String> {
    let mut inside = BTreeMap::new();
    let mut unassigned = BTreeSet::new();
    for &(x, z, id) in &plan.cells {
        if plan.excluded.contains(&(x, z)) {
            return Err(format!("Interior overlaps exclusion at {x}, {z}"));
        }
        if id == 0 {
            unassigned.insert((x, z));
        } else {
            inside.insert((x, z), id);
        }
    }
    let mut id = 1;
    while !unassigned.is_empty() {
        while inside.values().any(|&i| i == id) {
            id += 1;
        }
        let (minimum, maximum) = largest_rectangle(&unassigned);
        for x in minimum.0..=maximum.0 {
            for z in minimum.1..=maximum.1 {
                unassigned.remove(&(x, z));
                inside.insert((x, z), id);
            }
        }
        id += 1;
    }

    Ok(inside)
}

fn derive_masses(plan: &Plan, inside: &ZoneMap) -> Result<BTreeMap<usize, Mass>, String> {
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
        let seed = plan.layer("roof").seed as usize;
        let mut roof = zone.map_or(Roof::Auto, |z| z.roof);
        if roof == Roof::Auto {
            roof = if id == main {
                profile.roofs[seed % 2]
            } else {
                [Roof::Shed, Roof::Gable, Roof::Flat][(id % 3 + seed) % 3]
            };
        }
        let mut eave = plan.clearance
            + if id == main {
                profile.extra_courses + (plan.layer("shell").seed % 3) as i32
            } else {
                1
            };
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
                pitch: plan.layer("roof").amount.max(1),
            },
        );
    }

    Ok(masses)
}

fn exterior_walls(
    plan: &Plan,
    inside: &ZoneMap,
    masses: &BTreeMap<usize, Mass>,
) -> Result<ZoneMap, String> {
    let mut skin = BTreeMap::new();
    for (&p, &id) in inside {
        for x in -1..=1 {
            for z in -1..=1 {
                let q = step(p, (x, z), 1);
                if inside.contains_key(&q) {
                    continue;
                }
                if plan.excluded.contains(&q) {
                    return Err(format!("Wall conflicts with exclusion at {q:?}"));
                }
                let old = skin.entry(q).or_insert(id);
                if masses[old].top(q) < masses[&id].top(q) {
                    *old = id;
                }
            }
        }
    }

    Ok(skin)
}

fn exposed_fronts(plan: &Plan, inside: &ZoneMap, skin: &ZoneMap) -> Result<Vec<Front>, String> {
    let mut fronts = vec![];
    let rhythm = (plan.profile.spec().bay_width
        + plan.layer("shell").amount
        + (plan.layer("shell").seed % 3) as i32
        - 1)
    .max(3);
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
    let inside = assign_zones(plan)?;
    let masses = derive_masses(plan, &inside)?;
    let skin = exterior_walls(plan, &inside, &masses)?;
    let fronts = exposed_fronts(plan, &inside, &skin)?;

    Ok(Layout {
        inside,
        skin,
        masses,
        fronts,
    })
}
