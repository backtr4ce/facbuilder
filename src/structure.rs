use crate::construction::{Construction, Shape};
use crate::plan::{Profile, Site, step};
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

    pub fn stacks(&mut self) {
        let details = self.plan.layer("details");
        if !details.enabled {
            return;
        }
        let count = self.plan.profile.spec().stacks;
        let Some((&zone, mass)) = self.layout.masses.iter().max_by_key(|(_, mass)| {
            i64::from(mass.high.0 - mass.low.0) * i64::from(mass.high.1 - mass.low.1)
        }) else {
            return;
        };

        let length = if mass.along_x {
            mass.high.0 - mass.low.0
        } else {
            mass.high.1 - mass.low.1
        };
        let span = if mass.along_x {
            mass.high.1 - mass.low.1
        } else {
            mass.high.0 - mass.low.0
        };
        let available = (length - 4 - 5 * (count as i32 - 1)).max(0);
        let first = 2 + details.sample(Decision::StackPosition, 0, 0..=available);
        let far_side = details.sample(Decision::StackPosition, 1, 0..=1) == 1;
        let across = if far_side { span - 2 } else { 2 };
        for index in 0..count {
            let along = first + index as i32 * 5;
            let offset = if mass.along_x {
                (along, across)
            } else {
                (across, along)
            };
            let center = step(mass.low, offset, 1);
            let mut footprint = Vec::new();
            for x in -1..=1 {
                for z in -1..=1 {
                    let site = step(center, (x, z), 1);
                    if self.layout.inside.get(&site) == Some(&zone) {
                        footprint.push(site);
                    }
                }
            }
            if footprint.len() != 9 {
                self.warnings
                    .push("A stack was omitted because its roof seat is too small.".into());
                continue;
            }
            let crown = details.sample(Decision::StackCrown, index, 0..=3);
            let height = mass.top(center) + details.amount.max(4) + crown;
            self.chimney(center, &footprint, height);
        }
    }

    fn chimney(&mut self, center: Site, footprint: &[Site], crown: i32) {
        for &site in footprint {
            let mass = &self.layout.masses[&self.layout.inside[&site]];
            let base = mass.top(site);
            if site == center {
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
