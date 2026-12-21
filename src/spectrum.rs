//! Frequency analysis of the latest decoded mono window.
use crate::levels::{SharedLevels, WINDOW};
use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use std::sync::Arc;
use std::time::Instant;

pub(crate) const BANDS: usize = 64;

pub(crate) struct Spectrum {
    fft: Arc<dyn Fft<f32>>,
    bins: Vec<Complex32>,
    scratch: Vec<Complex32>,
    hann: Vec<f32>,
    samples: Box<[f32; WINDOW]>,
    pub bars: [f32; BANDS],
    pub peaks: [f32; BANDS],
    hold: [f32; BANDS],
    last: Instant,
    pub time: f32,
    bass: f32,
    pub pulse: f32,
}

impl Spectrum {
    pub fn new() -> Self {
        let fft = FftPlanner::new().plan_fft_forward(WINDOW);
        Self {
            scratch: vec![Complex32::default(); fft.get_inplace_scratch_len()],
            fft,
            bins: vec![Complex32::default(); WINDOW],
            hann: (0..WINDOW)
                .map(|i| {
                    (std::f32::consts::PI * i as f32 / WINDOW as f32)
                        .sin()
                        .powi(2)
                })
                .collect(),
            samples: Box::new([0.; WINDOW]),
            bars: [0.; BANDS],
            peaks: [0.; BANDS],
            hold: [0.; BANDS],
            last: Instant::now(),
            time: 0.,
            bass: 0.,
            pulse: 0.,
        }
    }

    pub fn reset(&mut self) {
        self.bars.fill(0.);
        self.peaks.fill(0.);
        self.hold.fill(0.);
        self.time = 0.;
        self.pulse = 0.;
        self.bass = 0.;
        self.last = Instant::now();
    }

    pub fn tick(&mut self, levels: &SharedLevels, playing: bool) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32();
        if !playing || dt < 0.015 {
            if !playing {
                self.last = now;
            }
            return;
        }
        self.last = now;
        self.time += dt;
        let rate = levels.read_samples(&mut self.samples);
        if rate == 0 {
            return;
        }
        let targets = self.analyze(rate);
        self.animate(&targets, dt);
    }

    fn analyze(&mut self, rate: u32) -> [f32; BANDS] {
        for ((bin, sample), weight) in self
            .bins
            .iter_mut()
            .zip(self.samples.iter())
            .zip(&self.hann)
        {
            *bin = Complex32::new(sample * weight, 0.);
        }
        self.fft
            .process_with_scratch(&mut self.bins, &mut self.scratch);
        // Logarithmic edges from 20 Hz to 20 kHz. Narrow bass bands
        // share a bin when their width falls below the FFT resolution.
        let edge =
            |i: usize| 20. * 1000_f32.powf(i as f32 / BANDS as f32) * WINDOW as f32 / rate as f32;
        std::array::from_fn(|i| {
            let lo = edge(i).round().max(1.) as usize;
            if lo > WINDOW / 2 {
                return 0.;
            }
            let hi = (edge(i + 1).round() as usize).clamp(lo + 1, WINDOW / 2 + 1);
            let peak = self.bins[lo..hi]
                .iter()
                .map(Complex32::norm_sqr)
                .fold(0., f32::max)
                .sqrt();
            // Hann coherent gain = 1/2; account for the negative spectrum.
            let db = 20. * (peak * 4. / WINDOW as f32).log10();
            ((db + 72.) / 72.).clamp(0., 1.)
        })
    }

    fn animate(&mut self, targets: &[f32; BANDS], dt: f32) {
        let attack = 1. - (-dt / 0.025).exp();
        let release = 1. - (-dt / 0.19).exp();
        for (i, &target) in targets.iter().enumerate() {
            let bar = &mut self.bars[i];
            *bar += (target - *bar) * if target > *bar { attack } else { release };
            if *bar >= self.peaks[i] {
                self.peaks[i] = *bar;
                self.hold[i] = 0.5;
            } else {
                let fall = (dt - self.hold[i]).max(0.);
                self.hold[i] = (self.hold[i] - dt).max(0.);
                self.peaks[i] = (self.peaks[i] - fall * 0.85).max(*bar);
            }
        }
        let bass = targets[..18].iter().sum::<f32>() / 18.;
        self.pulse = (self.pulse - dt * 4.).max(((bass - self.bass) * 5.).clamp(0., 1.));
        self.bass += (bass - self.bass) * (1. - (-dt / 0.35).exp());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decoded_audio_reaches_the_visualizer() {
        use crate::audio::LevelSource;
        use rodio::source::SineWave;
        use std::time::Duration;

        let levels = SharedLevels::new();
        let source = LevelSource::new(SineWave::new(440.), levels.clone());
        source.take(12000).for_each(drop);
        let mut spectrum = Spectrum::new();
        spectrum.last -= Duration::from_millis(100);
        spectrum.tick(&levels, true);
        assert!(spectrum.bars[28..30].iter().any(|&v| v > 0.8));
        spectrum.reset();
        assert!(spectrum.peaks.iter().all(|v| v.abs() < f32::EPSILON));
    }

    #[test]
    fn tones_land_in_their_log_bands() {
        let mut s = Spectrum::new();
        assert!(s.analyze(48000).iter().all(|v| v.abs() < f32::EPSILON));
        for hz in [125., 1000., 8000.] {
            for (i, x) in s.samples.iter_mut().enumerate() {
                *x = (std::f32::consts::TAU * hz * i as f32 / 48000.).sin();
            }
            let bands = s.analyze(48000);
            let expected = ((hz / 20.).log(1000.) * BANDS as f32) as usize;
            assert!(bands[expected] > 0.95);
            assert!(bands[(expected + 32) % BANDS] < 0.1);
        }
    }

    #[test]
    fn peak_holds_then_falls() {
        let mut s = Spectrum::new();
        s.animate(&[1.; BANDS], 0.1);
        let peak = s.peaks[0];
        s.animate(&[0.; BANDS], 0.5);
        assert!((s.peaks[0] - peak).abs() < f32::EPSILON);
        assert!(s.bars[0] < peak);
        s.animate(&[0.; BANDS], 0.1);
        assert!(s.peaks[0] < peak);
    }
}
