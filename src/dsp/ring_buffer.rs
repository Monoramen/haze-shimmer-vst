use super::delay_line::catmull_rom_weights;

/// Frames repeated past the end, so four neighbours are always contiguous in memory.
const GUARD: usize = 3;

/// Interleaved stereo history: both channels of a frame share one cache line.
pub struct RingBuffer {
    data: Vec<[f32; 2]>,
    write_pos: usize,
    mask: usize,
}

impl RingBuffer {
    pub fn with_min_capacity(min_cap: usize) -> Self {
        let cap = min_cap.max(2).next_power_of_two();
        Self {
            data: vec![[0.0; 2]; cap + GUARD],
            write_pos: 0,
            mask: cap - 1,
        }
    }

    #[inline]
    pub fn write(&mut self, left: f32, right: f32) {
        self.write_pos = (self.write_pos + 1) & self.mask;
        self.data[self.write_pos] = [left, right];
        if self.write_pos < GUARD {
            self.data[self.write_pos + self.mask + 1] = [left, right];
        }
    }

    #[inline]
    pub fn read_cubic(&self, delay_samples: f64) -> (f32, f32) {
        let read_pos = self.write_pos as f64 - delay_samples;
        let floor = read_pos.floor();
        let frac = (read_pos - floor) as f32;

        let start = (floor as isize - 1) as usize & self.mask;
        let frames = &self.data[start..start + 4];
        let weights = catmull_rom_weights([frac]);
        let mut out = [0.0; 2];
        for (frame, [weight]) in frames.iter().zip(weights) {
            out[0] += frame[0] * weight;
            out[1] += frame[1] * weight;
        }
        (out[0], out[1])
    }

    pub fn clear(&mut self) {
        self.data.fill([0.0; 2]);
        self.write_pos = 0;
    }
}
