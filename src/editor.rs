//! Editor de audio no destructivo en memoria.
//!
//! El audio vive en el servidor: la interfaz solo recibe los picos de la onda
//! y manda operaciones (recortar, eliminar, fundidos, ganancia…). Al guardar
//! se codifica a WAV, MP3 o FLAC y se copian las etiquetas del original.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use rodio::{Decoder, Source};
use serde::{Deserialize, Serialize};

/// Picos que dibuja la interfaz.
pub const DISPLAY_PEAKS: usize = 480;

#[derive(Clone, Debug, Serialize)]
pub struct EditorInfo {
    pub id: u64,
    pub path: String,
    pub title: String,
    pub duration_ms: u64,
    pub sample_rate: u32,
    pub channels: u16,
    pub peaks: Vec<u8>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub dirty: bool,
}

/// Operaciones que llegan desde la interfaz.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum EditOperation {
    Crop { start_ms: u64, end_ms: u64 },
    Delete { start_ms: u64, end_ms: u64 },
    Silence { start_ms: u64, end_ms: u64 },
    FadeIn { start_ms: u64, end_ms: u64 },
    FadeOut { start_ms: u64, end_ms: u64 },
    Gain { start_ms: u64, end_ms: u64, db: f32 },
    Normalize { start_ms: u64, end_ms: u64 },
    Reverse { start_ms: u64, end_ms: u64 },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveMode {
    Replace,
    SaveAs,
}

/// Inverso de una operación para deshacer (y su propio inverso para rehacer).
enum Inverse {
    Insert { at: usize, data: Vec<f32> },
    Remove { at: usize, len: usize },
    Replace { at: usize, data: Vec<f32> },
    /// Restaura la cabeza y la cola quitadas por un recorte.
    UnCrop { head: Vec<f32>, tail: Vec<f32> },
    /// Vuelve a quitar cabeza y cola (rehacer un recorte).
    Crop { head: usize, tail: usize },
}

pub struct EditorSession {
    pub id: u64,
    pub path: PathBuf,
    pub title: String,
    pub sample_rate: u32,
    pub channels: u16,
    samples: Vec<f32>,
    undo: Vec<Vec<Inverse>>,
    redo: Vec<Vec<Inverse>>,
    dirty: bool,
}

#[derive(Default)]
pub struct EditorSessions {
    next_id: u64,
    sessions: HashMap<u64, EditorSession>,
}

impl EditorSessions {
    pub fn open(&mut self, path: &Path) -> Result<EditorInfo, String> {
        let (samples, sample_rate, channels) = decode(path)?;
        self.next_id += 1;
        let id = self.next_id;
        let title = path
            .file_stem()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        let session = EditorSession {
            id,
            path: path.to_path_buf(),
            title,
            sample_rate,
            channels,
            samples,
            undo: Vec::new(),
            redo: Vec::new(),
            dirty: false,
        };
        let info = session.info(DISPLAY_PEAKS);
        self.sessions.insert(id, session);
        Ok(info)
    }

    pub fn get(&self, id: u64) -> Option<&EditorSession> {
        self.sessions.get(&id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut EditorSession> {
        self.sessions.get_mut(&id)
    }

    pub fn close(&mut self, id: u64) {
        self.sessions.remove(&id);
    }
}

impl EditorSession {
    pub fn info(&self, peaks: usize) -> EditorInfo {
        EditorInfo {
            id: self.id,
            path: self.path.to_string_lossy().to_string(),
            title: self.title.clone(),
            duration_ms: self.duration_ms(),
            sample_rate: self.sample_rate,
            channels: self.channels,
            peaks: self.peaks(peaks),
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            dirty: self.dirty,
        }
    }

    pub fn duration_ms(&self) -> u64 {
        let frames = self.samples.len() / self.channels.max(1) as usize;
        (frames as u64 * 1000) / u64::from(self.sample_rate.max(1))
    }

    /// Picos normalizados 0..=255 para dibujar la onda.
    pub fn peaks(&self, length: usize) -> Vec<u8> {
        let length = length.clamp(16, 8000);
        let channels = self.channels.max(1) as usize;
        let frames = self.samples.len() / channels;
        if frames == 0 {
            return Vec::new();
        }
        let mut peaks = Vec::with_capacity(length);
        for index in 0..length {
            let start = index * frames / length;
            let end = (((index + 1) * frames) / length)
                .max(start + 1)
                .min(frames);
            let mut maximum = 0.0f32;
            for frame in start..end {
                for channel in 0..channels {
                    let value = self.samples[frame * channels + channel].abs();
                    if value > maximum {
                        maximum = value;
                    }
                }
            }
            peaks.push((maximum.min(1.0) * 255.0).round() as u8);
        }
        peaks
    }

    /// Índices de muestra de un rango en milisegundos.
    fn range(&self, start_ms: u64, end_ms: u64) -> (usize, usize) {
        let per_ms = u64::from(self.sample_rate) * u64::from(self.channels) / 1000;
        let start = (start_ms * per_ms) as usize;
        let end = (end_ms * per_ms) as usize;
        (start.min(self.samples.len()), end.min(self.samples.len()))
    }

    pub fn apply(&mut self, operation: EditOperation) -> Result<EditorInfo, String> {
        let mut inverses = Vec::new();
        match operation {
            EditOperation::Crop { start_ms, end_ms } => {
                let (start, end) = self.range(start_ms, end_ms);
                if start >= end {
                    return Err("la selección está vacía".to_string());
                }
                let tail: Vec<f32> = self.samples.split_off(end);
                let head: Vec<f32> = self.samples.drain(0..start).collect();
                inverses.push(Inverse::UnCrop { head, tail });
            }
            EditOperation::Delete { start_ms, end_ms } => {
                let (start, end) = self.range(start_ms, end_ms);
                if start >= end {
                    return Err("la selección está vacía".to_string());
                }
                let removed: Vec<f32> = self.samples.drain(start..end).collect();
                inverses.push(Inverse::Insert {
                    at: start,
                    data: removed,
                });
            }
            EditOperation::Silence { start_ms, end_ms } => {
                let (start, end) = self.range(start_ms, end_ms);
                let original = self.samples[start..end].to_vec();
                for sample in &mut self.samples[start..end] {
                    *sample = 0.0;
                }
                inverses.push(Inverse::Replace {
                    at: start,
                    data: original,
                });
            }
            EditOperation::FadeIn { start_ms, end_ms } => {
                let (start, end) = self.range(start_ms, end_ms);
                let original = self.samples[start..end].to_vec();
                let length = end.saturating_sub(start).max(1) as f32;
                for (offset, sample) in self.samples[start..end].iter_mut().enumerate() {
                    *sample *= offset as f32 / length;
                }
                inverses.push(Inverse::Replace {
                    at: start,
                    data: original,
                });
            }
            EditOperation::FadeOut { start_ms, end_ms } => {
                let (start, end) = self.range(start_ms, end_ms);
                let original = self.samples[start..end].to_vec();
                let length = end.saturating_sub(start).max(1) as f32;
                for (offset, sample) in self.samples[start..end].iter_mut().enumerate() {
                    *sample *= 1.0 - offset as f32 / length;
                }
                inverses.push(Inverse::Replace {
                    at: start,
                    data: original,
                });
            }
            EditOperation::Gain { start_ms, end_ms, db } => {
                let (start, end) = self.range(start_ms, end_ms);
                let original = self.samples[start..end].to_vec();
                let factor = 10f32.powf(db.clamp(-40.0, 40.0) / 20.0);
                for sample in &mut self.samples[start..end] {
                    *sample = (*sample * factor).clamp(-1.0, 1.0);
                }
                inverses.push(Inverse::Replace {
                    at: start,
                    data: original,
                });
            }
            EditOperation::Normalize { start_ms, end_ms } => {
                let (start, end) = self.range(start_ms, end_ms);
                let original = self.samples[start..end].to_vec();
                let maximum = original
                    .iter()
                    .fold(0.0f32, |max, sample| max.max(sample.abs()));
                if maximum > 0.0 {
                    let factor = 1.0 / maximum;
                    for sample in &mut self.samples[start..end] {
                        *sample = (*sample * factor).clamp(-1.0, 1.0);
                    }
                }
                inverses.push(Inverse::Replace {
                    at: start,
                    data: original,
                });
            }
            EditOperation::Reverse { start_ms, end_ms } => {
                let (start, end) = self.range(start_ms, end_ms);
                let original = self.samples[start..end].to_vec();
                self.samples[start..end].reverse();
                inverses.push(Inverse::Replace {
                    at: start,
                    data: original,
                });
            }
        }
        self.undo.push(inverses);
        self.redo.clear();
        self.dirty = true;
        Ok(self.info(DISPLAY_PEAKS))
    }

    pub fn undo(&mut self) -> EditorInfo {
        if let Some(step) = self.undo.pop() {
            let mut redo_step = Vec::new();
            for inverse in step.into_iter().rev() {
                redo_step.push(apply_inverse(&mut self.samples, inverse));
            }
            self.redo.push(redo_step);
            self.dirty = true;
        }
        self.info(DISPLAY_PEAKS)
    }

    pub fn redo(&mut self) -> EditorInfo {
        if let Some(step) = self.redo.pop() {
            let mut undo_step = Vec::new();
            for inverse in step.into_iter().rev() {
                undo_step.push(apply_inverse(&mut self.samples, inverse));
            }
            self.undo.push(undo_step);
            self.dirty = true;
        }
        self.info(DISPLAY_PEAKS)
    }

    /// Muestras para previsualizar (todo o una selección).
    pub fn preview_samples(&self, start_ms: Option<u64>, end_ms: Option<u64>) -> (Vec<f32>, u32, u16) {
        let (start, end) = match (start_ms, end_ms) {
            (Some(start), Some(end)) => self.range(start, end),
            _ => (0, self.samples.len()),
        };
        (
            self.samples[start.min(end)..end].to_vec(),
            self.sample_rate,
            self.channels,
        )
    }

    /// Guarda el resultado y devuelve la ruta escrita.
    pub fn save(
        &mut self,
        mode: SaveMode,
        path: Option<&Path>,
        format: Option<&str>,
    ) -> Result<PathBuf, String> {
        let destination = match mode {
            SaveMode::Replace => self.path.clone(),
            SaveMode::SaveAs => path
                .ok_or_else(|| "falta la ruta de destino".to_string())?
                .to_path_buf(),
        };
        let format = format
            .map(|value| value.to_lowercase())
            .or_else(|| {
                destination
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .map(|extension| extension.to_lowercase())
            })
            .unwrap_or_else(|| "wav".to_string());

        let bytes = match format.as_str() {
            "mp3" => mp3_bytes(&self.samples, self.sample_rate, self.channels)?,
            "flac" => flac_bytes(&self.samples, self.sample_rate, self.channels)?,
            _ => wav_bytes(&self.samples, self.sample_rate, self.channels),
        };

        // Copia de seguridad y escritura atómica.
        if destination.exists() {
            let backup = destination.with_extension(format!(
                "{}.bak",
                destination
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .unwrap_or("audio")
            ));
            let _ = std::fs::copy(&destination, backup);
        }
        crate::storage::atomic_write_bytes(&destination, &bytes)
            .map_err(|error| error.to_string())?;
        copy_tags(&self.path, &destination)?;
        self.dirty = false;
        Ok(destination)
    }
}

/// Aplica un inverso y devuelve el inverso del inverso (para rehacer).
fn apply_inverse(samples: &mut Vec<f32>, inverse: Inverse) -> Inverse {
    match inverse {
        Inverse::Insert { at, data } => {
            let length = data.len();
            samples.splice(at..at, data);
            Inverse::Remove { at, len: length }
        }
        Inverse::Remove { at, len } => {
            let removed: Vec<f32> = samples.drain(at..(at + len).min(samples.len())).collect();
            Inverse::Insert { at, data: removed }
        }
        Inverse::Replace { at, data } => {
            let end = (at + data.len()).min(samples.len());
            let previous = samples[at..end].to_vec();
            samples[at..end].clone_from_slice(&data[..end - at]);
            Inverse::Replace {
                at,
                data: previous,
            }
        }
        Inverse::UnCrop { head, tail } => {
            let head_length = head.len();
            let tail_length = tail.len();
            samples.splice(0..0, head);
            samples.extend(tail);
            Inverse::Crop {
                head: head_length,
                tail: tail_length,
            }
        }
        Inverse::Crop { head, tail } => {
            let head_data: Vec<f32> = samples.drain(0..head.min(samples.len())).collect();
            let tail_start = samples.len().saturating_sub(tail);
            let tail_data: Vec<f32> = samples.split_off(tail_start);
            Inverse::UnCrop {
                head: head_data,
                tail: tail_data,
            }
        }
    }
}

fn decode(path: &Path) -> Result<(Vec<f32>, u32, u16), String> {
    let file = File::open(path).map_err(|error| format!("no se pudo abrir: {error}"))?;
    let decoder =
        Decoder::try_from(file).map_err(|error| format!("formato no soportado: {error}"))?;
    let sample_rate = decoder.sample_rate();
    let channels = decoder.channels();
    let samples: Vec<f32> = decoder.collect();
    Ok((samples, sample_rate, channels))
}

fn to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * 32767.0) as i16
}

fn wav_bytes(samples: &[f32], sample_rate: u32, channels: u16) -> Vec<u8> {
    let data_len = samples.len() * 2;
    let mut output = Vec::with_capacity(44 + data_len);
    output.extend_from_slice(b"RIFF");
    output.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    output.extend_from_slice(b"WAVEfmt ");
    output.extend_from_slice(&16u32.to_le_bytes());
    output.extend_from_slice(&1u16.to_le_bytes());
    output.extend_from_slice(&channels.to_le_bytes());
    output.extend_from_slice(&sample_rate.to_le_bytes());
    output.extend_from_slice(&(sample_rate * u32::from(channels) * 2).to_le_bytes());
    output.extend_from_slice(&(channels * 2).to_le_bytes());
    output.extend_from_slice(&16u16.to_le_bytes());
    output.extend_from_slice(b"data");
    output.extend_from_slice(&(data_len as u32).to_le_bytes());
    for sample in samples {
        output.extend_from_slice(&to_i16(*sample).to_le_bytes());
    }
    output
}

fn mp3_bytes(samples: &[f32], sample_rate: u32, channels: u16) -> Result<Vec<u8>, String> {
    use mp3lame_encoder::{
        Bitrate, Builder, DualPcm, FlushNoGap, MonoPcm, Quality,
    };
    let mut builder = Builder::new().ok_or("no se pudo crear el codificador MP3")?;
    builder
        .set_num_channels(channels.min(2) as u8)
        .map_err(|error| format!("{error:?}"))?;
    builder
        .set_sample_rate(sample_rate)
        .map_err(|error| format!("{error:?}"))?;
    builder
        .set_brate(Bitrate::Kbps192)
        .map_err(|error| format!("{error:?}"))?;
    builder
        .set_quality(Quality::Best)
        .map_err(|error| format!("{error:?}"))?;
    let mut encoder = builder.build().map_err(|error| format!("{error:?}"))?;

    let mut output = Vec::new();
    // LAME escribe en la capacidad libre del Vec: hay que reservarla o
    // escribe fuera de memoria (el README lo exige).
    let frames = if channels == 1 {
        samples.len()
    } else {
        samples.len() / 2
    };
    output.reserve(mp3lame_encoder::max_required_buffer_size(frames));
    if channels == 1 {
        let mono: Vec<i16> = samples.iter().map(|sample| to_i16(*sample)).collect();
        encoder
            .encode_to_vec(MonoPcm(&mono), &mut output)
            .map_err(|error| format!("{error:?}"))?;
    } else {
        let stereo = samples.as_chunks::<2>().0;
        let left: Vec<i16> = stereo.iter().map(|pair| to_i16(pair[0])).collect();
        let right: Vec<i16> = stereo.iter().map(|pair| to_i16(pair[1])).collect();
        encoder
            .encode_to_vec(DualPcm { left: &left, right: &right }, &mut output)
            .map_err(|error| format!("{error:?}"))?;
    }
    output.reserve(7200);
    encoder
        .flush_to_vec::<FlushNoGap>(&mut output)
        .map_err(|error| format!("{error:?}"))?;
    Ok(output)
}

fn flac_bytes(samples: &[f32], sample_rate: u32, channels: u16) -> Result<Vec<u8>, String> {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;

    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|error| format!("{error:?}"))?;
    let interleaved: Vec<i32> = samples
        .iter()
        .map(|sample| i32::from(to_i16(*sample)))
        .collect();
    let source = flacenc::source::MemSource::from_samples(
        &interleaved,
        channels as usize,
        16,
        sample_rate as usize,
    );
    let stream = flacenc::encode_with_fixed_block_size(&config, source, 4096)
        .map_err(|error| format!("{error:?}"))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|error| format!("{error:?}"))?;
    Ok(sink.as_slice().to_vec())
}

/// Copia etiquetas y carátulas del original al archivo nuevo.
fn copy_tags(from: &Path, to: &Path) -> Result<(), String> {
    use lofty::file::AudioFile;
    use lofty::prelude::{Accessor, ItemKey, TaggedFileExt};

    let source = lofty::read_from_path(from).map_err(|error| error.to_string())?;
    let Some(source_tag) = source.primary_tag().or_else(|| source.first_tag()) else {
        return Ok(());
    };
    let mut target = lofty::read_from_path(to).map_err(|error| error.to_string())?;
    let tag_type = target.primary_tag_type();
    if target.primary_tag_mut().is_none() {
        target.insert_tag(lofty::tag::Tag::new(tag_type));
    }
    let tag = target
        .primary_tag_mut()
        .ok_or_else(|| "el archivo de destino no admite etiquetas".to_string())?;
    if let Some(value) = source_tag.title() {
        tag.set_title(value.to_string());
    }
    if let Some(value) = source_tag.artist() {
        tag.set_artist(value.to_string());
    }
    if let Some(value) = source_tag.album() {
        tag.set_album(value.to_string());
    }
    if let Some(value) = source_tag.genre() {
        tag.set_genre(value.to_string());
    }
    if let Some(value) = source_tag.get_string(&ItemKey::Lyrics) {
        tag.insert_text(ItemKey::Lyrics, value.to_string());
    }
    for picture in source_tag.pictures() {
        tag.push_picture(picture.clone());
    }
    target
        .save_to_path(to, lofty::config::WriteOptions::default())
        .map_err(|error| error.to_string())
}
