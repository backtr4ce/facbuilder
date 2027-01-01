use crate::construction::{Construction, Shape};
use crate::layout::Mass;
use crate::plan::{DIRECTIONS, Roof, Site, step};
use crate::variation::Decision;

impl Construction<'_> {
    /// Continuous masonry closes the diagonal corners between facade runs.
    pub fn masonry(&mut self) {
        let foundation = self.plan.layer("foundation");
        let courses = foundation.amount.max(1);
        let brickwork = self
            .plan
            .layer("shell")
            .sample(Decision::BrickCourses, 0, 0..=4);
        let plinth_style = foundation.sample(Decision::Plinth, 0, 0..=3);
        let cornice_style = self.plan.layer("shell").sample(Decision::Cornice, 0, 0..=2);
        let profile = self.plan.profile.spec();
        let pier_material = profile.pier.as_str();
        let cornice = profile.cornice.as_str();

        let shades = self.brick_shades();
        for (&site, zone) in &self.layout.skin {
            let mass = &self.layout.masses[zone];
            for height in 0..mass.eave {
                if foundation.enabled && height < courses {
                    let cap = height == courses - 1 && plinth_style == 1;
                    let material = if cap { "trim" } else { "base" };
                    self.place("foundation", site, height, material, Shape::Full);
                } else {
                    let accent = if self.plan.complexity > 0 {
                        brick_accent(site, height, courses, mass.eave, brickwork)
                            .map(|lighter| &shades[usize::from(lighter)])
                    } else {
                        None
                    };
                    self.masonry_course(site, height, accent);
                }
            }
        }

        for front in &self.layout.fronts {
            let eave = self.layout.masses[&front.zone].eave;
            let lower_band = (eave / 3).max(courses + 1);
            let spring_line = (eave * 2 / 3).max(lower_band + 2);
            let inward = (-front.outward.0, -front.outward.1);
            let corbel = Shape::Stair {
                facing: inward,
                inverted: true,
            };

            for (index, &site) in front.wall.iter().enumerate() {
                let projection = step(site, front.outward, 1);
                let pier = front.bays.iter().any(|bay| bay.start == index)
                    || index + 1 == front.wall.len();

                if !self.exterior(projection) {
                    if pier {
                        self.place("shell", site, eave - 1, "trim", Shape::Full);
                    }
                    continue;
                }

                if pier {
                    for height in 0..eave {
                        let material = match height {
                            0..=1 if self.plan.complexity > 0 => "base",
                            0 => "base",
                            height if self.plan.complexity > 0 && height == lower_band => "trim",
                            height if self.plan.complexity > 1 && height == spring_line => "trim",
                            _ => pier_material,
                        };
                        self.place("shell", projection, height, material, Shape::Full);
                    }
                    self.place("shell", projection, eave - 2, "trim", Shape::Full);
                } else if self.plan.complexity >= 2 && index % 2 == 0 {
                    self.place("shell", projection, eave - 2, cornice, corbel);
                }

                if self.plan.complexity > 0 && !pier && eave >= 8 {
                    let band = match brickwork {
                        0 | 3 => Some((lower_band, "trim")),
                        1 => Some((spring_line, "wood")),
                        2 => Some((spring_line, "roof")),
                        _ => None,
                    };
                    if let Some((height, material)) = band {
                        self.place(
                            "shell",
                            projection,
                            height,
                            material,
                            Shape::Slab { upper: true },
                        );
                    }
                }

                let molding = match cornice_style {
                    0 => corbel,
                    1 => Shape::Slab { upper: true },
                    _ => Shape::Full,
                };
                self.place("shell", projection, eave - 1, cornice, molding);
                if self.plan.profile.spec.gallery && eave >= 11 {
                    self.place("shell", projection, 6, "wood", Shape::Slab { upper: true });
                }
                if foundation.enabled && !pier {
                    let plinth = Shape::Slab {
                        upper: plinth_style >= 2,
                    };
                    let ledge = if plinth_style == 3 { "roof" } else { "trim" };
                    self.place("foundation", projection, 0, ledge, plinth);
                }
            }
        }
    }

    pub fn roofs(&mut self) -> Result<(), String> {
        for (&site, zone) in self.layout.inside.iter().chain(&self.layout.skin) {
            let mass = &self.layout.masses[zone];
            let top = mass.top(site);
            if top > 383 {
                return Err(format!(
                    "Zone {zone} exceeds the Overworld height. Reduce its pitch."
                ));
            }

            // A step between two adjacent roof surfaces needs a vertical return.
            // Open clerestories use glazing where the upper roof lifts clear.
            let mut bottom = top;
            let mut clerestory_base = top;
            for direction in DIRECTIONS {
                let adjacent = step(site, direction, 1);
                let neighbor = self
                    .layout
                    .inside
                    .get(&adjacent)
                    .or_else(|| self.layout.skin.get(&adjacent));
                if let Some(id) = neighbor {
                    let adjacent_top = self.layout.masses[id].top(adjacent);
                    bottom = bottom.min(adjacent_top);
                    let across_slope = if mass.along_x {
                        direction.1 != 0
                    } else {
                        direction.0 != 0
                    };
                    if id == zone && across_slope && top - adjacent_top >= 2 {
                        clerestory_base = clerestory_base.min(adjacent_top);
                    }
                }
            }
            let gable = self.layout.skin.contains_key(&site);
            if gable {
                bottom = bottom.min(mass.eave);
            }
            let (across, along, span) = mass.section(site);
            let high_side = mass.roof == Roof::Shed
                && (if mass.reverse {
                    across <= 0
                } else {
                    across >= span
                });
            let light_strip = !gable && matches!(mass.roof, Roof::Monitor | Roof::Sawtooth);
            let frame_spacing = self.plan.profile.spec().bay_width.max(3);
            for height in bottom..top {
                let high_window = high_side && height >= top - 3 && height > mass.eave;
                let material = if (light_strip && height >= clerestory_base) || high_window {
                    if along.rem_euclid(frame_spacing) == 0 {
                        "iron"
                    } else {
                        "glass"
                    }
                } else if self.plan.profile.spec.timber {
                    "wood"
                } else {
                    "brick"
                };
                self.place("roof", site, height, material, Shape::Full);
            }

            let shape = roof_shape(self.layout, mass, site);
            let ridge = across * 2 == span && matches!(mass.roof, Roof::Gable | Roof::Gambrel);
            let rib = light_strip && along.rem_euclid(frame_spacing) == 0;
            let surface = if self.plan.complexity >= 2 && (ridge || rib) {
                "trim"
            } else {
                "roof"
            };
            self.place("roof", site, top, surface, shape);
            if gable && mass.roof == Roof::Flat {
                self.place("roof", site, top + 1, "trim", Shape::Slab { upper: false });
            }
        }

        for front in &self.layout.fronts {
            let mass = &self.layout.masses[&front.zone];
            for &site in &front.wall {
                let verge = step(site, front.outward, 1);
                // Tiny disconnected verges on stepped edges read as stray roof tiles.
                if front.wall.len() >= 3 && self.exterior(verge) {
                    let edge = Shape::Slab { upper: false };
                    self.place("roof", verge, mass.top(site), "roof", edge);
                }
            }
        }
        Ok(())
    }
}

fn roof_shape(layout: &crate::layout::Layout, mass: &Mass, site: Site) -> Shape {
    let across = if mass.along_x { (0, 1) } else { (1, 0) };
    let elevation = mass.top(site);

    for direction in [across, (-across.0, -across.1)] {
        let adjacent = step(site, direction, 1);
        let neighbor = layout
            .inside
            .get(&adjacent)
            .or_else(|| layout.skin.get(&adjacent));
        if neighbor == Some(&mass.id) && mass.top(adjacent) == elevation + 1 {
            return Shape::Stair {
                facing: direction,
                inverted: false,
            };
        }
    }
    if mass.roof == Roof::Flat {
        Shape::Full
    } else {
        Shape::Slab { upper: false }
    }
}

fn brick_accent(site: Site, height: i32, plinth: i32, eave: i32, pattern: i32) -> Option<bool> {
    let lower = height - plinth;
    let upper = eave - height;
    // Stagger the transition courses like a running bond.
    let stagger = (site.0 * 3 + site.1 * 3 + height).rem_euclid(4);
    match pattern {
        0 if lower < 2 || (lower == 2 && stagger < 3) || (lower == 3 && stagger == 0) => {
            Some(false)
        }
        1 if upper <= 3 || (upper == 4 && stagger < 2) => Some(true),
        2 if lower < 2 => Some(false),
        2 if upper <= 3 => Some(true),
        3 if height == eave / 2 => Some(false),
        4 if lower == 0 || upper == 2 => Some(true),
        _ if (site.0.div_euclid(4) + site.1.div_euclid(4) + height.div_euclid(3) + pattern)
            .rem_euclid(7)
            == 0 =>
        {
            Some(false)
        }
        _ => None,
    }
}
