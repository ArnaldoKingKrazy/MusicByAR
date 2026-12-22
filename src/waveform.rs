//! Forma de onda de una pista para la barra de reproducción tipo AIMP.
//!
//! Se decodifica el audio una única vez (con el mismo motor de `rodio`), se
//! reducen los samples a un conjunto de picos y se guarda en caché para no
//! repetir el trabajo en cada arranque.

use std::fs::File;
use std::path::Path;

use rodio::{Decoder, Source};
use serde::{Deserialize, Serialize};

use crate::paths::AppPaths;
use crate::storage;

/// Número de barras que dibuja la interfaz.
pub const PEAKS: usize = 480;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waveform {
    /// Picos normalizados 0..=255, uno por barra.
    pub peaks: Vec<u8>,
    pub duration_ms: u64,
}

fn cache_file(paths: &AppPaths, track: &Path) -> Option<std::path::PathBuf> {
    let metadata = std::fs::metadata(track).ok()?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let key = format!("{:?}:{}:{}", track, metadata.len(), modified);
    Some(
        paths
            .waveforms_dir()
            .join(format!("{}.json", storage::stable_hash(&key))),
    )
}

pub fn load_cached(paths: &AppPaths, track: &Path) -> Option<Waveform> {
    let file = cache_file(paths, track)?;
    storage::read_json(&file).ok().flatten()
}

/// Calcula la forma de onda y la guarda en caché.
pub fn compute_and_cache(paths: &AppPaths, track: &Path) -> Option<Waveform> {
    if let Some(cached) = load_cached(paths, track) {
        return Some(cached);
    }
    let waveform = compute(track)?;
    if let Some(file) = cache_file(paths, track) {
        let _ = storage::atomic_write_json(&file, &waveform);
    }
    Some(waveform)
}

pub fn compute(track: &Path) -> Option<Waveform> {
    let file = File::open(track).ok()?;
    let decoder = Decoder::try_from(file).ok()?;
    let channels = decoder.channels().max(1) as usize;
    let sample_rate = decoder.sample_rate().max(1) as usize;
    let duration = decoder.total_duration();

    // Tamaño de bloque: si se conoce la duración se reparte en PEAKS barras;
    // si no, bloques de 250 ms que luego se remuestrean.
    let bucket_samples = match duration {
        Some(duration) => {
            ((duration.as_secs_f64() * sample_rate as f64 * channels as f64) / PEAKS as f64)
                .max(1.0) as usize
        }
        None => (sample_rate * channels / 4).max(1),
    };

    let mut buckets: Vec<f32> = Vec::new();
    let mut current = 0.0f32;
    let mut count = 0usize;
    for sample in decoder {
        let value = sample.abs();
        if value > current {
            current = value;
        }
        count += 1;
        if count >= bucket_samples {
            buckets.push(current);
            current = 0.0;
            count = 0;
        }
    }
    if count > 0 {
        buckets.push(current);
    }
    if buckets.is_empty() {
        return None;
    }

    let mut peaks = resample(&buckets, PEAKS);
    let maximum = peaks.iter().fold(0.0f32, |max, value| max.max(*value));
    if maximum > 0.0 {
        for peak in &mut peaks {
            *peak /= maximum;
        }
    }
    Some(Waveform {
        peaks: peaks
            .into_iter()
            .map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect(),
        duration_ms: duration.map(|d| d.as_millis() as u64).unwrap_or(0),
    })
}

/// Reduce (o repite) la lista de picos al número de barras pedido.
fn resample(values: &[f32], length: usize) -> Vec<f32> {
    if values.is_empty() || length == 0 {
        return Vec::new();
    }
    (0..length)
        .map(|index| {
            let start = index * values.len() / length;
            let end = (((index + 1) * values.len()) / length).max(start + 1);
            let slice = &values[start..end.min(values.len())];
            slice.iter().copied().fold(f32::MIN, f32::max)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_to_the_requested_length() {
        let values: Vec<f32> = (0..100).map(|i| i as f32).collect();
        let peaks = resample(&values, 10);
        assert_eq!(peaks.len(), 10);
        assert_eq!(peaks[0], 9.0);
        assert_eq!(peaks[9], 99.0);
    }

    #[test]
    fn computes_peaks_from_a_generated_wav() {
        // WAV PCM de 1 s con una onda senoidal, generado en memoria.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tema.wav");
        write_sine_wav(&path, 44100, 440.0);
        let waveform = compute(&path).unwrap();
        assert_eq!(waveform.peaks.len(), PEAKS);
        assert!(waveform.peaks.iter().any(|peak| *peak > 0));
        assert!(waveform.duration_ms > 900);
    }

    fn write_sine_wav(path: &Path, rate: u32, frequency: f64) {
        use std::io::Write;
        let samples: Vec<i16> = (0..rate)
            .map(|i| {
                (12000.0 * (2.0 * std::f64::consts::PI * frequency * i as f64 / rate as f64).sin())
                    as i16
            })
            .collect();
        let data_len = (samples.len() * 2) as u32;
        let mut file = File::create(path).unwrap();
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data_len).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt ").unwrap();
        file.write_all(&16u32.to_le_bytes()).unwrap();
        file.write_all(&1u16.to_le_bytes()).unwrap();
        file.write_all(&1u16.to_le_bytes()).unwrap();
        file.write_all(&rate.to_le_bytes()).unwrap();
        file.write_all(&(rate * 2).to_le_bytes()).unwrap();
        file.write_all(&2u16.to_le_bytes()).unwrap();
        file.write_all(&16u16.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data_len.to_le_bytes()).unwrap();
        for sample in samples {
            file.write_all(&sample.to_le_bytes()).unwrap();
        }
    }
}
