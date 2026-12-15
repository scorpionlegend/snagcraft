use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// Microphone capture handle (mono f32 samples).
pub struct MicCapture {
    samples: Arc<Mutex<Vec<f32>>>,
    stop: Arc<AtomicBool>,
    pub sample_rate: u32,
}

pub fn start_mic() -> Result<MicCapture, String> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or("no microphone found on this system")?;
    let config = device
        .default_input_config()
        .map_err(|e| format!("could not read microphone settings: {e}"))?;
    let sample_rate = config.sample_rate().0;

    let samples = Arc::new(Mutex::new(Vec::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let samples_thread = samples.clone();
    let stop_thread = stop.clone();

    // The stream lives and dies on its own worker thread.
    std::thread::spawn(move || {
        let host = cpal::default_host();
        let Some(device) = host.default_input_device() else {
            return;
        };
        let Ok(config) = device.default_input_config() else {
            return;
        };
        let channels = config.channels().max(1) as usize;
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => {
                let samples = samples_thread.clone();
                let stop = stop_thread.clone();
                device.build_input_stream(
                    &config.into(),
                    move |data: &[f32], _| {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        let mut mono = Vec::with_capacity(data.len() / channels);
                        for chunk in data.chunks(channels) {
                            mono.push(chunk.iter().sum::<f32>() / chunk.len() as f32);
                        }
                        if let Ok(mut s) = samples.lock() {
                            s.extend_from_slice(&mono);
                        }
                    },
                    |_| {},
                    None,
                )
            }
            cpal::SampleFormat::I16 => {
                let samples = samples_thread.clone();
                let stop = stop_thread.clone();
                device.build_input_stream(
                    &config.into(),
                    move |data: &[i16], _| {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        let mut mono = Vec::with_capacity(data.len() / channels);
                        for chunk in data.chunks(channels) {
                            mono.push(
                                chunk.iter().map(|&v| v as f32 / 32768.0).sum::<f32>()
                                    / chunk.len() as f32,
                            );
                        }
                        if let Ok(mut s) = samples.lock() {
                            s.extend_from_slice(&mono);
                        }
                    },
                    |_| {},
                    None,
                )
            }
            _ => return,
        };
        let Ok(stream) = stream else { return };
        if stream.play().is_err() {
            return;
        }
        while !stop_thread.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(80));
        }
        drop(stream);
    });

    Ok(MicCapture {
        samples,
        stop,
        sample_rate,
    })
}

impl MicCapture {
    /// Stop capturing and return the mono samples.
    pub fn finish(self) -> Vec<f32> {
        self.stop.store(true, Ordering::Relaxed);
        // Give the worker a moment to flush its callback buffer.
        std::thread::sleep(Duration::from_millis(60));
        self.samples.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

/// Write mono f32 samples as a 16-bit WAV file.
pub fn write_wav(samples: &[f32], sample_rate: u32, path: &Path) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)
        .map_err(|e| format!("could not create {}: {e}", path.display()))?;
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        writer
            .write_sample(v)
            .map_err(|e| format!("could not write audio: {e}"))?;
    }
    writer
        .finalize()
        .map_err(|e| format!("could not finish the WAV: {e}"))?;
    Ok(())
}

/// Basic noise cleanup: DC removal + one-pole high-pass (80 Hz) + soft gate
/// based on per-block RMS relative to the median block level.
pub fn clean(samples: &[f32], sample_rate: u32) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    let alpha = (sample_rate as f32) / (sample_rate as f32 + 2.0 * std::f32::consts::PI * 80.0);
    let mut out: Vec<f32> = Vec::with_capacity(samples.len());
    let (mut prev_in, mut prev_out) = (0.0f32, 0.0f32);
    for &x in samples {
        let y = alpha * (prev_out + x - prev_in);
        prev_in = x;
        prev_out = y;
        out.push(y);
    }

    let block = ((sample_rate / 20) as usize).max(256); // 50 ms blocks
    let levels: Vec<f32> = out
        .chunks(block)
        .map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len().max(1) as f32).sqrt())
        .collect();
    let mut sorted = levels.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
    let threshold = median * 0.5;
    for (i, chunk) in out.chunks_mut(block).enumerate() {
        if levels.get(i).copied().unwrap_or(0.0) < threshold {
            for v in chunk.iter_mut() {
                *v *= 0.12;
            }
        }
    }
    out
}

/// Read a 16-bit WAV written by [`write_wav`].
pub fn read_wav(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let mut reader = hound::WavReader::open(path)
        .map_err(|e| format!("could not open {}: {e}", path.display()))?;
    let spec = reader.spec();
    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|s| s.map(|v| v as f32 / 32768.0))
        .collect::<Result<_, _>>()
        .map_err(|e| format!("bad WAV audio: {e}"))?;
    Ok((samples, spec.sample_rate))
}

/// Clean a WAV file in place-style: writes `<name>_clean.wav` next to it.
pub fn clean_file(path: &Path) -> Result<PathBuf, String> {
    let (samples, rate) = read_wav(path)?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "audio".into());
    let out = path.with_file_name(format!("{stem}_clean.wav"));
    write_wav(&clean(&samples, rate), rate, &out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_reduces_quiet_noise_more_than_signal() {
        let rate = 16000u32;
        let mut samples = Vec::new();
        for i in 0..rate / 2 {
            let t = i as f32 / rate as f32;
            samples.push(0.5 * (2.0 * std::f32::consts::PI * 200.0 * t).sin());
        }
        let mut seed = 12345u32;
        for _ in 0..rate / 2 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            samples.push(((seed >> 16) as f32 / 32768.0 - 0.5) * 0.02);
        }
        let cleaned = clean(&samples, rate);
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt();
        let half = rate as usize / 2;
        assert!(rms(&cleaned[..half]) > 0.2, "tone should survive");
        assert!(
            rms(&cleaned[half..]) < rms(&samples[half..]) * 0.6,
            "quiet part should be gated down"
        );
    }
}
