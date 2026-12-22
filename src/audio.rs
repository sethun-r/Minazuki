use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use serde::Serialize;
use std::sync::Arc;
const SIZE: usize = 2048;

#[derive(Default, Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album_title: String,
    pub thumbnail: String,
    pub status: String,
}
#[derive(Debug, Default, Clone, Serialize)]
pub struct Timeline {
    pub position: f64,
    pub duration: f64,
    pub status: String,
}
impl Timeline {
    pub fn from_clock(start: f64, length: f64, age: f64, rate: f64, playing: bool) -> Self {
        let duration = length.max(0.);
        let elapsed = if playing && (0.0..86400.).contains(&age) {
            age * rate
        } else {
            0.
        };
        let mut position = (start + elapsed).max(0.);
        if duration > 0. {
            position = position.min(duration)
        }
        Self {
            position,
            duration,
            status: if playing { "playing" } else { "paused" }.into(),
        }
    }
}
/// Stereo Hann-window FFT. Only 128 magnitudes cross the wallpaper boundary.
pub struct Spectrum {
    ring: [[f32; SIZE]; 2],
    window: [f32; SIZE],
    edges: [usize; 65],
    pos: usize,
    fft: Arc<dyn Fft<f32>>,
    buf: Vec<Complex32>,
    scratch: Vec<Complex32>,
}
impl Spectrum {
    pub fn new(rate: u32) -> Self {
        let fft = FftPlanner::new().plan_fft_forward(SIZE);
        let window = std::array::from_fn(|i| {
            0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (SIZE - 1) as f32).cos()
        });
        let edges = std::array::from_fn(|i| {
            (25. * 640f64.powf(i as f64 / 64.) * SIZE as f64 / rate as f64)
                .round()
                .clamp(1., (SIZE / 2 - 1) as f64) as usize
        });
        Self {
            ring: [[0.; SIZE]; 2],
            window,
            edges,
            pos: 0,
            buf: vec![Complex32::default(); SIZE],
            scratch: vec![Complex32::default(); fft.get_inplace_scratch_len()],
            fft,
        }
    }
    pub fn push(&mut self, l: f32, r: f32) {
        self.ring[0][self.pos] = l;
        self.ring[1][self.pos] = r;
        self.pos = (self.pos + 1) % SIZE
    }
    pub fn read(&mut self) -> Vec<u16> {
        let mut levels = vec![0; 128];
        for ch in 0..2 {
            for i in 0..SIZE {
                self.buf[i] =
                    Complex32::new(self.ring[ch][(self.pos + i) % SIZE] * self.window[i], 0.);
            }
            self.fft
                .process_with_scratch(&mut self.buf, &mut self.scratch);
            for band in 0..64 {
                let start = self.edges[band];
                let end = self.edges[band + 1].max(start + 1);
                let power = self.buf[start..end]
                    .iter()
                    .map(|c| c.norm_sqr())
                    .fold(0., f32::max);
                levels[ch * 64 + band] = (power.sqrt() * 4. / SIZE as f32 * 65535.).round() as u16;
            }
        }
        levels
    }
}
