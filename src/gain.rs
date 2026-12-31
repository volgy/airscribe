//! R820T gain steps and per-channel feedback for sparse burst signals.
pub const GAINS: [i32; 29] = [
    0, 9, 14, 27, 37, 77, 87, 125, 144, 157, 166, 197, 207, 229, 254, 280, 297, 328, 338, 364, 372,
    386, 402, 421, 434, 439, 445, 480, 496,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GainMode {
    Manual,
    Adaptive,
    Tuner,
}

#[derive(Default)]
pub struct Adaptive {
    settling: usize,
    windows: usize,
    quiet: usize,
    hot: usize,
    clipped: usize,
}

impl Adaptive {
    // Each DSP measurement covers about 32 ms. Disregard queued samples
    // after retuning, then move at most one tuner step per decision.
    pub fn reset(&mut self) {
        *self = Self {
            settling: 8,
            ..Self::default()
        };
    }

    pub fn observe(&mut self, gain: i32, level: f32, clip_percent: f32) -> Option<i32> {
        if self.settling > 0 {
            self.settling -= 1;
            return None;
        }
        self.windows += 1;
        self.quiet += usize::from(level < -30.);
        self.hot += usize::from(level > -22.);
        self.clipped += usize::from(clip_percent >= 0.05);
        // Ignore a lone strong overflight or impulse. Back off promptly on
        // repeated overload, but only step up after sustained low levels.
        let decrease = self.clipped >= 3 || self.hot >= 16;
        if !decrease && self.windows < 64 {
            return None;
        }
        let increase = self.quiet >= 56 && self.clipped == 0;
        *self = Self::default();
        let index = GAINS.binary_search(&gain).ok()?;
        if decrease {
            index.checked_sub(1).map(|i| GAINS[i])
        } else if increase {
            GAINS.get(index + 1).copied()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignores_transients_and_waits_after_gain_changes() {
        let mut agc = Adaptive::default();
        agc.reset();
        for _ in 0..8 {
            assert_eq!(agc.observe(207, -5., 1.), None);
        }
        for _ in 0..2 {
            assert_eq!(agc.observe(207, -25., 0.2), None);
        }
        assert_eq!(agc.observe(207, -25., 0.2), Some(197));
        assert_eq!(agc.observe(207, -15., 1.), None);
        for _ in 0..63 {
            assert_eq!(agc.observe(207, -34., 0.), None);
        }
        for _ in 0..63 {
            assert_eq!(agc.observe(207, -34., 0.), None);
        }
        assert_eq!(agc.observe(207, -34., 0.), Some(229));
    }

    #[test]
    fn respects_limits_and_holds_in_the_dead_band() {
        for (gain, level, clip) in [(0, -10., 2.), (496, -40., 0.), (207, -26., 0.)] {
            let mut agc = Adaptive::default();
            for _ in 0..256 {
                assert_eq!(agc.observe(gain, level, clip), None);
            }
        }
    }
}
