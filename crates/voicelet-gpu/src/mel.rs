//! Whisper-style 128-bin log-mel front end matching kaldi-native-fbank's
//! WhisperFeatureComputer + sherpa-onnx's centered-STFT alignment and
//! NormalizeWhisperFeatures.

pub const SAMPLE_RATE: usize = 16000;
pub const N_FFT: usize = 400;
pub const HOP: usize = 160;
pub const N_MELS: usize = 128;
const PAD: usize = 80; // half hop (reflect lead-in, align_to_stft_center)
const N_BINS: usize = N_FFT / 2 + 1;

pub struct WhisperMel {
    window: Vec<f32>,
    // cos/sin table flattened [bin][t] for the real DFT (bin 0..=200)
    cos_tab: Vec<f32>,
    sin_tab: Vec<f32>,
    // mel filterbank [mel_bin][fft_bin] flattened [N_MELS * N_BINS]
    mel_w: Vec<f32>,
}

impl WhisperMel {
    pub fn new() -> Self {
        let window: Vec<f32> = (0..N_FFT)
            .map(|k| {
                let a = std::f64::consts::TAU * k as f64 / N_FFT as f64;
                (0.5 - 0.5 * a.cos()) as f32
            })
            .collect();
        let mut cos_tab = vec![0.0f32; N_BINS * N_FFT];
        let mut sin_tab = vec![0.0f32; N_BINS * N_FFT];
        for k in 0..N_BINS {
            for t in 0..N_FFT {
                let ang = -std::f64::consts::TAU * (k * t) as f64 / N_FFT as f64;
                let (s, c) = ang.sin_cos();
                cos_tab[k * N_FFT + t] = c as f32;
                sin_tab[k * N_FFT + t] = s as f32;
            }
        }
        let mel_w = build_librosa_mel();
        Self {
            window,
            cos_tab,
            sin_tab,
            mel_w,
        }
    }

    fn frame_power_spectrum(&self, padded: &[f32], frame: usize) -> [f32; N_BINS] {
        let start = frame as isize * HOP as isize + (HOP / 2) as isize - (N_FFT / 2) as isize;
        let len = padded.len() as isize;
        let mut xw = [0.0f32; N_FFT];
        for (k, x) in xw.iter_mut().enumerate() {
            let mut idx = start + k as isize;
            while idx < 0 || idx >= len {
                if idx < 0 {
                    idx = -idx - 1;
                } else {
                    idx = 2 * len - 1 - idx;
                }
            }
            *x = padded[idx as usize] * self.window[k];
        }
        let mut power = [0.0f32; N_BINS];
        for b in 0..N_BINS {
            let c = &self.cos_tab[b * N_FFT..(b + 1) * N_FFT];
            let s = &self.sin_tab[b * N_FFT..(b + 1) * N_FFT];
            let mut re = 0.0f32;
            let mut im = 0.0f32;
            for t in 0..N_FFT {
                re += xw[t] * c[t];
                im += xw[t] * s[t];
            }
            power[b] = re * re + im * im;
        }
        power
    }

    fn frame_mel(&self, power: &[f32; N_BINS], out: &mut [f32]) {
        for b in 0..N_MELS {
            let w = &self.mel_w[b * N_BINS..(b + 1) * N_BINS];
            let mut e = 0.0f32;
            for i in 0..N_BINS {
                e += w[i] * power[i];
            }
            out[b] = e;
        }
    }

    /// Returns [frames, 128] normalized features (row-major), or empty when
    /// fewer than 2 frames are available.
    pub fn compute(&self, samples: &[f32]) -> Vec<f32> {
        let n = samples.len();
        let frames = n / HOP;
        if frames < 2 {
            return Vec::new();
        }
        // Reflect-pad half a hop of lead-in exactly like sherpa offline-stream FeedWhisper.
        let mut padded = vec![0.0f32; n + PAD];
        if n > PAD {
            for i in 0..PAD {
                padded[i] = samples[PAD - i];
            }
        }
        padded[PAD..].copy_from_slice(samples);

        let mut feats = vec![0.0f32; frames * N_MELS];
        let threads = std::thread::available_parallelism()
            .map(|v| v.get())
            .unwrap_or(1)
            .clamp(1, 8);
        if frames >= 8 && threads > 1 {
            let chunk = (frames + threads - 1) / threads;
            std::thread::scope(|scope| {
                let mut rest = feats.as_mut_slice();
                let mut base = 0usize;
                let mut joins = Vec::new();
                while base < frames {
                    let count = chunk.min(frames - base);
                    let (head, tail) = rest.split_at_mut(count * N_MELS);
                    rest = tail;
                    let padded_ref = &padded;
                    joins.push(scope.spawn(move || {
                        for j in 0..count {
                            let power = self.frame_power_spectrum(padded_ref, base + j);
                            self.frame_mel(&power, &mut head[j * N_MELS..(j + 1) * N_MELS]);
                        }
                    }));
                    base += count;
                }
                for j in joins {
                    let _ = j.join();
                }
            });
        } else {
            for f in 0..frames {
                let power = self.frame_power_spectrum(&padded, f);
                self.frame_mel(&power, &mut feats[f * N_MELS..(f + 1) * N_MELS]);
            }
        }

        // NormalizeWhisperFeatures (sherpa math.cc):
        // log_spec = clamp(log10(max(x, 1e-10)), min=max-8); (x + 4) / 4
        let mut max_v = f32::NEG_INFINITY;
        for v in feats.iter_mut() {
            let l = v.max(1e-10f32).log10();
            *v = l;
            if l > max_v {
                max_v = l;
            }
        }
        let floor = max_v - 8.0;
        for v in feats.iter_mut() {
            *v = ((*v).max(floor) + 4.0) / 4.0;
        }
        feats
    }
}

impl Default for WhisperMel {
    fn default() -> Self {
        Self::new()
    }
}

fn mel_scale_slaney(freq: f32) -> f32 {
    if freq <= 1000.0 {
        freq * 3.0 / 200.0
    } else {
        15.0 + 14.545078505785561f32 * (freq / 1000.0).ln()
    }
}

fn inv_mel_scale_slaney(mel: f32) -> f32 {
    if mel <= 15.0 {
        200.0 / 3.0 * mel
    } else {
        1000.0 * ((mel - 15.0) * 0.06875177742094911f32).exp()
    }
}

fn build_librosa_mel() -> Vec<f32> {
    let sample_freq = SAMPLE_RATE as f32;
    let n_fft = N_FFT as f32;
    let num_bins = N_MELS;
    let low_freq = 0.0f32;
    let high_freq = sample_freq / 2.0;
    let fft_bin_width = sample_freq / n_fft;
    let mel_low = mel_scale_slaney(low_freq);
    let mel_high = mel_scale_slaney(high_freq);
    let delta = (mel_high - mel_low) / (num_bins + 1) as f32;
    let mut w = vec![0.0f32; num_bins * N_BINS];
    for b in 0..num_bins {
        let left_hz = inv_mel_scale_slaney(mel_low + b as f32 * delta);
        let center_hz = inv_mel_scale_slaney(mel_low + (b + 1) as f32 * delta);
        let right_hz = inv_mel_scale_slaney(mel_low + (b + 2) as f32 * delta);
        for i in 0..N_BINS {
            let hz = fft_bin_width * i as f32;
            if hz > left_hz && hz < right_hz {
                let mut weight = if hz <= center_hz {
                    (hz - left_hz) / (center_hz - left_hz)
                } else {
                    (right_hz - hz) / (right_hz - center_hz)
                };
                // librosa norm="slaney"
                weight *= 2.0 / (right_hz - left_hz);
                w[b * N_BINS + i] = weight;
            }
        }
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_follow_hop_without_padding_frames() {
        let mel = WhisperMel::new();
        assert!(mel.compute(&vec![0.0f32; 160]).is_empty());
        let f = mel.compute(&vec![0.0f32; 16000]);
        assert_eq!(f.len(), 100 * N_MELS);
        assert!(f.iter().all(|v| v.is_finite()));
        // 全零功率：log10(1e-10) = -10，归一化后为 (max(-10, -18) + 4) / 4 = -1.5
        assert!(f.iter().all(|&v| (v + 1.5).abs() < 1e-4));
    }

    #[test]
    fn sine_wave_features_stay_normalised() {
        let mel = WhisperMel::new();
        let samples: Vec<f32> = (0..8000)
            .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / SAMPLE_RATE as f32).sin() * 0.5)
            .collect();
        let f = mel.compute(&samples);
        assert_eq!(f.len(), 50 * N_MELS);
        let max = f.iter().cloned().fold(f32::MIN, f32::max);
        assert!(f.iter().all(|v| v.is_finite() && *v <= max + 1e-6));
        assert!(f.iter().all(|v| *v >= max - 8.0 / 4.0 - 1e-4));
    }
}
