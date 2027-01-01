//! Sound at any rate to the 16,000 a second that the model hears, piece by
//! piece.

use std::f64::consts::PI;

const TO: u32 = 16_000;
/// Waves on each side that a new sample is made of.
const WAVES: f64 = 12.0;

pub struct Sixteen {
    /// For each place between two samples, how much of each one near it.
    tables: Vec<Vec<f32>>,
    /// So many samples in for each `tables.len()` out.
    step: usize,
    sound: Vec<f32>,
    /// The next one out: sample in `sound`, and which table.
    at: (usize, usize),
}

impl Sixteen {
    pub fn new(rate: u32) -> Self {
        let rate = rate.max(1);
        let both = {
            let (mut a, mut b) = (rate, TO);
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a
        };
        let count = (TO / both) as usize;
        // Above half the lower rate nothing may stay.
        let cut = (f64::from(TO) / f64::from(rate)).min(1.0) * 0.95;
        let side = (WAVES / cut).ceil() as usize;
        let tables = (0..count)
            .map(|place| {
                let between = place as f64 / count as f64;
                let one = |i: usize| {
                    let x = i as f64 - (side - 1) as f64 - between;
                    let wave = if x == 0.0 {
                        1.0
                    } else {
                        (PI * x * cut).sin() / (PI * x * cut)
                    };
                    let fade = (PI * x / (2.0 * side as f64)).cos().powi(2);
                    wave * fade * cut
                };
                let table: Vec<f64> = (0..2 * side).map(one).collect();
                let all: f64 = table.iter().sum();
                table.iter().map(|one| (one / all) as f32).collect()
            })
            .collect();
        Self {
            tables,
            step: (rate / both) as usize,
            sound: vec![0.0; side - 1],
            at: (0, 0),
        }
    }

    pub fn take(&mut self, sound: &[f32]) -> Vec<f32> {
        self.sound.extend_from_slice(sound);
        let mut out = Vec::with_capacity(sound.len());
        let (mut from, mut place) = self.at;
        while let Some(near) = self.sound.get(from..from + self.tables[place].len()) {
            out.push(
                near.iter()
                    .zip(&self.tables[place])
                    .map(|(a, b)| a * b)
                    .sum(),
            );
            place += self.step;
            from += place / self.tables.len();
            place %= self.tables.len();
        }
        let old = from.min(self.sound.len());
        self.sound.drain(..old);
        self.at = (from - old, place);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How loud a tone is after it went through, in pieces.
    fn through(rate: u32, tone: f64) -> (usize, f32) {
        let sound: Vec<f32> = (0..rate)
            .map(|i| (2.0 * PI * tone * f64::from(i) / f64::from(rate)).sin() as f32)
            .collect();
        let mut sixteen = Sixteen::new(rate);
        let out: Vec<f32> = sound
            .chunks(441)
            .flat_map(|piece| sixteen.take(piece))
            .collect();
        let middle = &out[2000..14_000];
        (
            out.len(),
            (middle.iter().map(|one| one * one).sum::<f32>() / 6000.0).sqrt(),
        )
    }

    #[test]
    fn tones_stay_and_too_high_ones_go() {
        for rate in [8000, 16_000, 22_050, 44_100, 48_000, 96_000] {
            let (count, loud) = through(rate, 1000.0);
            assert!((15_900..=16_000).contains(&count), "{rate}: {count}");
            assert!((loud - 1.0).abs() < 0.02, "{rate}: {loud}");
        }
        assert!(through(48_000, 11_000.0).1 < 0.01);
        assert!(through(44_100, 11_000.0).1 < 0.01);
    }
}
