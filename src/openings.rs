use crate::construction::{Construction, Shape};
use crate::layout::{Front, Layout};
use crate::plan::{Portal, Side, Site, step};
use crate::variation::Decision;
use std::collections::BTreeSet;

const ACCENT_INTERVAL: std::ops::RangeInclusive<i32> = 2..=3;
const WIDTH_ADJUSTMENT: std::ops::RangeInclusive<i32> = -1..=1;
const COVERAGE_PERCENTILE: std::ops::RangeInclusive<i32> = 0..=99;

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

#[derive(serde::Serialize, serde::Deserialize)]
pub struct WallRun {
    pub cells: Vec<Site>,
    pub outward: Site,
    pub eave: i32,
    pub access: Vec<Access>,
}

#[derive(serde::Serialize, serde::Deserialize, PartialEq)]
pub enum Access {
    Clear,
    Shared,
    Blocked,
}

fn access(layout: &Layout, site: Site, outward: Site) -> Access {
    let outside = step(site, outward, 1);
    if layout.inside.contains_key(&outside) {
        Access::Shared
    } else if layout.skin.contains_key(&outside) {
        Access::Blocked
    } else {
        Access::Clear
    }
}

pub fn walls(layout: &Layout) -> Vec<WallRun> {
    layout
        .fronts
        .iter()
        .map(|front| WallRun {
            cells: front.wall.clone(),
            outward: front.outward,
            eave: layout.masses[&front.zone].eave,
            access: front
                .wall
                .iter()
                .map(|&p| access(layout, p, front.outward))
                .collect(),
        })
        .collect()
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
        let side = Side::from_normal(front.outward);
        if request
            .io
            .as_ref()
            .is_some_and(|io| io.side != Side::Auto && io.side != side)
        {
            continue;
        }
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
                reserved.contains(site)
                    || match access(layout, *site, front.outward) {
                        Access::Clear => false,
                        Access::Shared => request.kind != "Pedestrian" || request.at.is_none(),
                        Access::Blocked => true,
                    }
            }) {
                continue;
            }

            let mut proposal = request.clone();
            proposal.at = Some(center);
            if let Some(io) = &mut proposal.io {
                io.side = side;
            }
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

#[derive(Clone, Copy)]
enum Light {
    Lancet,
    Paired,
    Ribbon,
    Twin,
    Arch,
    Arcade,
    Transom,
    Fanlight,
    Industrial,
}
#[derive(Clone, Copy)]
enum Frame {
    Stone,
    Timber,
    Steel,
    Keystone,
}
#[derive(Clone, Copy)]
struct Motif {
    light: Light,
    frame: Frame,
    width: usize,
}

fn scope(front: &Front) -> usize {
    let (x, z) = front.wall[0];
    let position = ((x as u32 as u64) << 32) | z as u32 as u64;
    (position.rotate_left(13) as usize) ^ front.zone
}

// Mirror accents at the ends of the elevation. Long runs use a repeating
// two- or three-bay rhythm, so adjacent halls can have distinct compositions.
fn motif(plan: &crate::plan::Plan, front: &Front, ordinal: usize) -> Motif {
    use Light::*;
    let settings = plan.layer("openings");
    let key = scope(front);
    let interval = settings.sample(Decision::BayRhythm, key, ACCENT_INTERVAL) as usize;
    let inset = ordinal.min(front.bays.len() - 1 - ordinal);
    let accent = if front.bays.len() == 2 {
        ordinal == 1
    } else {
        inset.is_multiple_of(interval)
    };
    let lights = [
        Paired, Arch, Ribbon, Industrial, Fanlight, Arcade, Twin, Transom, Lancet,
    ];
    let primary = settings.sample(Decision::WindowStyle, key, 0..=lights.len() as i32 - 1) as usize;
    let index = if accent {
        (primary + 3) % lights.len()
    } else {
        primary
    };
    let frames = [Frame::Stone, Frame::Keystone, Frame::Steel, Frame::Timber];
    let base = settings.sample(Decision::FrameStyle, key, 0..=frames.len() as i32 - 1) as usize;
    let frame = if plan.profile.spec.timber && !accent {
        Frame::Timber
    } else {
        frames[(base + usize::from(accent)) % frames.len()]
    };
    let preferred = plan.profile.spec.window_width
        + settings.sample(Decision::OpeningWidth, key, WIDTH_ADJUSTMENT);
    Motif {
        light: lights[index],
        frame,
        width: (preferred + i32::from(accent)).max(2) as usize,
    }
}

#[derive(Clone, Copy)]
enum Door {
    Service,
    Timber,
    Flat,
    Stepped,
    Divided,
}
fn doorway(plan: &crate::plan::Plan, entrance: &Entrance<'_>) -> Door {
    let request = &entrance.request;
    let key = scope(entrance.front).wrapping_add(entrance.start);
    let choices = match request.kind.as_str() {
        "Rail" => [Door::Divided, Door::Stepped, Door::Flat],
        "Freight" => [Door::Stepped, Door::Timber, Door::Divided],
        "Pedestrian" => [Door::Timber, Door::Flat, Door::Stepped],
        _ => return Door::Service,
    };
    plan.layer("openings")
        .pick(Decision::DoorStyle, key, choices)
}

impl Construction<'_> {
    pub fn openings(&mut self) -> Result<Vec<(Portal, Vec<Site>)>, String> {
        let settings = self.plan.layer("openings");
        if !settings.enabled {
            return Ok(Vec::new());
        }

        let mut reserved = BTreeSet::new();
        let mut entrances = Vec::new();
        let mut requests: Vec<_> = self.plan.ports.iter().enumerate().collect();
        requests.sort_by_key(|(_, request)| {
            (
                request.at.is_none(),
                // Keep an existing pinned doorway when a new I/O request conflicts.
                request.at.is_some() && request.io.is_some(),
                request.io.as_ref().is_none_or(|io| io.side == Side::Auto),
                -request.width,
            )
        });

        for (index, request) in requests {
            let entrance = match locate(self.layout, request, &reserved) {
                Ok(entrance) => entrance,
                Err(message) => {
                    if let Some(io) = &request.io {
                        return Err(format!(
                            "{}: {message} Try another side or position.",
                            io.name
                        ));
                    }
                    return Err(format!(
                        "Opening {}: {message} Leave one free wall block between openings.",
                        index + 1
                    ));
                }
            };
            let span = entrance.span();
            let end = (span.end + 1).min(entrance.front.wall.len());
            reserved.extend(&entrance.front.wall[span.start.saturating_sub(1)..end]);
            entrances.push((index, entrance));
        }

        for front in &self.layout.fronts {
            let eave = self.layout.masses[&front.zone].eave;
            let sill = self.plan.layer("foundation").amount.max(1) + 1;
            let height = self.plan.windows.min(eave - sill - 2);
            if height < 1 {
                continue;
            }

            for (ordinal, bay) in front.bays.iter().enumerate() {
                let coverage = settings.sample(
                    Decision::Glazing,
                    scope(front).wrapping_add(ordinal),
                    COVERAGE_PERCENTILE,
                );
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
                    self.glaze_panel(
                        front,
                        span,
                        sill,
                        height,
                        eave,
                        motif(self.plan, front, ordinal),
                    );
                }
            }
        }

        let mut proposals = Vec::new();
        entrances.sort_by_key(|(index, _)| *index);
        for (_, entrance) in entrances {
            self.entrance(&entrance);
            let cells = entrance.front.wall[entrance.span()].to_vec();
            proposals.push((entrance.request, cells));
        }
        Ok(proposals)
    }

    fn glaze_panel(
        &mut self,
        front: &Front,
        panel: &[Site],
        sill: i32,
        height: i32,
        eave: i32,
        motif: Motif,
    ) {
        let desired = match motif.light {
            Light::Ribbon | Light::Paired | Light::Arcade | Light::Fanlight => panel.len(),
            Light::Lancet => 1,
            Light::Twin => 2,
            _ => motif.width,
        };
        let width = panel.len().min(desired);
        let offset = (panel.len() - width) / 2;
        let window = &panel[offset..offset + width];
        let mut base = sill;
        let mut rise = height;
        if matches!(motif.light, Light::Ribbon) {
            rise = height.min(2);
            base += height - rise;
        }
        for (i, &site) in window.iter().enumerate() {
            let edge = i == 0 || i + 1 == width;
            let center = i == width / 2;
            let arched = matches!(motif.light, Light::Arch | Light::Fanlight);
            let inset = i32::from(arched && width >= 3 && edge && rise >= 2);
            let head = base + rise - inset;
            let outside = step(site, front.outward, 1);
            let projects = self.exterior(outside);
            for y in base..head {
                let divider = match motif.light {
                    Light::Paired if width >= 3 && center => Some("brick"),
                    Light::Arcade if width >= 3 && i % 2 == 1 && i + 1 < width => Some("trim"),
                    Light::Transom if rise >= 3 && y == head - 2 => Some("wood"),
                    Light::Fanlight if rise >= 3 && y == base + rise - 2 => Some("iron"),
                    Light::Industrial if width >= 3 && center && y < head - 1 => Some("iron"),
                    _ => None,
                };
                self.place("openings", site, y, divider.unwrap_or("glass"), Shape::Full);
                if projects {
                    self.remove(outside, y);
                }
            }
            if projects {
                let tangent = (-front.outward.1, front.outward.0);
                let facing = step((0, 0), tangent, if i == 0 { -1 } else { 1 });
                let (role, lintel) = match motif.frame {
                    Frame::Timber => ("wood", Shape::Slab { upper: false }),
                    Frame::Steel => ("iron", Shape::Full),
                    Frame::Keystone if center => ("trim", Shape::Full),
                    _ if edge => (
                        "trim",
                        Shape::Stair {
                            facing,
                            inverted: true,
                        },
                    ),
                    _ => ("trim", Shape::Slab { upper: true }),
                };
                let ledge = if matches!(motif.frame, Frame::Timber) {
                    "wood"
                } else {
                    "trim"
                };
                self.place(
                    "openings",
                    outside,
                    base - 1,
                    ledge,
                    Shape::Slab { upper: true },
                );
                self.place("openings", outside, head, role, lintel);
            }
        }
        // A second register of smaller lights follows the same bay centerline.
        if matches!(motif.light, Light::Twin | Light::Arcade | Light::Industrial)
            && eave >= sill + height + 5
        {
            for (i, &site) in window.iter().enumerate() {
                if width > 3 && i == width / 2 {
                    continue;
                }
                let outside = step(site, front.outward, 1);
                self.place("openings", site, eave - 3, "glass", Shape::Full);
                if self.exterior(outside) {
                    self.remove(outside, eave - 3);
                }
            }
        }
    }

    fn entrance(&mut self, entrance: &Entrance<'_>) {
        let request = &entrance.request;
        let front = entrance.front;
        let span = entrance.span();
        let head = request.sill + request.height;
        let style = doorway(self.plan, entrance);
        let beam = match style {
            Door::Timber => "wood",
            Door::Stepped => "trim",
            _ => "iron",
        };

        for index in span.clone() {
            let site = front.wall[index];
            let outside = step(site, front.outward, 1);
            for level in request.sill..head {
                if !self.layout.inside.contains_key(&outside) {
                    self.remove(outside, level);
                }
                if request.sealed {
                    let panel = if level == head - 1 { "glass" } else { "wood" };
                    self.place("openings", site, level, panel, Shape::Full);
                } else {
                    if request.io.is_some() || request.at.is_some() {
                        let inside = step(site, front.outward, -1);
                        for (x, z) in [inside, site, outside] {
                            self.io_passages.insert(
                                [x, level, z],
                                request
                                    .io
                                    .as_ref()
                                    .map_or_else(|| request.kind.clone(), |io| io.name.clone()),
                            );
                        }
                    }
                    for (x, z) in [site, outside] {
                        self.clear_approaches.insert([x, level, z]);
                    }
                    self.remove(site, level);
                }
            }
            self.place("openings", site, head, beam, Shape::Full);

            let eave = self.layout.masses[&front.zone].eave;
            let edge = index == span.start || index + 1 == span.end;
            let middle = index == span.start + span.len() / 2;
            let lights = match style {
                Door::Service => 0,
                Door::Stepped if !edge => 2,
                Door::Divided => 2,
                _ => 1,
            };
            if lights > 0 && head + lights + 1 < eave {
                for level in head + 1..=head + lights {
                    let bar =
                        matches!(style, Door::Divided) && (index - span.start) % 3 == 2 && !edge;
                    self.place(
                        "openings",
                        site,
                        level,
                        if bar { "iron" } else { "glass" },
                        Shape::Full,
                    );
                    if !self.layout.inside.contains_key(&outside) {
                        self.remove(outside, level);
                    }
                }
                if self.exterior(outside) {
                    let cap = if middle && matches!(style, Door::Stepped) {
                        Shape::Full
                    } else {
                        Shape::Slab { upper: false }
                    };
                    self.place(
                        "openings",
                        outside,
                        head + lights + 1,
                        if matches!(style, Door::Timber) {
                            "wood"
                        } else {
                            "trim"
                        },
                        cap,
                    );
                }
            }
            if self.exterior(outside) {
                let (role, canopy) = match style {
                    Door::Timber => ("wood", Shape::Slab { upper: true }),
                    Door::Divided => ("iron", Shape::Full),
                    Door::Stepped if edge => (
                        "trim",
                        Shape::Stair {
                            facing: (-front.outward.0, -front.outward.1),
                            inverted: true,
                        },
                    ),
                    Door::Service => ("roof", Shape::Slab { upper: false }),
                    _ => ("trim", Shape::Slab { upper: false }),
                };
                self.place("openings", outside, head, role, canopy);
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
                    let role = match style {
                        _ if level == head => "trim",
                        _ if level == request.sill => "base",
                        Door::Timber => "wood",
                        Door::Service | Door::Divided => "iron",
                        Door::Stepped if (level - request.sill) % 2 == 0 => "trim",
                        Door::Stepped => "brick",
                        Door::Flat => "base",
                    };
                    self.place("openings", jamb, level, role, Shape::Full);
                }
            }
        }
    }
}
