//! A tiny seeded random source, so jitter can be repeated exactly.

#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        // Mixing keeps small seeds from starting in a similar place.
        Self(seed.wrapping_mul(2_654_435_761).max(1))
    }

    /// 0.0 up to (not including) 1.0.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }

    /// -1.0 up to (not including) 1.0.
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_numbers() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        for _ in 0..20 {
            assert_eq!(a.unit(), b.unit());
        }
        assert_ne!(Rng::new(7).unit(), Rng::new(8).unit());
    }

    #[test]
    fn values_stay_in_range() {
        let mut r = Rng::new(3);
        for _ in 0..1000 {
            let v = r.unit();
            assert!((0.0..1.0).contains(&v));
        }
    }
}
