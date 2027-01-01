//! Separate exterior build sites from the usable floor and one-cell wall.
//! Flood horizontal free intervals rather than the (potentially enormous)
//! bounding rectangle between disconnected buildings.
use crate::plan::{Plan, Side, Site};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Rows = BTreeMap<i32, BTreeMap<i32, i32>>;

fn reachable(solid: &BTreeSet<Site>) -> Rows {
    let mut walls = BTreeMap::new();
    for &(x, z) in solid {
        walls.entry(z).or_insert_with(Vec::new).push(x);
    }
    let mut free = Rows::new();
    let mut queue = VecDeque::new();
    for (&z, xs) in &walls {
        let open = !walls.contains_key(&(z - 1)) || !walls.contains_key(&(z + 1));
        let mut start = i32::MIN;
        for &x in xs {
            if x > start {
                free.entry(z).or_default().insert(start, x - 1);
                if open || start == i32::MIN {
                    queue.push_back((z, start));
                }
            }
            start = x + 1;
        }
        free.entry(z).or_default().insert(start, i32::MAX);
        queue.push_back((z, start));
    }
    let mut outside = Rows::new();
    while let Some((z, start)) = queue.pop_front() {
        let Some(end) = free.get_mut(&z).and_then(|row| row.remove(&start)) else {
            continue;
        };
        outside.entry(z).or_default().insert(start, end);
        for neighbor in [z - 1, z + 1] {
            if let Some(row) = free.get(&neighbor) {
                let first = row.range(..=start).next_back().map_or(start, |(&x, _)| x);
                for (&x, &last) in row.range(first..=end) {
                    if last >= start {
                        queue.push_back((neighbor, x));
                    }
                }
            }
        }
    }
    outside
}

pub fn exterior(plan: &Plan) -> Result<BTreeSet<Site>, String> {
    let mut solid = BTreeSet::new();
    for &(x, z, _) in &plan.cells {
        for i in x - 1..=x + 1 {
            for j in z - 1..=z + 1 {
                solid.insert((i, j));
            }
        }
    }
    let outside = reachable(&solid);
    let mut sites = plan.yard.clone();
    if sites.is_empty() {
        let depth = if plan.stacks.yard_depth == 0 {
            plan.allowance.saturating_add(i32::from(plan.expand))
        } else {
            plan.stacks.yard_depth
        };
        let mut edge = solid.clone();
        for _ in 1..depth {
            let mut next = BTreeSet::new();
            for (x, z) in edge {
                for i in x - 1..=x + 1 {
                    for j in z - 1..=z + 1 {
                        if !solid.contains(&(i, j)) && sites.insert((i, j)) {
                            next.insert((i, j));
                        }
                    }
                }
            }
            if sites.len() > 1_000_000 {
                return Err("Exterior search exceeds one million cells. Draw a smaller exterior or reduce exterior depth.".into());
            }
            edge = next;
        }
    }
    let west = solid.first().unwrap().0;
    let east = solid.last().unwrap().0;
    let north = *outside.first_key_value().unwrap().0;
    let south = *outside.last_key_value().unwrap().0;
    sites.retain(|&(x, z)| {
        let side = match plan.stacks.side {
            Side::Auto => true,
            Side::North => z < north,
            Side::South => z > south,
            Side::East => x > east,
            Side::West => x < west,
        };
        side && x.unsigned_abs() <= crate::plan::WORLD_LIMIT
            && z.unsigned_abs() <= crate::plan::WORLD_LIMIT
            && !plan.excluded.contains(&(x, z))
            && outside.get(&z).is_none_or(|row| {
                row.range(..=x)
                    .next_back()
                    .is_some_and(|(_, end)| x <= *end)
            })
    });
    Ok(sites)
}
