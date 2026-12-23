/// Parametric attack-hold-release window with curve shaping.
///
/// `attack` and `hold` are fractions of the grain length; `release` is the
/// remaining portion (`1 - attack - hold`, clamped). If attack+hold overflow,
/// they are renormalised. `curve` in [-1, +1]: 0 = linear, +1 = exponential
/// (slow rise / fast fall), -1 = logarithmic (fast rise / slow fall).
#[derive(Clone, Copy, Debug)]
pub struct EnvelopeShape {
    pub attack: f32,
    pub hold: f32,
    pub attack_curve: f32,
    pub release_curve: f32,
}

impl Default for EnvelopeShape {
    fn default() -> Self {
        // Hann-like bell (A=0.5, H=0, linear) is a decent start.
        Self {
            attack: 0.5,
            hold: 0.0,
            attack_curve: 0.0,
            release_curve: 1.0,
        }
    }
}

/// Minimum release as a fraction of the grain. Even when the user picks
/// attack+hold ≈ 1.0, we force a short ramp to zero at the tail so grains
/// never terminate on a non-zero sample (audible click).
const MIN_RELEASE: f32 = 0.02;

/// An [`EnvelopeShape`] with everything that is constant over a grain worked out.
#[derive(Clone, Copy, Debug)]
pub struct Envelope {
    attack: f32,
    /// Phase at which the release begins.
    release: f32,
    attack_exponent: f32,
    release_exponent: f32,
}

impl Envelope {
    pub fn new(shape: EnvelopeShape) -> Self {
        let mut attack = shape.attack.clamp(0.0, 1.0);
        let mut hold = shape.hold.clamp(0.0, 1.0);
        if attack + hold > 1.0 - MIN_RELEASE {
            let sum = (attack + hold) / (1.0 - MIN_RELEASE);
            attack /= sum;
            hold /= sum;
        }
        Self {
            attack,
            release: attack + hold,
            attack_exponent: exponent(shape.attack_curve),
            release_exponent: exponent(shape.release_curve),
        }
    }

    /// Phases where the attack ends and where the release begins.
    pub fn corners(&self) -> (f32, f32) {
        (self.attack, self.release)
    }

    #[inline]
    pub fn at(&self, phase: f32) -> f32 {
        let p = phase.clamp(0.0, 1.0);
        if p < self.attack {
            ramp(p / self.attack, self.attack_exponent)
        } else if p <= self.release {
            1.0
        } else {
            ramp((1.0 - p) / (1.0 - self.release), self.release_exponent)
        }
    }
}

/// Curve as an exponent in [1/4, 4] — smooth and monotonic around 1.
fn exponent(curve: f32) -> f32 {
    if curve.abs() < 1e-4 {
        1.0
    } else {
        4.0f32.powf(curve)
    }
}

/// Map [0,1] through a power curve; t=0→0, t=1→1 always.
/// The two ends of the default envelope skip the costly `powf`.
#[inline]
fn ramp(t: f32, exponent: f32) -> f32 {
    if exponent == 1.0 {
        t
    } else if exponent == 4.0 {
        let squared = t * t;
        squared * squared
    } else {
        t.powf(exponent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grains_always_start_and_end_silent_and_peak_at_one() {
        for attack in [0.01, 0.5, 1.0] {
            for hold in [0.0, 0.7, 1.0] {
                for curve in [-1.0, 0.0, 0.3, 1.0] {
                    let env = Envelope::new(EnvelopeShape {
                        attack,
                        hold,
                        attack_curve: curve,
                        release_curve: curve,
                    });
                    let (peak, release) = env.corners();
                    assert_eq!(env.at(0.0), 0.0);
                    assert!(env.at(1.0).abs() < 1e-6);
                    assert_eq!(env.at(peak), 1.0);
                    assert!(release <= 1.0 - MIN_RELEASE + 1e-6);
                }
            }
        }
    }
}
