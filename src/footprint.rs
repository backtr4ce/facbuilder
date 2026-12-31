use crate::plan::Site;
use std::collections::{BTreeMap, BTreeSet};

// Largest all-interior rectangle in sparse rows. Each histogram bar is pushed
// and popped once. Gaps end a run without allocating a bounding-box bitmap.
pub fn largest_rectangle(cells: &BTreeSet<Site>) -> (Site, Site) {
    let mut rows: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    for &(x, z) in cells {
        rows.entry(z).or_default().push(x);
    }
    let mut previous = BTreeMap::new();
    let mut best = (0i64, (0, 0), (0, 0));
    for (z, xs) in rows {
        let mut stack: Vec<(i32, i32)> = Vec::new();
        let mut next = BTreeMap::new();
        let mut last = xs[0] - 1;
        for x in xs.into_iter().chain([i32::MAX]) {
            let height = match previous.get(&x) {
                Some(&(row, h)) if row == z - 1 => h + 1,
                _ => 1,
            };
            next.insert(x, (z, height));
            let gap = x != last + 1;
            let mut start = x;
            while let Some(&(left, h)) = stack.last() {
                if !gap && h <= height {
                    break;
                }
                stack.pop();
                best = best.max((
                    i64::from(last + 1 - left) * i64::from(h),
                    (left, z - h + 1),
                    (last, z),
                ));
                if !gap {
                    start = left;
                }
            }
            if stack.last().is_none_or(|&(_, h)| h < height) {
                stack.push((start, height));
            }
            last = x;
        }
        previous = next;
    }
    (best.1, best.2)
}
