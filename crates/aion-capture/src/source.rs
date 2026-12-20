use aion_color::video::pq_codes;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

pub const TRANSFORM: &str = "linear-rec709-pq2020-203-1000-v1";
const GRID: usize = 6;

#[derive(Debug, Serialize, Deserialize)]
pub struct Samples {
    pub index: u64,
    pub blocks: Vec<[[f32; 3]; 4]>,
}

fn positions(width: usize, height: usize, index: u64) -> impl Iterator<Item = usize> {
    let columns = width / 2;
    let rows = height / 2;
    (0..GRID * GRID).map(move |cell| {
        let offset = |n: usize, size: usize, rotation: usize| {
            let start = n * size / GRID;
            let end = (n + 1) * size / GRID;
            start
                + ((index as usize).wrapping_mul(17).wrapping_add(rotation)) % (end - start).max(1)
        };
        let x = offset(cell % GRID, columns, cell * 7 + columns / (2 * GRID));
        let y = offset(cell / GRID, rows, cell * 11 + rows / (2 * GRID));
        y * width * 2 + x * 2
    })
}

impl Samples {
    pub fn linear(index: u64, pixels: &[[f32; 4]], width: u32, height: u32) -> Result<Self> {
        let w = width as usize;
        let h = height as usize;
        crate::Format::P010.frame_bytes(width, height)?;
        ensure!(pixels.len() == w * h, "source size mismatch");
        let blocks = positions(w, h, index)
            .map(|p| {
                [p, p + 1, p + w, p + w + 1].map(|i| {
                    let [r, g, b, _] = pixels[i];
                    [r, g, b]
                })
            })
            .collect();
        Ok(Self { index, blocks })
    }

    fn compare(
        &self,
        width: u32,
        height: u32,
        mut sample: impl FnMut(usize, usize) -> [u16; 6],
    ) -> Result<ErrorCounts> {
        ensure!(self.blocks.len() == GRID * GRID, "missing linear samples");
        let w = width as usize;
        let mut counts = ErrorCounts::default();
        for (block, p) in self
            .blocks
            .iter()
            .zip(positions(w, height as usize, self.index))
        {
            ensure!(
                block.iter().flatten().all(|n| n.is_finite()),
                "invalid source samples"
            );
            let mut expected = [0.; 6];
            for (i, color) in block.iter().enumerate() {
                let [y, u, v] = pq_codes(color.map(f64::from));
                expected[i] = y;
                expected[4] += u * 0.25;
                expected[5] += v * 0.25;
            }
            let c = p / w / 2 * (w / 2) + (p % w) / 2;
            for (actual, reference) in sample(p, c).into_iter().zip(expected) {
                let delta = actual.abs_diff(reference.round() as u16);
                counts.maximum = counts.maximum.max(delta);
                counts.total += u64::from(delta);
                counts.large += u64::from(delta > 32);
                counts.values += 1;
            }
        }
        Ok(counts)
    }

    pub fn check_plane(&self, p010: &[u8], width: u32, height: u32) -> Result<()> {
        ensure!(
            crate::Format::P010.frame_bytes(width, height)? == p010.len(),
            "plane size mismatch"
        );
        let w = width as usize;
        let n = w * height as usize;
        let words = p010.as_chunks::<2>().0;
        let counts = self.compare(width, height, |p, c| {
            [p, p + 1, p + w, p + w + 1, n + 2 * c, n + 2 * c + 1]
                .map(|i| u16::from_le_bytes(words[i]) >> 6)
        })?;
        ensure!(
            counts.maximum <= 1,
            "linear source does not match P010 at frame {}",
            self.index
        );
        Ok(())
    }

    pub fn decoded(&self, yuv: &[u8], width: u32, height: u32) -> Result<ErrorCounts> {
        ensure!(
            crate::Format::P010.frame_bytes(width, height)? == yuv.len(),
            "decoded plane size mismatch"
        );
        let w = width as usize;
        let n = w * height as usize;
        let words = yuv.as_chunks::<2>().0;
        self.compare(width, height, |p, c| {
            [p, p + 1, p + w, p + w + 1, n + c, n + n / 4 + c].map(|i| u16::from_le_bytes(words[i]))
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorCounts {
    pub values: u64,
    pub maximum: u16,
    pub total: u64,
    pub large: u64,
}

impl ErrorCounts {
    pub fn combine(&mut self, other: Self) {
        self.values += other.values;
        self.total += other.total;
        self.large += other.large;
        self.maximum = self.maximum.max(other.maximum);
    }
    pub fn matched(self) -> bool {
        self.values != 0 && self.total <= self.values * 8 && self.large * 100 <= self.values * 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pq_signaling_cannot_make_an_expanded_sdr_control_match_linear_highlights() {
        let pixels = vec![[4., 4., 4., 1.]; 32 * 32];
        let linear = Samples::linear(0, &pixels, 32, 32).unwrap();
        let frame = crate::Format::P010.pack(&pixels, 32, 32).unwrap();
        linear.check_plane(&frame, 32, 32).unwrap();
        let sdr = crate::Format::P010
            .pack(&vec![[1.; 4]; 32 * 32], 32, 32)
            .unwrap();
        assert!(linear.check_plane(&sdr, 32, 32).is_err());
        let decoded = |frame: &[u8]| {
            frame
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|v| (u16::from_le_bytes(*v) >> 6).to_le_bytes())
                .collect::<Vec<_>>()
        };
        assert!(linear.decoded(&decoded(&frame), 32, 32).unwrap().matched());
        assert!(!linear.decoded(&decoded(&sdr), 32, 32).unwrap().matched());
    }
}
