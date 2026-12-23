//! Lock-free values the audio thread hands to the editor.

use atomic_float::AtomicF32;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::dsp::grain_pool::MAX_GRAINS;

const NO_GRAIN: f32 = -1.0;

pub struct Meters {
    peak: [AtomicF32; 2],
    grains: [AtomicF32; MAX_GRAINS],
    blocks: AtomicU32,
}

impl Default for Meters {
    fn default() -> Self {
        Self {
            peak: std::array::from_fn(|_| AtomicF32::new(0.0)),
            grains: std::array::from_fn(|_| AtomicF32::new(NO_GRAIN)),
            blocks: AtomicU32::new(0),
        }
    }
}

impl Meters {
    /// Called by the audio thread once per block.
    pub fn publish(&self, peak: [f32; 2], grain_phases: impl Iterator<Item = f32>) {
        for (slot, value) in self.peak.iter().zip(peak) {
            slot.fetch_max(value, Ordering::Relaxed);
        }
        let phases = grain_phases.chain(std::iter::repeat(NO_GRAIN));
        for (slot, phase) in self.grains.iter().zip(phases) {
            slot.store(phase, Ordering::Relaxed);
        }
        self.blocks.fetch_add(1, Ordering::Relaxed);
    }

    /// Highest output level since the previous call, linear.
    pub fn take_peak(&self) -> [f32; 2] {
        [0, 1].map(|ch| self.peak[ch].swap(0.0, Ordering::Relaxed))
    }

    /// Positions (0..1) of the grains that sounded in the last block.
    pub fn grain_phases(&self) -> impl Iterator<Item = f32> {
        self.grains
            .iter()
            .map(|slot| slot.load(Ordering::Relaxed))
            .take_while(|&phase| phase != NO_GRAIN)
    }

    /// Changes with every processed block; stands still while the host is not processing.
    pub fn blocks(&self) -> u32 {
        self.blocks.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_accumulate_until_taken_and_grains_are_replaced() {
        let meters = Meters::default();
        meters.publish([0.5, 0.1], [0.2, 0.8].into_iter());
        meters.publish([0.3, 0.4], [0.6].into_iter());
        assert_eq!(meters.take_peak(), [0.5, 0.4]);
        assert_eq!(meters.take_peak(), [0.0, 0.0]);
        assert_eq!(meters.grain_phases().collect::<Vec<_>>(), [0.6]);
        assert_eq!(meters.blocks(), 2);
    }
}
