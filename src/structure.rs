use crate::construction::{Construction, Shape};
use crate::plan::{DIRECTIONS, Shaft, Site, step};
use crate::variation::Decision;
use std::collections::BTreeSet;

const PARTITION_SPACING: std::ops::RangeInclusive<i32> = 3..=7;

const MIN_STACK_HEIGHT: i32 = 4;
const CROWN_VARIATION: std::ops::RangeInclusive<i32> = 0..=3;
const WIDE_RADIUS: i32 = 1;

fn lip(center: Site) -> impl Iterator<Item = Site> {
    DIRECTIONS.into_iter().flat_map(move |direction| {
        let ledge = step(center, direction, WIDE_RADIUS + 1);
        let tangent = (-direction.1, direction.0);
        (-WIDE_RADIUS..=WIDE_RADIUS).map(move |offset| step(ledge, tangent, offset))
    })
}

impl Construction<'_> {
    pub fn interior(&mut self) {
        let floor = self.plan.layer("floor");

        let divider = self.plan.layer("partitions");
        for (&site, zone) in &self.layout.inside {
            let mass = &self.layout.masses[zone];
            let (across, along, _) = mass.section(site);

            if floor.enabled {
                let spacing = floor.amount.max(2);
                let offset = floor.sample(Decision::FloorJoint, *zone, 0..=spacing - 1);
                let seam = |n: i32| (n + offset).rem_euclid(spacing) == 0;
                let joint = if self.plan.seed.is_some() {
                    floor.pick(
                        Decision::FloorPattern,
                        *zone,
                        [
                            seam(along),
                            seam(across),
                            seam(along) || seam(across),
                            seam(along + across),
                        ],
                    )
                } else {
                    seam(along)
                };
                let role = if joint { "joints" } else { "floor" };
                self.place("floor", site, -1, role, Shape::Full);
            }

            // Hang partitions over a zone boundary, leaving the drawn volume open.
            if divider.enabled {
                let boundary = [(1, 0), (0, 1)].iter().any(|&direction| {
                    let neighbor = step(site, direction, 1);
                    self.layout
                        .inside
                        .get(&neighbor)
                        .is_some_and(|other| other != zone)
                });
                if boundary {
                    let bottom = (mass.eave - divider.amount).max(self.plan.clearance);
                    let spacing = divider.sample(Decision::Partition, *zone, PARTITION_SPACING);
                    let mullion = (across + along).rem_euclid(spacing) == 0;
                    let role = if mullion { "iron" } else { "glass" };
                    for height in bottom..mass.eave {
                        self.place("partitions", site, height, role, Shape::Full);
                    }
                }
            }
        }
    }

    pub fn stacks(&mut self) -> Result<(), String> {
        let details = self.plan.layer("details");
        if !details.enabled {
            return Ok(());
        }
        let count = details.count.unwrap_or(self.plan.profile.spec().stacks);
        if count == 0
            || (!details.beside && details.count.is_none() && !self.plan.layer("roof").enabled)
        {
            return Ok(());
        }

        let (mut sites, mut compact_sites) = self.chimney_candidates(details.beside);
        // Prefer a complete projecting course, retaining flush caps for tight yards.
        if details.beside {
            sites.sort_by_key(|&center| !lip(center).all(|p| self.layout.yard.contains(&p)));
        }
        match self.plan.stacks.size {
            Shaft::Wide => compact_sites.clear(),
            Shaft::Compact => sites.clear(),
            Shaft::Auto => {}
        }
        let occupied = details.beside.then(|| {
            let mut used = self.occupied_sites();
            used.extend(
                self.plan
                    .edits
                    .iter()
                    .filter(|b| !b.id.is_empty())
                    .map(|b| (b.pos[0], b.pos[2])),
            );
            used.extend(
                self.plan
                    .locked_blocks
                    .iter()
                    .filter(|(key, _)| *key != "details")
                    .flat_map(|(_, blocks)| blocks.iter().map(|b| (b.pos[0], b.pos[2]))),
            );
            used
        });
        let mut available = Vec::new();
        let mut selected = Vec::new();
        let gap = self.plan.stacks.gap.max(1);
        let candidates = sites
            .into_iter()
            .map(|site| (site, WIDE_RADIUS))
            .chain(compact_sites.into_iter().map(|site| (site, 0)));
        for (center, radius) in candidates {
            if selected.len() == count {
                break;
            }
            let footprint: Vec<_> = square(center, radius)
                .filter_map(|site| {
                    if let Some(occupied) = &occupied {
                        return (self.layout.yard.contains(&site) && !occupied.contains(&site))
                            .then_some((site, 0));
                    }
                    let zone = self.layout.inside.get(&site)?;
                    if self.layout.inside.get(&center) != Some(zone) {
                        return None;
                    }
                    Some((site, self.layout.masses[zone].top(site) + 1))
                })
                .collect();
            if footprint.len() != (2 * radius + 1).pow(2) as usize {
                continue;
            }

            let highest = footprint.iter().map(|(_, base)| *base).max().unwrap();
            let variation = details.sample(Decision::StackCrown, 0, CROWN_VARIATION);
            let height = if details.beside {
                self.plan.clearance + 3
            } else {
                highest
            };
            let crown = height + details.amount.max(MIN_STACK_HEIGHT) + variation;
            if crown >= crate::plan::BUILD_HEIGHT {
                continue;
            }
            let candidate = StackSite {
                center,
                radius,
                footprint,
                crown,
            };
            if candidate.fits(&selected, gap) {
                selected.push(candidate.clone());
            }
            available.push(candidate);
        }

        // A central first pick may obstruct two valid edge sites. Retry from
        // both axes, favoring compact shafts when space is constrained.
        if selected.len() < count {
            for swap in [false, true] {
                available.sort_by_key(|site| {
                    let (x, z) = site.center;
                    (site.radius, if swap { (z, x) } else { (x, z) })
                });
                let mut retry = Vec::new();
                for candidate in &available {
                    if candidate.fits(&retry, gap) {
                        retry.push(candidate.clone());
                    }
                    if retry.len() == count {
                        break;
                    }
                }
                if retry.len() > selected.len() {
                    selected = retry;
                }
                if selected.len() == count {
                    break;
                }
            }
        }
        let placed = selected.len();
        if placed < count {
            let advice = if details.beside {
                "Expand the drawn exterior or increase exterior depth. Check exterior side, shaft size, gap, entrances and exclusions."
            } else {
                "Enable roofing and leave room for the requested stacks."
            };
            return Err(format!(
                "Could only place {placed} of {count} chimneys with this gap and height. {advice}"
            ));
        }
        for StackSite {
            center,
            footprint,
            crown,
            ..
        } in selected
        {
            if !details.beside {
                // A full roof course under each flue supports the chimney and
                // keeps the roof closed when the chimney layer is removed.
                for &(site, base) in &footprint {
                    self.place("roof", site, base - 1, "roof", Shape::Full);
                }
            }
            self.chimney(center, &footprint, crown);
        }
        Ok(())
    }

    fn chimney_candidates(&self, beside: bool) -> (Vec<Site>, Vec<Site>) {
        let settings = self.plan.layer("details");
        let mut full = BTreeSet::new();
        let mut compact = BTreeSet::new();
        if beside {
            compact.clone_from(&self.layout.yard);
            full.extend(
                compact
                    .iter()
                    .copied()
                    .filter(|&p| square(p, WIDE_RADIUS).all(|site| compact.contains(&site))),
            );
        } else if self.plan.layer("roof").enabled {
            full.extend(self.layout.inside.keys().copied());
            compact.clone_from(&full);
        }

        let west = self.layout.inside.first_key_value().unwrap().0.0;
        let east = self.layout.inside.last_key_value().unwrap().0.0;
        let north = self.layout.inside.keys().map(|p| p.1).min().unwrap();
        let south = self.layout.inside.keys().map(|p| p.1).max().unwrap();
        let recessed = |(x, z): Site| {
            beside && (west - 1..=east + 1).contains(&x) && (north - 1..=south + 1).contains(&z)
        };
        let order = |sites: BTreeSet<Site>| {
            let mut sites: Vec<_> = sites.into_iter().collect();
            sites.sort_by_cached_key(|&site| {
                let zone = self.layout.inside.get(&site).copied().unwrap_or_default();
                let draw = settings.sample(Decision::StackPosition, sites_key(site), 0..=i32::MAX);
                let ridge_distance = self.layout.masses.get(&zone).map_or(0, |mass| {
                    let (across, _, span) = mass.section(site);
                    (across * 2 - span).abs()
                });
                (
                    recessed(site),
                    std::cmp::Reverse(zone == 1),
                    ridge_distance,
                    draw,
                )
            });
            // Prefer one line parallel to the ridge, on a regular bay grid.
            // Keep every other candidate available for irregular plans.
            if let Some(&anchor) = sites.first() {
                let spacing = self.plan.profile.spec.bay_width.max(4);
                let zone = self.layout.inside.get(&anchor);
                let along_x = zone.map(|id| self.layout.masses[id].along_x);
                sites.sort_by_key(|&site| {
                    let dx = (site.0 - anchor.0).abs();
                    let dz = (site.1 - anchor.1).abs();
                    let aligned = match along_x {
                        Some(true) => dz == 0,
                        Some(false) => dx == 0,
                        None => dx == 0 || dz == 0,
                    };
                    let distance = dx + dz;
                    (
                        recessed(site),
                        self.layout.inside.get(&site) != zone,
                        !aligned,
                        distance % spacing != 0,
                        distance,
                    )
                });
            }
            sites
        };
        (order(full), order(compact))
    }

    fn chimney(&mut self, center: Site, footprint: &[(Site, i32)], crown: i32) {
        for &(site, base) in footprint {
            if site == center && footprint.len() > 1 {
                self.place("details", site, base, "iron", Shape::Full);
                continue;
            }

            for level in base..crown {
                let corner = site.0 != center.0 && site.1 != center.1;
                let role = if level <= base + 1 {
                    "base"
                } else if level == crown - 2 {
                    "iron"
                } else if corner && level < crown - 2 {
                    "trim"
                } else {
                    "brick"
                };
                let reveal = footprint.len() > 1
                    && !corner
                    && level > base + 1
                    && level < crown - 2
                    && (level == base + 2 || level == crown - 3);
                if reveal {
                    let facing = (center.0 - site.0, center.1 - site.1);
                    self.place(
                        "details",
                        site,
                        level,
                        "trim",
                        Shape::Stair {
                            facing,
                            inverted: level == crown - 3,
                        },
                    );
                } else {
                    self.place("details", site, level, role, Shape::Full);
                }
            }
            self.place("details", site, crown, "trim", Shape::Slab { upper: false });
        }
        // Never emit a three-sided lip when a wall or a boundary blocks one side.
        if footprint.len() > 1 && lip(center).all(|site| self.can_project(site, crown - 1)) {
            for site in lip(center) {
                self.place(
                    "details",
                    site,
                    crown - 1,
                    "trim",
                    Shape::Slab { upper: true },
                );
            }
        }
    }
}

#[derive(Clone)]
struct StackSite {
    center: Site,
    radius: i32,
    footprint: Vec<(Site, i32)>,
    crown: i32,
}
impl StackSite {
    fn fits(&self, others: &[Self], gap: i32) -> bool {
        let (x, z) = self.center;
        others.iter().all(|other| {
            let distance = (x - other.center.0).abs().max((z - other.center.1).abs());
            distance > self.radius + other.radius + gap
        })
    }
}

fn square(center: Site, radius: i32) -> impl Iterator<Item = Site> {
    (-radius..=radius).flat_map(move |x| (-radius..=radius).map(move |z| step(center, (x, z), 1)))
}

fn sites_key((x, z): Site) -> usize {
    let coordinates = ((x as u32 as u64) << 32) | z as u32 as u64;
    coordinates as usize
}
