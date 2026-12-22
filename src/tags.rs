//! Metadatos, carátulas y letras incrustadas.
//!
//! La lectura de etiquetas comunes usa `lofty`. Las letras `SYLT`, `USLT` y
//! `TXXX` de MP3 se extraen directamente de los frames ID3v2 porque `lofty`
//! no expone los frames sincronizados a través de la etiqueta genérica.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::prelude::{Accessor, ItemKey};

use crate::storage;

/// Tamaño máximo de la etiqueta ID3v2 que se inspecciona en memoria.
const MAX_ID3_TAG: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricsSource {
    Id3Sylt,
    Id3Uslt,
    Id3Txxx,
    EmbeddedTag,
    #[default]
    None,
}

impl LyricsSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Id3Sylt => "id3_sylt",
            Self::Id3Uslt => "id3_uslt",
            Self::Id3Txxx => "id3_txxx",
            Self::EmbeddedTag => "embedded_tag",
            Self::None => "none",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TrackTags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub duration_ms: u64,
    pub has_lyrics: bool,
    pub lyrics_source: LyricsSource,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct LyricLine {
    /// Marca de tiempo en milisegundos (solo letras sincronizadas).
    pub timestamp_ms: Option<u64>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Lyrics {
    pub source: String,
    pub synced: bool,
    pub lines: Vec<LyricLine>,
}

impl Lyrics {
    pub fn empty() -> Self {
        Self {
            source: LyricsSource::None.as_str().to_string(),
            synced: false,
            lines: Vec::new(),
        }
    }
}

/// Lee las etiquetas comunes (título, artista, álbum, género, duración y si
/// hay letra) sin cargar el audio completo.
pub fn read_tags(path: &Path) -> TrackTags {
    let mut tags = TrackTags::default();
    let Ok(tagged) = lofty::read_from_path(path) else {
        return tags;
    };

    tags.duration_ms = tagged.properties().duration().as_millis() as u64;

    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
        tags.title = tag
            .title()
            .map(|value| value.trim().to_string())
            .filter(|v| !v.is_empty());
        tags.artist = tag
            .artist()
            .map(|value| value.trim().to_string())
            .filter(|v| !v.is_empty());
        tags.album = tag
            .album()
            .map(|value| value.trim().to_string())
            .filter(|v| !v.is_empty());
        tags.genre = tag
            .genre()
            .map(|value| value.trim().to_string())
            .filter(|v| !v.is_empty());
        if tag.get_string(&ItemKey::Lyrics).is_some() {
            tags.has_lyrics = true;
            tags.lyrics_source = LyricsSource::EmbeddedTag;
        }
    }

    // Las letras sincronizadas solo viven en frames ID3v2: se comprueban
    // aparte para poder priorizarlas en el índice.
    if let Some(id3) = read_id3_lyrics(path) {
        tags.has_lyrics = true;
        tags.lyrics_source = id3.source;
    }

    tags
}

/// Devuelve la letra incrustada con la prioridad del Plan:
/// `SYLT` → `USLT` → `TXXX` → etiqueta genérica.
pub fn read_lyrics(path: &Path) -> Lyrics {
    if let Some(id3) = read_id3_lyrics(path) {
        return Lyrics {
            source: id3.source.as_str().to_string(),
            synced: id3.synced,
            lines: id3.lines,
        };
    }

    let Ok(tagged) = lofty::read_from_path(path) else {
        return Lyrics::empty();
    };
    let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) else {
        return Lyrics::empty();
    };
    let Some(text) = tag.get_string(&ItemKey::Lyrics) else {
        return Lyrics::empty();
    };
    let lines = text
        .lines()
        .map(|line| LyricLine {
            timestamp_ms: None,
            text: line.trim_end().to_string(),
        })
        .collect::<Vec<_>>();
    if lines.is_empty() {
        return Lyrics::empty();
    }
    Lyrics {
        source: LyricsSource::EmbeddedTag.as_str().to_string(),
        synced: false,
        lines,
    }
}

/// Extrae la carátula incrustada a la caché (una por ruta y fecha de
/// modificación). Devuelve la ruta del archivo cacheado.
pub fn extract_cover(path: &Path, covers_dir: &Path) -> Option<PathBuf> {
    let metadata = fs::metadata(path).ok()?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let key = format!("{:?}:{}:{}", path, metadata.len(), modified);

    let tagged = lofty::read_from_path(path).ok()?;
    let picture = tagged
        .tags()
        .iter()
        .find_map(|tag| tag.pictures().first())?;

    let extension = match picture
        .mime_type()
        .map(|mime| mime.as_str().to_string())
        .unwrap_or_default()
        .as_str()
    {
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        _ => "jpg",
    };
    let file = covers_dir.join(format!("{}.{extension}", storage::stable_hash(&key)));
    if file.is_file() {
        return Some(file);
    }
    storage::atomic_write_bytes(&file, picture.data()).ok()?;
    Some(file)
}

/// Tamaño máximo (px) de las miniaturas de carátula que sirve la interfaz.
pub const COVER_THUMB_SIZE: u32 = 200;

/// Genera (si hace falta) una miniatura JPEG de una carátula cacheada.
///
/// Las carátulas incrustadas suelen ser imágenes grandes; servir el original
/// para cada tarjeta de artista multiplicaría la memoria del WebView. La
/// miniatura se guarda junto al original con el sufijo `-t<size>`.
pub fn cover_thumbnail(cover: &Path, covers_dir: &Path) -> Option<PathBuf> {
    let stem = cover.file_stem()?.to_string_lossy().to_string();
    let thumb = covers_dir.join(format!("{stem}-t{COVER_THUMB_SIZE}.jpg"));
    if thumb.is_file() {
        return Some(thumb);
    }

    let image = image::open(cover).ok()?;
    let thumbnail = image.thumbnail(COVER_THUMB_SIZE, COVER_THUMB_SIZE);
    let tmp = covers_dir.join(format!(
        ".{stem}-t{COVER_THUMB_SIZE}.tmp-{}",
        std::process::id()
    ));
    let result = (|| -> Option<()> {
        let file = fs::File::create(&tmp).ok()?;
        let mut writer = std::io::BufWriter::new(file);
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, 80);
        thumbnail.write_with_encoder(encoder).ok()?;
        fs::rename(&tmp, &thumb).ok()?;
        Some(())
    })();
    if result.is_none() {
        let _ = fs::remove_file(&tmp);
        return None;
    }
    Some(thumb)
}

/// Escribe las etiquetas indicadas en el archivo (solo las que vengan).
/// Devuelve un error legible si el formato no admite escritura.
pub fn write_tags(
    path: &Path,
    title: Option<&str>,
    artist: Option<&str>,
    album: Option<&str>,
    genre: Option<&str>,
    lyrics: Option<&str>,
) -> Result<(), String> {
    let mut tagged = lofty::read_from_path(path).map_err(|error| error.to_string())?;
    let tag_type = tagged.primary_tag_type();
    if tagged.primary_tag_mut().is_none() {
        tagged.insert_tag(lofty::tag::Tag::new(tag_type));
    }
    let tag = tagged
        .primary_tag_mut()
        .ok_or_else(|| "el archivo no admite etiquetas".to_string())?;
    if let Some(title) = title {
        tag.set_title(title.to_string());
    }
    if let Some(artist) = artist {
        tag.set_artist(artist.to_string());
    }
    if let Some(album) = album {
        tag.set_album(album.to_string());
    }
    if let Some(genre) = genre {
        tag.set_genre(genre.to_string());
    }
    if let Some(lyrics) = lyrics {
        if lyrics.trim().is_empty() {
            tag.remove_key(&lofty::prelude::ItemKey::Lyrics);
        } else {
            tag.insert_text(lofty::prelude::ItemKey::Lyrics, lyrics.to_string());
        }
    }
    tagged
        .save_to_path(path, lofty::config::WriteOptions::default())
        .map_err(|error| error.to_string())
}

/// Añade (o quita) la carátula incrustada del archivo.
pub fn write_cover(path: &Path, image: Option<&Path>) -> Result<(), String> {
    let mut tagged = lofty::read_from_path(path).map_err(|error| error.to_string())?;
    let tag_type = tagged.primary_tag_type();
    if tagged.primary_tag_mut().is_none() {
        tagged.insert_tag(lofty::tag::Tag::new(tag_type));
    }
    let tag = tagged
        .primary_tag_mut()
        .ok_or_else(|| "el archivo no admite etiquetas".to_string())?;
    match image {
        Some(image) => {
            let data = fs::read(image).map_err(|error| error.to_string())?;
            let mime = match image
                .extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_lowercase)
                .as_deref()
            {
                Some("png") => lofty::picture::MimeType::Png,
                Some("gif") => lofty::picture::MimeType::from_str("image/gif"),
                Some("webp") => lofty::picture::MimeType::from_str("image/webp"),
                _ => lofty::picture::MimeType::Jpeg,
            };
            let picture = lofty::picture::Picture::new_unchecked(
                lofty::picture::PictureType::CoverFront,
                Some(mime),
                None,
                data,
            );
            tag.remove_picture_type(lofty::picture::PictureType::CoverFront);
            tag.push_picture(picture);
        }
        None => tag.remove_picture_type(lofty::picture::PictureType::CoverFront),
    }
    tagged
        .save_to_path(path, lofty::config::WriteOptions::default())
        .map_err(|error| error.to_string())
}

/// Indica si el archivo tiene alguna carátula incrustada.
pub fn has_cover(path: &Path) -> bool {
    lofty::read_from_path(path)
        .map(|tagged| tagged.tags().iter().any(|tag| !tag.pictures().is_empty()))
        .unwrap_or(false)
}

struct Id3Lyrics {
    source: LyricsSource,
    synced: bool,
    lines: Vec<LyricLine>,
}

/// Lee la etiqueta ID3v2 de un archivo y extrae sus letras.
fn read_id3_lyrics(path: &Path) -> Option<Id3Lyrics> {
    let mut file = fs::File::open(path).ok()?;
    let mut header = [0u8; 10];
    file.read_exact(&mut header).ok()?;
    if &header[0..3] != b"ID3" {
        return None;
    }
    let major = header[3];
    if !(3..=4).contains(&major) {
        return None;
    }
    let size = synchsafe_u32(&header[6..10]) as usize;
    if size == 0 || size > MAX_ID3_TAG {
        return None;
    }
    let mut body = vec![0u8; size];
    file.seek(SeekFrom::Start(10)).ok()?;
    file.read_exact(&mut body).ok()?;

    let mut sylt: Option<Vec<LyricLine>> = None;
    let mut uslt: Option<String> = None;
    let mut txxx: Option<String> = None;
    let mut txxx_fallback: Option<String> = None;

    let mut offset = 0usize;
    while offset + 10 <= body.len() {
        let id = &body[offset..offset + 4];
        if id[0] == 0 {
            break; // relleno
        }
        let frame_size = if major == 4 {
            synchsafe_u32(&body[offset + 4..offset + 8]) as usize
        } else {
            u32::from_be_bytes([
                body[offset + 4],
                body[offset + 5],
                body[offset + 6],
                body[offset + 7],
            ]) as usize
        };
        if frame_size == 0 || offset + 10 + frame_size > body.len() {
            break;
        }
        let payload = &body[offset + 10..offset + 10 + frame_size];

        match id {
            b"SYLT" if sylt.is_none() => sylt = parse_sylt(payload),
            b"USLT" if uslt.is_none() => uslt = parse_language_text(payload),
            b"TXXX" => {
                if let Some((description, text)) = parse_txxx(payload) {
                    // Distintos programas usan descripciones diferentes para
                    // la letra plana dentro de un TXXX.
                    let description = description.to_ascii_uppercase();
                    match description.as_str() {
                        "LYRICS" | "SYNCEDLYRICS" if txxx.is_none() => txxx = Some(text),
                        "USLT" | "UNSYNCEDLYRICS" | "LYRIC" if txxx_fallback.is_none() => {
                            txxx_fallback = Some(text);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        offset += 10 + frame_size;
    }

    if let Some(lines) = sylt.filter(|lines| !lines.is_empty()) {
        return Some(Id3Lyrics {
            source: LyricsSource::Id3Sylt,
            synced: true,
            lines,
        });
    }
    if let Some(text) = uslt.filter(|text| !text.trim().is_empty()) {
        return Some(Id3Lyrics {
            source: LyricsSource::Id3Uslt,
            synced: false,
            lines: plain_lines(&text),
        });
    }
    if let Some(text) = txxx
        .or(txxx_fallback)
        .filter(|text| !text.trim().is_empty())
    {
        return Some(Id3Lyrics {
            source: LyricsSource::Id3Txxx,
            synced: false,
            lines: plain_lines(&text),
        });
    }
    None
}

fn plain_lines(text: &str) -> Vec<LyricLine> {
    text.lines()
        .map(|line| LyricLine {
            timestamp_ms: None,
            text: line.trim_end_matches('\0').trim_end().to_string(),
        })
        .collect()
}

fn parse_sylt(payload: &[u8]) -> Option<Vec<LyricLine>> {
    if payload.len() < 6 {
        return None;
    }
    let encoding = payload[0];
    let timestamp_format = payload[4];
    let content_type = payload[5];
    if content_type != 1 {
        return None; // solo letras
    }
    let mut rest = &payload[6..];
    // Descripción terminada en nulo según la codificación.
    rest = skip_terminated(rest, encoding)?;
    if timestamp_format != 2 {
        // Timestamps en frames MPEG: no se pueden convertir sin el bitrate.
        return None;
    }

    let mut lines = Vec::new();
    while !rest.is_empty() {
        let (text, remaining) = split_terminated(rest, encoding)?;
        if remaining.len() < 4 {
            break;
        }
        let timestamp =
            u32::from_be_bytes([remaining[0], remaining[1], remaining[2], remaining[3]]);
        rest = &remaining[4..];
        let text = text.trim_end_matches('\0').trim().to_string();
        if !text.is_empty() {
            lines.push(LyricLine {
                timestamp_ms: Some(u64::from(timestamp)),
                text,
            });
        }
    }
    Some(lines)
}

fn parse_language_text(payload: &[u8]) -> Option<String> {
    if payload.len() < 4 {
        return None;
    }
    let encoding = payload[0];
    let mut rest = &payload[4..]; // encoding + idioma
    rest = skip_terminated(rest, encoding)?; // descripción
    Some(decode_text(rest, encoding))
}

fn parse_txxx(payload: &[u8]) -> Option<(String, String)> {
    if payload.is_empty() {
        return None;
    }
    let encoding = payload[0];
    let rest = &payload[1..];
    let (description, remaining) = split_terminated(rest, encoding)?;
    Some((description, decode_text(remaining, encoding)))
}

fn skip_terminated(data: &[u8], encoding: u8) -> Option<&[u8]> {
    split_terminated(data, encoding).map(|(_, rest)| rest)
}

/// Separa una cadena terminada en nulo (1 byte para latin1/utf8, 2 para
/// utf16) y devuelve el texto decodificado con el resto de bytes.
fn split_terminated(data: &[u8], encoding: u8) -> Option<(String, &[u8])> {
    let utf16 = encoding == 1 || encoding == 2;
    let mut index = 0usize;
    if utf16 {
        while index + 1 < data.len() {
            if data[index] == 0 && data[index + 1] == 0 {
                return Some((decode_text(&data[..index], encoding), &data[index + 2..]));
            }
            index += 2;
        }
        None
    } else {
        while index < data.len() {
            if data[index] == 0 {
                return Some((decode_text(&data[..index], encoding), &data[index + 1..]));
            }
            index += 1;
        }
        None
    }
}

fn decode_text(data: &[u8], encoding: u8) -> String {
    match encoding {
        0 => data.iter().map(|byte| char::from(*byte)).collect(),
        1 => {
            // UTF-16 con BOM
            if data.len() >= 2 {
                if data[0] == 0xFF && data[1] == 0xFE {
                    return decode_utf16(&data[2..], true);
                }
                if data[0] == 0xFE && data[1] == 0xFF {
                    return decode_utf16(&data[2..], false);
                }
            }
            decode_utf16(data, true)
        }
        2 => decode_utf16(data, false),
        _ => String::from_utf8_lossy(data).to_string(),
    }
}

fn decode_utf16(data: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

fn synchsafe_u32(bytes: &[u8]) -> u32 {
    ((u32::from(bytes[0]) & 0x7f) << 21)
        | ((u32::from(bytes[1]) & 0x7f) << 14)
        | ((u32::from(bytes[2]) & 0x7f) << 7)
        | (u32::from(bytes[3]) & 0x7f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synchsafe_sizes() {
        assert_eq!(synchsafe_u32(&[0, 0, 0, 10]), 10);
        assert_eq!(synchsafe_u32(&[0, 0, 1, 0]), 128);
        assert_eq!(synchsafe_u32(&[0, 1, 0, 0]), 16384);
    }

    #[test]
    fn decodes_latin1_and_utf16() {
        assert_eq!(decode_text(b"caf\xe9", 0), "café");
        assert_eq!(decode_text(&[0xFF, 0xFE, b'h', 0, b'i', 0], 1), "hi");
        assert_eq!(decode_text(&[0, b'h', 0, b'i'], 2), "hi");
    }

    #[test]
    fn reads_id3_lyrics_from_a_synthetic_tag() {
        // SYLT: encoding latin1, idioma "spa", formato ms, tipo letra,
        // descripción vacía, "hola" + 1000 ms, "mundo" + 2500 ms.
        let mut sylt = vec![0u8, b's', b'p', b'a', 2, 1, 0];
        sylt.extend_from_slice(b"hola\0");
        sylt.extend_from_slice(&1000u32.to_be_bytes());
        sylt.extend_from_slice(b"mundo\0");
        sylt.extend_from_slice(&2500u32.to_be_bytes());

        let mut frame = Vec::new();
        frame.extend_from_slice(b"SYLT");
        frame.extend_from_slice(&(sylt.len() as u32).to_be_bytes());
        frame.extend_from_slice(&[0, 0]);
        frame.extend_from_slice(&sylt);

        let mut tag = Vec::new();
        tag.extend_from_slice(b"ID3\x03\x00\x00");
        tag.extend_from_slice(&synchsafe_bytes(frame.len() as u32));
        tag.extend_from_slice(&frame);

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cancion.mp3");
        std::fs::write(&path, tag).unwrap();

        let lyrics = read_id3_lyrics(&path).unwrap();
        assert_eq!(lyrics.source, LyricsSource::Id3Sylt);
        assert!(lyrics.synced);
        assert_eq!(
            lyrics.lines,
            vec![
                LyricLine {
                    timestamp_ms: Some(1000),
                    text: "hola".to_string()
                },
                LyricLine {
                    timestamp_ms: Some(2500),
                    text: "mundo".to_string()
                }
            ]
        );
    }

    fn synchsafe_bytes(value: u32) -> [u8; 4] {
        [
            ((value >> 21) & 0x7f) as u8,
            ((value >> 14) & 0x7f) as u8,
            ((value >> 7) & 0x7f) as u8,
            (value & 0x7f) as u8,
        ]
    }

    #[test]
    fn accepts_txxx_with_uslt_description() {
        // Descripción "USLT": es lo que escribe ffmpeg para -metadata lyrics=.
        let text = "Primera linea\nSegunda linea";
        let mut payload = vec![0u8];
        payload.extend_from_slice(b"USLT\0");
        payload.extend_from_slice(text.as_bytes());

        let mut frame = Vec::new();
        frame.extend_from_slice(b"TXXX");
        frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&[0, 0]);
        frame.extend_from_slice(&payload);

        let mut tag = Vec::new();
        tag.extend_from_slice(b"ID3\x03\x00\x00");
        tag.extend_from_slice(&synchsafe_bytes(frame.len() as u32));
        tag.extend_from_slice(&frame);

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cancion.mp3");
        std::fs::write(&path, tag).unwrap();

        let lyrics = read_id3_lyrics(&path).unwrap();
        assert_eq!(lyrics.source, LyricsSource::Id3Txxx);
        assert!(!lyrics.synced);
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(lyrics.lines[0].text, "Primera linea");
    }
}
