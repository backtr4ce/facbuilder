//! Geometric truss layout for voxel buildings. Spans are design limits in blocks.
use crate::construction::{Construction, Shape};
use crate::plan::{DIRECTIONS, FrameMaterial, Site, Truss, step};
use crate::variation::Decision;
use std::collections::{BTreeMap, BTreeSet};

const SHALLOW_SPAN: usize = 6;
const SPAN_TO_DEPTH: usize = 6;
const MIN_TRUSS_DEPTH: i32 = 2;
const FOOTING_RADIUS: i32 = 1;

fn footing(center: Site) -> impl Iterator<Item = Site> {
    (-FOOTING_RADIUS..=FOOTING_RADIUS)
        .flat_map(move |x| (-FOOTING_RADIUS..=FOOTING_RADIUS).map(move |z| step(center, (x, z), 1)))
}

/// A normal hall spans two profile bays. Tall walls tighten the grid to
/// one bay. Auto always lands a frame on at least one interior bearing.
fn bearing_spans(plan: &crate::plan::Plan, width: usize, eave: i32) -> usize {
    if !plan.columns {
        return 1;
    }
    if plan.framing.span > 0 {
        return width.div_ceil(plan.framing.span as usize);
    }
    let bay = plan.profile.spec.bay_width as usize;
    const TALL_HALL_BAYS: usize = 4;
    let limit = if eave as usize >= TALL_HALL_BAYS * bay {
        bay
    } else {
        2 * bay
    };
    width.div_ceil(limit).max(2)
}

struct Run {
    spans: usize,
    sites: Vec<Site>,
    headroom: i32,
    roof_clearance: Vec<i32>,
}

// Each continuous row needs at least one frame in every window of 'spacing'
// cells. Short rows need one frame. Stabbing intervals in earliest-finish
// order at the last eligible point minimizes the number of frame lines.
fn lines(
    rows: &mut BTreeMap<i32, Vec<i32>>,
    spacing: i32,
    eligible: &BTreeSet<i32>,
) -> Result<BTreeSet<i32>, String> {
    let mut windows = Vec::new();
    for row in rows.values_mut() {
        row.sort_unstable();
        for run in row.chunk_by(|a, b| *b == *a + 1) {
            for window in run.windows(run.len().min(spacing as usize)) {
                windows.push((*window.last().unwrap(), window[0]));
            }
        }
    }
    windows.sort_unstable();
    let mut chosen = BTreeSet::new();
    for (end, start) in windows {
        if chosen.last().is_some_and(|&x| x >= start) {
            continue;
        }
        let Some(&line) = eligible.range(start..=end).next_back() else {
            return Err(format!(
                "No eligible frame line between offsets {start} and {end}"
            ));
        };
        chosen.insert(line);
    }
    Ok(chosen)
}

impl Construction<'_> {
    pub(crate) fn frames(&mut self) -> Result<(), String> {
        let layer = self.plan.layer("supports");
        if !layer.enabled || self.plan.locked_blocks.contains_key("supports") {
            return Ok(());
        }
        let config = &self.plan.framing;
        let spacing = if config.spacing == 0 {
            self.plan.profile.spec.bay_width
        } else {
            config.spacing
        };
        let tie = self.plan.clearance;
        let mut sections = BTreeMap::new();
        for (&site, &zone) in &self.layout.inside {
            let mass = &self.layout.masses[&zone];
            let (across, along, _) = mass.section(site);
            sections
                .entry(zone)
                .or_insert_with(BTreeMap::new)
                .entry(along)
                .or_insert_with(Vec::new)
                .push((across, site));
        }
        let mut total = 0;
        for (zone, sections) in sections {
            let mass = &self.layout.masses[&zone];
            let mut rows = BTreeMap::new();
            let mut candidates = BTreeMap::new();
            let mut widest = 0;
            let explicit = config.depth > 0 || config.style != Truss::Auto;
            let required = config.depth.max(i32::from(matches!(
                config.style,
                Truss::Warren | Truss::Pratt
            )));
            for (along, mut section) in sections {
                section.sort_unstable();
                let mut runs = Vec::new();
                let mut valid = true;
                for group in section.chunk_by(|a, b| b.0 == a.0 + 1) {
                    let sites: Vec<_> = group.iter().map(|p| p.1).collect();
                    let roof_clearance: Vec<_> = sites
                        .iter()
                        .map(|&site| {
                            // The vertical return at a roof step belongs to the roof layer.
                            let mut top = mass.top(site);
                            for d in DIRECTIONS {
                                let q = step(site, d, 1);
                                if let Some(id) = self
                                    .layout
                                    .inside
                                    .get(&q)
                                    .or_else(|| self.layout.skin.get(&q))
                                {
                                    top = top.min(self.layout.masses[id].top(q));
                                }
                            }
                            top - tie - 1
                        })
                        .collect();
                    let headroom = *roof_clearance.iter().min().unwrap();
                    if headroom < 0 && !explicit {
                        continue;
                    }
                    for &(across, _) in group {
                        rows.entry(across).or_insert_with(Vec::new).push(along);
                    }
                    let width = sites.len() as i32 + 1;
                    widest = widest.max(width);
                    valid &= headroom >= required
                        && (self.plan.columns || config.span == 0 || width <= config.span);
                    let spans = bearing_spans(self.plan, width as usize, mass.eave);
                    if config.spread_footings {
                        valid &= (1..spans).all(|bearing| {
                            let center = sites[bearing * width as usize / spans - 1];
                            footing(center).all(|p| self.layout.inside.get(&p) == Some(&zone))
                        });
                    }
                    runs.push(Run {
                        spans,
                        sites,
                        headroom,
                        roof_clearance,
                    });
                }
                if valid && !runs.is_empty() {
                    candidates.insert(along, runs);
                }
            }
            let eligible = candidates.keys().copied().collect();
            let chosen = lines(&mut rows, spacing, &eligible).map_err(|reason| {
                if config.span > 0 && !self.plan.columns && widest > config.span {
                    format!("Zone {zone}: {reason}. A bearing span of {widest} exceeds the {} block limit. Allow columns or increase the limit.", config.span)
                } else if config.spread_footings {
                    format!("Zone {zone}: {reason}. A frame with 3 × 3 footings cannot fit. Check headroom, span and distance to the wall.")
                } else {
                    format!("Zone {zone}: {reason}. A frame requires {} courses above clearance. Raise the eaves, reduce depth or increase frame spacing.", required + 1)
                }
            })?;
            for along in chosen {
                for run in &candidates[&along] {
                    self.frame(run, zone);
                    total += 1;
                }
            }
        }
        if total == 0 {
            return Err("No room for supports above the required clearance. Raise the eaves or reduce clearance.".into());
        }
        Ok(())
    }

    fn frame(&mut self, run: &Run, zone: usize) {
        let cfg = &self.plan.framing;
        let layer = self.plan.layer("supports");
        let material = match cfg.material {
            FrameMaterial::Auto if self.plan.profile.spec.timber => "wood",
            FrameMaterial::Timber => "wood",
            FrameMaterial::Masonry => "base",
            FrameMaterial::Metal | FrameMaterial::Auto => "iron",
        };
        let width = run.sites.len() + 1;
        // Equalize spans with the minimum number of interior bearings.
        let spans = run.spans;
        let style = match cfg.style {
            Truss::Auto
                if cfg.depth == 0
                    && (run.headroom < MIN_TRUSS_DEPTH
                        || width.div_ceil(spans) <= SHALLOW_SPAN) =>
            {
                Truss::Beam
            }
            Truss::Auto => layer.pick(Decision::Truss, zone, [Truss::Warren, Truss::Pratt]),
            other => other,
        };
        let depth = if style == Truss::Beam {
            0
        } else if cfg.depth > 0 {
            cfg.depth
        } else {
            run.headroom
                .min((width.div_ceil(spans * SPAN_TO_DEPTH) as i32).max(MIN_TRUSS_DEPTH))
        };
        // Seat the upper chord immediately below the lowest roof return.
        let tie = self.plan.clearance + run.headroom - depth;
        for (index, &site) in run.sites.iter().enumerate() {
            let x = index + 1;
            self.place("supports", site, tie, material, Shape::Full);
            if depth > 0 {
                self.place("supports", site, tie + depth, material, Shape::Full);
            }
            let bearing = (x * spans).div_ceil(width);
            let post = bearing < spans && bearing * width / spans == x;
            if post {
                if cfg.spread_footings {
                    for pad in footing(site) {
                        let facing = (site.0 - pad.0, site.1 - pad.1);
                        let profile = match facing {
                            (0, 0) => Shape::Full,
                            (0, _) | (_, 0) => Shape::Stair {
                                facing,
                                inverted: false,
                            },
                            _ => Shape::Slab { upper: false },
                        };
                        self.place("supports", pad, 0, "trim", profile);
                    }
                }
                for y in 0..tie {
                    self.place(
                        "supports",
                        site,
                        y,
                        if y == 0 { "base" } else { material },
                        Shape::Full,
                    );
                }
            }

            let start = ((x * spans) / width) * width / spans;
            let end = (((x * spans) / width) + 1) * width / spans;
            let length = end - start;
            let panels = length.div_ceil(layer.amount.max(2) as usize);
            let panel = (x - start) * panels / length;
            let a = start + panel * length / panels;
            let b = start + (panel + 1) * length / panels;
            // Short posts at panel points connect the top chord to a pitched roof.
            if self.plan.layer("roof").enabled
                && (x == 1 || x == width - 1 || x == width / 2 || post)
            {
                for y in tie + depth + 1..=self.plan.clearance + run.roof_clearance[index] {
                    self.place("supports", site, y, material, Shape::Full);
                }
            }
            if depth == 0 {
                // Knee braces flank interior bearings without entering the
                // clearance volume. Short spans do not need a dense web.
                let adjacent = (start > 0 && x == start + 1) || (end < width && x + 1 == end);
                if adjacent && tie > self.plan.clearance && length >= 4 {
                    self.place("supports", site, tie - 1, material, Shape::Full);
                }
                continue;
            }
            let rising = if style == Truss::Pratt {
                panel * 2 >= panels
            } else {
                panel.is_multiple_of(2)
            };
            let offset = if rising { x - a } else { b - x };
            let rise = depth as usize;
            let panel_width = b - a;
            let low = (offset * rise + panel_width / 2) / panel_width;
            let high = (((offset + 1) * rise + panel_width / 2) / panel_width)
                .saturating_sub(1)
                .clamp(low, rise);
            let vertical =
                post || x == 1 || x == width - 1 || (style == Truss::Pratt && (x == a || x == b));
            let range = if vertical { 0..=rise } else { low..=high };
            for dy in range {
                self.place("supports", site, tie + dy as i32, material, Shape::Full);
            }
        }
    }
}
