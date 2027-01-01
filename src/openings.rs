use crate::construction::{Construction, Shape};
use crate::layout::{Front, Layout};
use crate::plan::{Portal, Site, step};
use crate::variation::Decision;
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
    let mut candidates: Vec<_> = layout.fronts.iter().collect();
    candidates.sort_by_key(|front| {
        let mass = &layout.masses[&front.zone];
        let gable_end = mass.along_x == (front.outward.0 != 0);
        let train_approach = request.kind == "Rail" && gable_end;
        let visible = front.outward.0 > 0 || front.outward.1 > 0;
        std::cmp::Reverse((train_approach, visible, front.wall.len()))
    });
    for front in candidates {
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
            let entrance = match locate(self.layout, request, &reserved) {
                Ok(entrance) => entrance,
                Err(message) => {
                    self.warnings.push(message);
                    continue;
                }
            };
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
                let coverage = settings.sample(Decision::Glazing, ordinal, 0..=99);
                if coverage >= settings.amount.clamp(0, 100) {
                    continue;
                }

                let end = bay.end.min(front.wall.len() - 1);
                if end <= bay.start + 1 {
                    continue;
                }
                let panel = &front.wall[bay.start + 1..end];
                let free_spans = panel.split(|site| reserved.contains(site));
                for span in free_spans.filter(|span| !span.is_empty()) {
                    self.glaze_panel(front, span, sill, height, eave);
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

    fn glaze_panel(&mut self, front: &Front, panel: &[Site], sill: i32, height: i32, eave: i32) {
        let preferred = self.plan.profile.spec.window_width;
        let settings = self.plan.layer("openings");
        let variation = settings.sample(Decision::OpeningWidth, front.zone, -1..=1);
        let style = settings.sample(Decision::WindowStyle, front.zone, 0..=8);
        let desired = match style {
            0 => 1,
            1 | 2 => panel.len(),
            3 => 2,
            _ => (preferred + variation).max(2) as usize,
        };
        let width = panel.len().min(desired);
        let offset = (panel.len() - width) / 2;
        let window = &panel[offset..offset + width];

        if style == 6 && width >= 3 {
            for site in window.iter().step_by(2) {
                self.window(front, std::slice::from_ref(site), sill, height);
            }
        } else if style == 7 && height >= 3 {
            self.window(front, window, sill, height - 2);
            self.window(front, window, sill + height - 1, 1);
        } else if style == 8 && width >= 3 && height >= 2 {
            for (index, site) in window.iter().enumerate() {
                let inset = i32::from(index == 0 || index + 1 == width);
                self.window(front, std::slice::from_ref(site), sill, height - inset);
            }
        } else if style == 1 && width >= 3 {
            let mullion = width / 2;
            self.window(front, &window[..mullion], sill, height);
            self.window(front, &window[mullion + 1..], sill, height);
        } else if style == 2 {
            self.window(front, window, sill + (height - 2).max(0), height.min(2));
        } else if style == 3 {
            self.window(front, window, sill, height);
            if eave - sill - height >= 4 {
                self.window(front, window, eave - 3, 1);
            }
        } else if style == 4 && width >= 3 && height >= 2 {
            self.window(front, window, sill, height - 1);
            for &site in &window[1..width - 1] {
                self.place("openings", site, sill + height - 1, "glass", Shape::Full);
                let outside = step(site, front.outward, 1);
                if self.exterior(outside) {
                    self.remove(outside, sill + height - 1);
                    self.place(
                        "openings",
                        outside,
                        sill + height,
                        "trim",
                        Shape::Slab { upper: true },
                    );
                }
            }
        } else {
            self.window(front, window, sill, height);
            if eave - sill - height >= 6 {
                self.window(front, window, eave - 4, height.min(2));
            }
        }
    }

    fn window(&mut self, front: &Front, window: &[Site], sill: i32, height: i32) {
        let tangent = (-front.outward.1, front.outward.0);
        for (index, &site) in window.iter().enumerate() {
            let outside = step(site, front.outward, 1);
            let projects = self.exterior(outside);
            for level in sill..sill + height {
                self.place("openings", site, level, "glass", Shape::Full);
                if projects {
                    self.remove(outside, level);
                }
            }
            if !projects {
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
                    for (x, z) in [site, outside] {
                        self.clear_approaches.insert([x, level, z]);
                    }
                    self.remove(site, level);
                }
            }
            self.place("openings", site, head, "iron", Shape::Full);

            let eave = self.layout.masses[&front.zone].eave;
            let transom = matches!(request.kind.as_str(), "Rail" | "Freight" | "Pedestrian");
            if transom && head + 3 < eave {
                let end = index == span.start || index + 1 == span.end;
                let height = if end { 1 } else { 2 };
                for level in head + 1..=head + height {
                    self.place("openings", site, level, "glass", Shape::Full);
                    self.remove(outside, level);
                }
                if self.exterior(outside) {
                    let cap = Shape::Slab { upper: false };
                    self.place("openings", outside, head + height + 1, "trim", cap);
                }
            }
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
