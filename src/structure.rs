use crate::construction::{Construction, Shape};
use crate::plan::{DIRECTIONS, Profile, Site, step};
use crate::variation::Decision;
use std::collections::BTreeSet;

impl Construction<'_> {
    pub fn interior(&mut self) {
        let floor = self.plan.layer("floor");
        let supports = self.plan.layer("supports");
        let divider = self.plan.layer("partitions");
        let mut frames = BTreeSet::new();

        for front in &self.layout.fronts {
            let mass = &self.layout.masses[&front.zone];
            if mass.along_x != (front.outward.1 != 0) {
                continue;
            }
            for bay in &front.bays {
                let (_, along, _) = mass.section(front.wall[bay.start]);
                frames.insert((mass.id, along));
            }
        }

        for (&site, zone) in &self.layout.inside {
            let mass = &self.layout.masses[zone];
            let (across, along, span) = mass.section(site);

            if floor.enabled {
                let spacing = floor.amount.max(2);
                let offset = floor.sample(Decision::FloorJoint, *zone, 0..=spacing - 1);
                let joint = (along + offset).rem_euclid(spacing) == 0;
                let role = if joint { "base" } else { "wood" };
                self.place("floor", site, -1, role, Shape::Full);
            }

            if supports.enabled && frames.contains(&(*zone, along)) {
                let tie = self.plan.clearance;
                let material = if matches!(self.plan.profile, Profile::Sawmill) {
                    "wood"
                } else {
                    "iron"
                };
                let underside = mass.top(site) - 1;
                if tie <= underside {
                    self.place("supports", site, tie, material, Shape::Full);
                    let period = supports.amount.max(2);
                    let phase = supports.sample(Decision::Truss, *zone, 0..=period - 1);
                    let distance = (across + phase).rem_euclid(period);
                    let brace = distance.min(period - distance);
                    if tie + brace <= underside {
                        self.place("supports", site, tie + brace, material, Shape::Full);
                    }
                    if distance == 0 {
                        for height in tie..=underside {
                            self.place("supports", site, height, material, Shape::Full);
                        }
                    }
                }

                if self.plan.columns && (across == 1 || across == span - 1) {
                    for height in 0..tie {
                        let role = if height == 0 { "base" } else { material };
                        self.place("supports", site, height, role, Shape::Full);
                    }
                }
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
                    let spacing = divider.sample(Decision::Partition, *zone, 3..=7);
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
        if count == 0 {
            return Ok(());
        }

        let (sites, compact_sites) = self.chimney_candidates(details.beside);
        let occupied = details.beside.then(|| self.occupied_sites());
        let mut placed = 0;
        let mut reserved = BTreeSet::new();
        let candidates = sites
            .into_iter()
            .map(|site| (site, 1))
            .chain(compact_sites.into_iter().map(|site| (site, 0)));
        for (center, radius) in candidates {
            if placed == count {
                break;
            }
            if reserved.contains(&center) {
                continue;
            }

            let footprint: Vec<_> = square(center, radius)
                .filter_map(|site| {
                    if let Some(occupied) = &occupied {
                        return (self.exterior(site) && !occupied.contains(&site))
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
            let variation = details.sample(Decision::StackCrown, placed, 0..=3);
            let height = if details.beside {
                self.plan.clearance + 3
            } else {
                highest
            };
            if !details.beside {
                // A full roof course under each flue supports the chimney and
                // keeps the roof closed when the chimney layer is removed.
                for &(site, base) in &footprint {
                    self.place("roof", site, base - 1, "roof", Shape::Full);
                }
            }
            self.chimney(
                center,
                &footprint,
                height + details.amount.max(4) + variation,
            );
            reserved.extend(square(center, radius + 2));
            placed += 1;
        }

        if placed < count {
            let advice = if details.beside {
                "Increase the exterior allowance or check whether exclusions and entrances leave a clear site."
            } else {
                "Enable roofing and leave room for the requested stacks."
            };
            if details.count.is_some() {
                return Err(format!(
                    "Only {placed} of {count} requested chimneys fit. {advice}"
                ));
            }
            self.warnings
                .push(format!("Placed {placed} of {count} chimneys. {advice}"));
        }
        Ok(())
    }

    fn chimney_candidates(&self, beside: bool) -> (Vec<Site>, Vec<Site>) {
        let settings = self.plan.layer("details");
        let mut full = BTreeSet::new();
        let mut compact = BTreeSet::new();
        if beside {
            for front in &self.layout.fronts {
                full.extend(front.wall.iter().map(|&wall| step(wall, front.outward, 3)));
            }
            for &wall in self.layout.skin.keys() {
                compact.extend(
                    DIRECTIONS
                        .into_iter()
                        .map(|direction| step(wall, direction, 1)),
                );
            }
        } else if self.plan.layer("roof").enabled {
            full.extend(self.layout.inside.keys().copied());
            compact.clone_from(&full);
        }

        let order = |sites: BTreeSet<Site>| {
            let mut sites: Vec<_> = sites.into_iter().collect();
            sites.sort_by_cached_key(|&site| {
                let zone = self.layout.inside.get(&site).copied().unwrap_or_default();
                let draw = settings.sample(Decision::StackPosition, sites_key(site), 0..=i32::MAX);
                (std::cmp::Reverse(zone == 1), draw)
            });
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
                let band = level == crown - 2 || level == base + 1;
                let role = if band { "iron" } else { "brick" };
                self.place("details", site, level, role, Shape::Full);
            }
            self.place("details", site, crown, "trim", Shape::Slab { upper: false });
        }
    }
}

fn square(center: Site, radius: i32) -> impl Iterator<Item = Site> {
    (-radius..=radius).flat_map(move |x| (-radius..=radius).map(move |z| step(center, (x, z), 1)))
}

fn sites_key((x, z): Site) -> usize {
    let coordinates = ((x as u32 as u64) << 32) | z as u32 as u64;
    coordinates as usize
}
