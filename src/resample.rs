//! Поток с частотой микрофона → 16 кГц: оконный sinc, чтобы высокие частоты не портили речь.

const OUT: f64 = 16_000.0;
const ZEROS: f64 = 16.0;

pub struct Resampler {
    step: f64,   // входных отсчётов на один выходной
    cutoff: f64, // доля частоты Найквиста входа
    half: f64,   // половина окна во входных отсчётах
    buf: Vec<f32>,
    base: u64, // номер отсчёта buf[0]
    next: u64, // номер следующего выходного отсчёта
}

impl Resampler {
    pub fn new(rate: u32) -> Self {
        let step = rate as f64 / OUT;
        let cutoff = (1.0 / step).min(1.0) * 0.94;
        Self { step, cutoff, half: ZEROS / cutoff, buf: Vec::new(), base: 0, next: 0 }
    }

    pub fn push(&mut self, x: &[f32]) -> Vec<f32> {
        if self.step == 1.0 {
            return x.to_vec();
        }
        self.buf.extend_from_slice(x);
        self.run(false)
    }

    pub fn finish(&mut self) -> Vec<f32> {
        if self.step == 1.0 { Vec::new() } else { self.run(true) }
    }

    fn run(&mut self, last: bool) -> Vec<f32> {
        let mut out = Vec::new();
        let end = self.base + self.buf.len() as u64;
        loop {
            let t = self.next as f64 * self.step;
            if t >= end as f64 || (!last && t + self.half + 1.0 >= end as f64) {
                break;
            }
            let from = (t - self.half).ceil().max(self.base as f64) as u64;
            let to = ((t + self.half).floor() as u64).min(end - 1);
            let mut s = 0.0;
            for i in from..=to {
                let d = i as f64 - t;
                let a = std::f64::consts::PI * d * self.cutoff;
                let sinc = if a.abs() < 1e-9 { 1.0 } else { a.sin() / a };
                let w = 0.5 + 0.5 * (std::f64::consts::PI * d / self.half).cos();
                s += self.buf[(i - self.base) as usize] as f64 * sinc * w * self.cutoff;
            }
            out.push(s as f32);
            self.next += 1;
        }
        let keep = (self.next as f64 * self.step - self.half).floor().max(0.0) as u64;
        let drop = keep.saturating_sub(self.base).min(self.buf.len() as u64);
        self.buf.drain(..drop as usize);
        self.base += drop;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, hz: f64) -> Vec<f32> {
        (0..rate).map(|i| (std::f64::consts::TAU * hz * i as f64 / rate as f64).sin() as f32).collect()
    }
    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn keeps_speech_and_cuts_highs() {
        for rate in [44_100, 48_000, 96_000] {
            for (hz, loud) in [(1000.0, true), (12_000.0, false)] {
                let mut r = Resampler::new(rate);
                let mut out = Vec::new();
                for part in tone(rate, hz).chunks(441) {
                    out.extend(r.push(part));
                }
                out.extend(r.finish());
                assert!((out.len() as i64 - 16_000).abs() <= 1, "{rate}: {}", out.len());
                let mid = rms(&out[1000..15_000]);
                if loud { assert!((mid - 0.707).abs() < 0.01, "{rate}: {mid}") } else { assert!(mid < 0.01, "{rate}: {mid}") }
            }
        }
    }
}
