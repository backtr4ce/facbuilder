//! Stable substreams let construction phases sample a decision independently.
//! A new window or annex must not shift the random draws for the rest of the hall.

use crate::plan::Layer;
use rand::RngExt;
use rand_pcg::Pcg64;
use std::ops::RangeInclusive;

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum Decision {
    Eaves = 1,
    BayWidth = 2,
    RoofForm = 3,
    RidgeWidth = 4,
    RoofDirection = 5,
    Cornice = 6,
    OpeningWidth = 7,
    Glazing = 8,
    Plinth = 9,
    StackPosition = 10,
    StackCrown = 11,
    FloorJoint = 12,
    Truss = 13,
    Partition = 14,
    BrickCourses = 15,
    WindowStyle = 16,
    BayRhythm = 17,
    FrameStyle = 18,
    DoorStyle = 19,
    FloorPattern = 20,
}

impl Layer {
    /// Independent named streams keep the same project reproducible across the
    /// browser, MCP and export. Seed zero retains the original profile defaults.
    pub(crate) fn derived(mut self, name: &str, root: u32) -> Self {
        if root != 0 {
            let stream = name
                .bytes()
                .fold(0u128, |key, byte| (key << 8) | u128::from(byte));
            let mut generator = Pcg64::new(u128::from(root), stream);
            self.seed = self.seed.wrapping_add(generator.random::<u32>());
        }
        self
    }

    pub fn pick<T: Copy, const N: usize>(
        &self,
        decision: Decision,
        scope: usize,
        options: [T; N],
    ) -> T {
        options[self.sample(decision, scope, 0..=N as i32 - 1) as usize]
    }

    pub fn sample(&self, decision: Decision, scope: usize, range: RangeInclusive<i32>) -> i32 {
        let stream = (u128::from(decision as u32) << 64) | scope as u128;
        let mut generator = Pcg64::new(u128::from(self.seed), stream);
        generator.random_range(range)
    }
}
