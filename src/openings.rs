use crate::construction::{Construction, Shape};
use crate::layout::{Front, Layout};
use crate::plan::{Portal, Site, step};
use std::collections::BTreeSet;

struct Entrance<'a> {
    front: &'a Front,
    start: usize,
    request: Portal,
}

impl Entrance<'_> {
    fn span(&self) -> std::ops::Range<usize> {
        self.start..self.start + self.request.width as usize
    }
}

fn locate<'a>(
    layout: &'a Layout,
    request: &Portal,
    reserved: &BTreeSet<Site>,
) -> Result<Entrance<'a>, String> {
    let width = request.width as usize;
    for front in &layout.fronts {
        let eave = layout.masses[&front.zone].eave;
        if request.sill + request.height >= eave || front.wall.len() < width {
            continue;
        }

        let mut starts: Vec<_> = (0..=front.wall.len() - width).collect();
        starts.sort_by_key(|start| (2 * start + width).abs_diff(front.wall.len()));

        for start in starts {
            let center = front.wall[start + width / 2];
            if request.at.is_some_and(|position| position != center) {
                continue;
            }
            let wall = &front.wall[start..start + width];
            if wall.iter().any(|site| {
                let outside = step(*site, front.outward, 1);
                reserved.contains(site)
                    || layout.inside.contains_key(&outside)
                    || layout.skin.contains_key(&outside)
            }) {
                continue;
            }

            let mut proposal = request.clone();
            proposal.at = Some(center);
            return Ok(Entrance {
                front,
                start,
                request: proposal,
            });
        }
    }
    Err(format!(
        "No clear wall fits the {} opening ({} × {}). Move its center or reduce its size.",
        request.kind, width, request.height
    ))
}

impl Construction<'_> {
    pub fn openings(&mut self) -> Result<Vec<Portal>, String> {
        let settings = self.plan.layer("openings");
        if !settings.enabled {
            return Ok(Vec::new());
        }

        let mut reserved = BTreeSet::new();
        let mut entrances = Vec::new();
        let mut requests: Vec<_> = self.plan.ports.iter().collect();
        requests.sort_by_key(|request| (request.at.is_none(), -request.width));

        for request in requests {
            let entrance = locate(self.layout, request, &reserved)?;
            let span = entrance.span();
            let end = (span.end + 1).min(entrance.front.wall.len());
            reserved.extend(&entrance.front.wall[span.start.saturating_sub(1)..end]);
            entrances.push(entrance);
        }

        for front in &self.layout.fronts {
            let eave = self.layout.masses[&front.zone].eave;
            let sill = self.plan.layer("foundation").amount.max(1) + 1;
            let height = self.plan.windows.min(eave - sill - 2);
            if height < 1 {
                continue;
            }

            for (ordinal, bay) in front.bays.iter().enumerate() {
                let phase = (ordinal as u32 * 37).wrapping_add(settings.seed.wrapping_mul(53));
                if phase % 100 >= settings.amount.clamp(0, 100) as u32 {
                    continue;
                }

                let end = bay.end.min(front.wall.len() - 1);
                if end <= bay.start + 1 {
                    continue;
                }
                let panel = &front.wall[bay.start + 1..end];
                if panel.iter().any(|site| reserved.contains(site)) {
                    continue;
                }
                let width = panel.len().min(3 + (settings.seed % 2) as usize);
                let offset = (panel.len() - width) / 2;
                let window = &panel[offset..offset + width];
                self.window(front, window, sill, height);
                if eave - sill - height >= 6 {
                    self.window(front, window, eave - 4, 2);
                }
            }
        }

        let mut proposals = Vec::new();
        for entrance in entrances {
            self.entrance(&entrance);
            proposals.push(entrance.request);
        }
        Ok(proposals)
    }

    fn window(&mut self, front: &Front, window: &[Site], sill: i32, height: i32) {
        let tangent = (-front.outward.1, front.outward.0);
        for (index, &site) in window.iter().enumerate() {
            for level in sill..sill + height {
                self.place("openings", site, level, "glass", Shape::Full);
            }
            let outside = step(site, front.outward, 1);
            if !self.exterior(outside) {
                continue;
            }
            let ledge = Shape::Slab { upper: true };
            self.place("openings", outside, sill - 1, "trim", ledge);
            let lintel = if index == 0 || index + 1 == window.len() {
                let side = if index == 0 { -1 } else { 1 };
                Shape::Stair {
                    facing: step((0, 0), tangent, side),
                    inverted: true,
                }
            } else {
                ledge
            };
            self.place("openings", outside, sill + height, "trim", lintel);
        }
    }

    fn entrance(&mut self, entrance: &Entrance<'_>) {
        let request = &entrance.request;
        let front = entrance.front;
        let span = entrance.span();
        let head = request.sill + request.height;

        for index in span.clone() {
            let site = front.wall[index];
            let outside = step(site, front.outward, 1);
            for level in request.sill..head {
                self.remove(outside, level);
                if request.sealed {
                    let panel = if level == head - 1 { "glass" } else { "wood" };
                    self.place("openings", site, level, panel, Shape::Full);
                } else {
                    self.remove(site, level);
                }
            }
            self.place("openings", site, head, "iron", Shape::Full);
            if self.exterior(outside) {
                let canopy = Shape::Slab { upper: false };
                self.place("openings", outside, head, "trim", canopy);
            }
        }

        let jambs = [span.start.checked_sub(1), Some(span.end)];
        for index in jambs.into_iter().flatten() {
            if let Some(&site) = front.wall.get(index) {
                let outside = step(site, front.outward, 1);
                let jamb = if self.exterior(outside) {
                    outside
                } else {
                    site
                };
                for level in request.sill..=head {
                    let role = if level == head { "trim" } else { "base" };
                    self.place("openings", jamb, level, role, Shape::Full);
                }
            }
        }
    }
}
