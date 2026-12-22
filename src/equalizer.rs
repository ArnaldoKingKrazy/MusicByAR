//! Ecualizador gráfico de 5 bandas aplicado como una fuente de `rodio`.
//!
//! Cada banda es un filtro biquad de pico. Los ajustes viven en un
//! `EqHandle` compartido: los sliders de la interfaz los cambian y la fuente
//! en reproducción los aplica en el siguiente bloque, sin cortar el audio.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rodio::{ChannelCount, SampleRate, Source};
use serde::{Deserialize, Serialize};

pub const BAND_FREQUENCIES: [f32; 5] = [60.0, 230.0, 910.0, 3600.0, 14000.0];
pub const MAX_GAIN_DB: f32 = 12.0;

const Q: f32 = 1.1;
/// Cada cuántos samples se releen los ajustes compartidos.
const SYNC_INTERVAL: usize = 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EqualizerSettings {
    pub enabled: bool,
    pub gains: [f32; 5],
    /// Si el panel quedó abierto o cerrado en la interfaz.
    pub panel_open: bool,
}

impl Default for EqualizerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            gains: [0.0; 5],
            panel_open: false,
        }
    }
}

impl EqualizerSettings {
    /// Limita las ganancias al rango seguro y descarta NaN.
    pub fn sanitized(mut self) -> Self {
        for gain in &mut self.gains {
            *gain = if gain.is_finite() {
                gain.clamp(-MAX_GAIN_DB, MAX_GAIN_DB)
            } else {
                0.0
            };
        }
        self
    }
}

/// Preset propio del ecualizador guardado por el usuario.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: String,
    #[serde(default)]
    pub gains: [f32; 5],
}

impl EqPreset {
    pub fn sanitized(mut self) -> Self {
        self.name = self.name.trim().chars().take(40).collect();
        for gain in &mut self.gains {
            *gain = if gain.is_finite() {
                gain.clamp(-MAX_GAIN_DB, MAX_GAIN_DB)
            } else {
                0.0
            };
        }
        self
    }
}

/// Acceso compartido a los ajustes del ecualizador (interfaz ↔ audio).
#[derive(Clone)]
pub struct EqHandle {
    inner: Arc<Mutex<EqualizerSettings>>,
}

impl EqHandle {
    pub fn new(settings: EqualizerSettings) -> Self {
        Self {
            inner: Arc::new(Mutex::new(settings.sanitized())),
        }
    }

    pub fn set(&self, settings: EqualizerSettings) {
        if let Ok(mut guard) = self.inner.lock() {
            *guard = settings.sanitized();
        }
    }

    pub fn snapshot(&self) -> EqualizerSettings {
        self.inner
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    /// Coeficientes de un filtro de pico (peaking EQ) en dB.
    fn set_peaking(&mut self, sample_rate: f32, frequency: f32, gain_db: f32) {
        let a = 10f32.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * frequency / sample_rate;
        let alpha = w0.sin() / (2.0 * Q);
        let cos = w0.cos();
        let a0 = 1.0 + alpha / a;
        self.b0 = (1.0 + alpha * a) / a0;
        self.b1 = (-2.0 * cos) / a0;
        self.b2 = (1.0 - alpha * a) / a0;
        self.a1 = (-2.0 * cos) / a0;
        self.a2 = (1.0 - alpha / a) / a0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

/// Fuente que ecualiza las muestras de otra fuente.
pub struct Equalized<S> {
    input: S,
    shared: EqHandle,
    /// Un juego de filtros por canal.
    filters: Vec<[Biquad; 5]>,
    channels: usize,
    channel: usize,
    since_sync: usize,
    sample_rate: u32,
    enabled: bool,
    gains: [f32; 5],
}

impl<S: Source<Item = f32>> Equalized<S> {
    pub fn new(input: S, shared: EqHandle) -> Self {
        let channels = input.channels().max(1) as usize;
        let sample_rate = input.sample_rate();
        let settings = shared.snapshot();
        let mut equalized = Self {
            input,
            shared,
            filters: vec![[Biquad::default(); 5]; channels],
            channels,
            channel: 0,
            since_sync: 0,
            sample_rate,
            enabled: settings.enabled,
            gains: settings.gains,
        };
        equalized.update_coefficients();
        equalized
    }

    fn update_coefficients(&mut self) {
        for channel in &mut self.filters {
            for (band, filter) in channel.iter_mut().enumerate() {
                filter.set_peaking(
                    self.sample_rate as f32,
                    BAND_FREQUENCIES[band],
                    self.gains[band],
                );
            }
        }
    }

    fn sync(&mut self) {
        let settings = self.shared.snapshot();
        if settings.enabled != self.enabled || settings.gains != self.gains {
            self.enabled = settings.enabled;
            self.gains = settings.gains;
            self.update_coefficients();
        }
    }
}

impl<S: Source<Item = f32>> Iterator for Equalized<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let sample = self.input.next()?;
        if self.since_sync >= SYNC_INTERVAL {
            self.since_sync = 0;
            self.sync();
        }
        self.since_sync += 1;

        let channel = self.channel;
        self.channel = (self.channel + 1) % self.channels;
        if !self.enabled {
            return Some(sample);
        }
        let mut value = sample;
        for filter in &mut self.filters[channel] {
            value = filter.process(value);
        }
        Some(value)
    }
}

impl<S: Source<Item = f32>> Source for Equalized<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.input.current_span_len()
    }

    fn channels(&self) -> ChannelCount {
        self.input.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.input.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.input.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.input.try_seek(pos)?;
        // Tras un salto, el estado de los filtros ya no es válido.
        for channel in &mut self.filters {
            for filter in channel {
                filter.reset();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::source::SineWave;

    fn collect(equalized: Equalized<SineWave>, count: usize) -> Vec<f32> {
        equalized.take(count).collect()
    }

    #[test]
    fn zero_gain_is_identity() {
        let reference: Vec<f32> = SineWave::new(440.0).take(4096).collect();
        let handle = EqHandle::new(EqualizerSettings {
            enabled: true,
            gains: [0.0; 5],
            ..EqualizerSettings::default()
        });
        let processed = collect(Equalized::new(SineWave::new(440.0), handle), 4096);
        for (a, b) in reference.iter().zip(processed.iter()) {
            assert!((a - b).abs() < 5e-3, "{a} != {b}");
        }
    }

    #[test]
    fn band_gain_changes_the_signal() {
        let handle = EqHandle::new(EqualizerSettings {
            enabled: true,
            gains: [12.0, 0.0, 0.0, 0.0, 0.0],
            ..EqualizerSettings::default()
        });
        let processed = collect(Equalized::new(SineWave::new(60.0), handle), 22050);
        let rms = (processed.iter().map(|s| s * s).sum::<f32>() / processed.len() as f32).sqrt();
        assert!(rms > 1.0, "la banda de 60 Hz debería amplificar: rms={rms}");
    }

    #[test]
    fn settings_are_clamped_and_shared() {
        let handle = EqHandle::new(EqualizerSettings::default());
        handle.set(EqualizerSettings {
            enabled: true,
            gains: [99.0, f32::NAN, -99.0, 3.0, 0.0],
            ..EqualizerSettings::default()
        });
        let snapshot = handle.snapshot();
        assert!(snapshot.enabled);
        assert_eq!(snapshot.gains[0], MAX_GAIN_DB);
        assert_eq!(snapshot.gains[1], 0.0);
        assert_eq!(snapshot.gains[2], -MAX_GAIN_DB);
    }

    #[test]
    fn preserves_the_source_shape() {
        let handle = EqHandle::new(EqualizerSettings::default());
        let reference = SineWave::new(440.0);
        let (channels, sample_rate, duration) = (
            reference.channels(),
            reference.sample_rate(),
            reference.total_duration(),
        );
        let equalized = Equalized::new(reference, handle);
        assert_eq!(equalized.channels(), channels);
        assert_eq!(equalized.sample_rate(), sample_rate);
        assert_eq!(equalized.total_duration(), duration);
    }
}
