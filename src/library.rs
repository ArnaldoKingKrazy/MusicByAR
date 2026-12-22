//! Escaneo de la biblioteca con la estructura estricta del Plan:
//! `Musica/<Género>/<Artista>[/<Álbum o CD>...]/archivo.mp3`.
//!
//! Las subcarpetas dentro de un artista (álbumes, CDs, singles) se recorren
//! de forma recursiva y todas sus pistas se asignan al mismo artista.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use walkdir::{DirEntry, WalkDir};

use crate::paths::AppPaths;
use crate::storage;
use crate::tags::{self, LyricsSource};

/// Extensiones de audio soportadas por el escaneo.
pub const AUDIO_EXTENSIONS: &[&str] = &["mp3", "flac", "ogg", "opus", "m4a", "wav", "aac", "webm"];

pub const INDEX_VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Genre {
    pub id: String,
    pub name: String,
    pub artist_count: usize,
    pub track_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub genre_id: String,
    pub path: String,
    pub track_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    #[serde(default)]
    pub artist_id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub genre: String,
    pub duration_ms: u64,
    pub has_lyrics: bool,
    pub lyrics_source: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryIndex {
    pub root: PathBuf,
    pub genres: Vec<Genre>,
    pub artists: Vec<Artist>,
    pub tracks: Vec<Track>,
}

/// Progreso de un escaneo, para la notificación de carga de la interfaz.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScanProgress {
    pub files: u64,
    pub artists: usize,
    pub genres: usize,
}

impl LibraryIndex {
    pub fn artists_for(&self, genre_id: Option<&str>) -> Vec<&Artist> {
        self.artists
            .iter()
            .filter(|artist| match genre_id {
                Some(id) => artist.genre_id == id,
                None => true,
            })
            .collect()
    }

    pub fn tracks_for_artist(&self, artist_id: &str) -> Vec<&Track> {
        self.tracks
            .iter()
            .filter(|track| track.artist_id == artist_id)
            .collect()
    }

    pub fn track_by_path(&self, path: &str) -> Option<&Track> {
        self.tracks.iter().find(|track| track.path == path)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MetadataEntry {
    pub size: u64,
    pub mtime_ms: u64,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub duration_ms: u64,
    pub has_lyrics: bool,
    pub lyrics_source: LyricsSource,
}

impl MetadataEntry {
    fn matches(&self, size: u64, mtime_ms: u64) -> bool {
        self.size == size && self.mtime_ms == mtime_ms
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct MetadataIndex {
    pub version: u32,
    pub entries: HashMap<String, MetadataEntry>,
}

impl Default for MetadataIndex {
    fn default() -> Self {
        Self {
            version: INDEX_VERSION,
            entries: HashMap::new(),
        }
    }
}

/// Poda el índice quitando entradas de archivos que ya no existen.
pub fn prune_index(index: &mut MetadataIndex) -> bool {
    let before = index.entries.len();
    index.entries.retain(|path, _| Path::new(path).exists());
    index.entries.len() != before
}

pub fn load_index(paths: &AppPaths) -> MetadataIndex {
    match storage::read_json::<MetadataIndex>(&paths.metadata_index_file()) {
        // Una versión distinta invalida el índice: la caché es regenerable.
        Ok(Some(index)) if index.version == INDEX_VERSION => index,
        // La caché es regenerable: si está corrupta se descarta sin avisar.
        _ => MetadataIndex::default(),
    }
}

pub fn save_index(paths: &AppPaths, index: &MetadataIndex) -> io::Result<()> {
    storage::atomic_write_json(&paths.metadata_index_file(), index)
}

/// Última biblioteca completa: se usa para pintar la interfaz al instante
/// mientras el escaneo de arranque se ejecuta en segundo plano. Hay una
/// entrada por carpeta raíz, así cambiar de biblioteca no obliga a reescanear.
pub fn load_cached(paths: &AppPaths, root: &Path) -> Option<LibraryIndex> {
    let file = cache_file(paths, root);
    storage::read_json(&file)
        .ok()
        .flatten()
        .filter(|library: &LibraryIndex| library.root == root)
}

pub fn save_cached(paths: &AppPaths, library: &LibraryIndex) -> io::Result<()> {
    storage::atomic_write_json(&cache_file(paths, &library.root), library)
}

fn cache_file(paths: &AppPaths, root: &Path) -> PathBuf {
    paths.libraries_dir().join(format!(
        "{}.json",
        storage::stable_hash(&root.to_string_lossy())
    ))
}

/// Escanea la carpeta raíz respetando la jerarquía del Plan y reutilizando
/// el índice para los archivos que no cambiaron de tamaño ni de fecha.
pub fn scan(root: &Path, index: &mut MetadataIndex) -> io::Result<LibraryIndex> {
    scan_with_progress(root, index, |_, _| {})
}

/// Igual que [`scan`], pero avisa periódicamente con el estado parcial para
/// que la interfaz pueda ir mostrando la música mientras se carga.
///
/// Se recorre toda la carpeta: la estructura `Género/Artista` se usa para
/// agrupar cuando existe, y los archivos sueltos caen en «Sin género» /
/// «Sin artista» en lugar de ignorarse.
pub fn scan_with_progress(
    root: &Path,
    index: &mut MetadataIndex,
    mut on_progress: impl FnMut(&LibraryIndex, ScanProgress),
) -> io::Result<LibraryIndex> {
    if !root.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("la carpeta raíz no existe: {}", root.display()),
        ));
    }

    let mut library = LibraryIndex {
        root: root.to_path_buf(),
        ..LibraryIndex::default()
    };
    let mut seen: HashSet<String> = HashSet::new();
    let mut artist_positions: HashMap<String, usize> = HashMap::new();
    let mut genre_positions: HashMap<String, usize> = HashMap::new();
    let mut files = 0u64;

    for entry in WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| !is_hidden(entry))
        .flatten()
    {
        if !entry.file_type().is_file() || !is_audio(&entry) {
            continue;
        }
        let path = entry.path().to_path_buf();
        let path_string = path.to_string_lossy().to_string();
        let relative: Vec<String> = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .components()
            .filter_map(|component| match component {
                Component::Normal(part) => Some(part.to_string_lossy().to_string()),
                _ => None,
            })
            .collect();
        // El último componente es el archivo; el resto, carpetas.
        let folders = &relative[..relative.len().saturating_sub(1)];
        let genre_name = folders
            .first()
            .cloned()
            .unwrap_or_else(|| "Sin género".to_string());
        let (artist_name, artist_folder) = match folders.len() {
            0 => ("Sin artista".to_string(), root.to_path_buf()),
            1 => ("Sin artista".to_string(), root.join(&genre_name)),
            _ => (
                folders[1].clone(),
                root.join(&genre_name).join(&folders[1]),
            ),
        };
        let genre_folder = if folders.is_empty() {
            root.to_path_buf()
        } else {
            root.join(&genre_name)
        };
        let genre_id = id_for("genre", &relative_string(root, &genre_folder));
        let artist_id = id_for("artist", &relative_string(root, &artist_folder));

        let metadata = match fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(_) => continue,
        };
        let size = metadata.len();
        let mtime_ms = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0);

        let entry_meta = match index.entries.get(&path_string) {
            Some(cached) if cached.matches(size, mtime_ms) => cached.clone(),
            _ => {
                let tags = tags::read_tags(&path);
                MetadataEntry {
                    size,
                    mtime_ms,
                    title: tags.title,
                    artist: tags.artist,
                    album: tags.album,
                    genre: tags.genre,
                    duration_ms: tags.duration_ms,
                    has_lyrics: tags.has_lyrics,
                    lyrics_source: tags.lyrics_source,
                }
            }
        };
        index
            .entries
            .insert(path_string.clone(), entry_meta.clone());
        seen.insert(path_string.clone());

        let fallback_title = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_else(|| file_name(&path));
        library.tracks.push(Track {
            id: id_for("track", &relative_string(root, &path)),
            artist_id: artist_id.clone(),
            path: path_string,
            title: entry_meta.title.unwrap_or(fallback_title),
            artist: entry_meta.artist.unwrap_or_else(|| artist_name.clone()),
            album: entry_meta.album,
            genre: genre_name.clone(),
            duration_ms: entry_meta.duration_ms,
            has_lyrics: entry_meta.has_lyrics,
            lyrics_source: entry_meta.lyrics_source.as_str().to_string(),
        });

        ensure_genre(
            &mut library.genres,
            &mut genre_positions,
            &genre_id,
            &genre_name,
        );
        let genre_position = genre_positions[&genre_id];
        match artist_positions.get(&artist_id) {
            Some(&position) => library.artists[position].track_count += 1,
            None => {
                artist_positions.insert(artist_id.clone(), library.artists.len());
                library.artists.push(Artist {
                    id: artist_id,
                    name: artist_name,
                    genre_id: genre_id.clone(),
                    path: artist_folder.to_string_lossy().to_string(),
                    track_count: 1,
                });
                library.genres[genre_position].artist_count += 1;
            }
        }
        library.genres[genre_position].track_count += 1;

        files += 1;
        if files.is_multiple_of(40) {
            on_progress(
                &library,
                ScanProgress {
                    files,
                    artists: library.artists.len(),
                    genres: library.genres.len(),
                },
            );
        }
    }

    library
        .genres
        .sort_by_key(|genre| genre.name.to_lowercase());
    library
        .artists
        .sort_by_key(|artist| artist.name.to_lowercase());
    library.tracks.sort_by(|a, b| a.path.cmp(&b.path));

    // Se descartan solo las entradas de ESTA biblioteca que ya no existen;
    // las de otras bibliotecas se conservan para no reescanearlas.
    index
        .entries
        .retain(|path, _| seen.contains(path) || !Path::new(path).starts_with(root));

    Ok(library)
}

fn ensure_genre(
    genres: &mut Vec<Genre>,
    positions: &mut HashMap<String, usize>,
    id: &str,
    name: &str,
) {
    if !positions.contains_key(id) {
        positions.insert(id.to_string(), genres.len());
        genres.push(Genre {
            id: id.to_string(),
            name: name.to_string(),
            artist_count: 0,
            track_count: 0,
        });
    }
}

fn is_hidden(entry: &impl PathLike) -> bool {
    entry
        .as_path()
        .file_name()
        .map(|name| name.to_string_lossy().starts_with('.'))
        .unwrap_or(false)
}

trait PathLike {
    fn as_path(&self) -> &Path;
}

impl PathLike for PathBuf {
    fn as_path(&self) -> &Path {
        self
    }
}

impl PathLike for DirEntry {
    fn as_path(&self) -> &Path {
        self.path()
    }
}

fn is_audio(entry: &DirEntry) -> bool {
    entry
        .path()
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_lowercase())
        .map(|extension| AUDIO_EXTENSIONS.contains(&extension.as_str()))
        .unwrap_or(false)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn relative_string(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn id_for(kind: &str, relative: &str) -> String {
    storage::stable_hash(&format!("{kind}:{relative}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, b"").unwrap();
    }

    #[test]
    fn groups_nested_album_folders_into_the_same_artist() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Musica");
        touch(&root.join("Rock/Queen/cancion1.mp3"));
        touch(&root.join("Rock/Queen/Album 1/cancion2.flac"));
        touch(&root.join("Rock/Queen/CD1/cancion3.ogg"));
        touch(&root.join("Rock/Queen/.oculto.mp3"));
        touch(&root.join("Rock/Queen/.hidden/cancion4.mp3"));
        touch(&root.join("Pop/Michael Jackson/cancion.mp3"));
        touch(&root.join("Rock/Queen/notas.txt"));

        let mut index = MetadataIndex::default();
        let library = scan(&root, &mut index).unwrap();

        assert_eq!(library.genres.len(), 2);
        assert_eq!(library.artists.len(), 2);
        assert_eq!(library.tracks.len(), 4);

        let queen = library
            .artists
            .iter()
            .find(|artist| artist.name == "Queen")
            .unwrap();
        assert_eq!(queen.track_count, 3);
        assert_eq!(library.tracks_for_artist(&queen.id).len(), 3);

        let rock = library
            .genres
            .iter()
            .find(|genre| genre.name == "Rock")
            .unwrap();
        assert_eq!(rock.artist_count, 1);
        assert_eq!(rock.track_count, 3);
        assert_eq!(library.artists_for(Some(&rock.id)).len(), 1);
        assert_eq!(library.artists_for(None).len(), 2);
    }

    #[test]
    fn reuses_the_index_when_files_do_not_change() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Musica");
        let track = root.join("Jazz/Miles Davis/tema.mp3");
        touch(&track);

        let mut index = MetadataIndex::default();
        let first = scan(&root, &mut index).unwrap();
        let entry = index
            .entries
            .get(&track.to_string_lossy().to_string())
            .unwrap()
            .clone();
        assert_eq!(index.entries.len(), 1);

        // Sin cambios: la entrada se conserva y el resultado es igual.
        let second = scan(&root, &mut index).unwrap();
        assert_eq!(first.tracks, second.tracks);
        let reused = index
            .entries
            .get(&track.to_string_lossy().to_string())
            .unwrap();
        assert_eq!(reused.size, entry.size);
        assert_eq!(reused.mtime_ms, entry.mtime_ms);

        // Al borrar el archivo, la entrada obsoleta desaparece.
        fs::remove_file(&track).unwrap();
        scan(&root, &mut index).unwrap();
        assert!(index.entries.is_empty());
    }

    #[test]
    fn missing_root_is_an_error() {
        let mut index = MetadataIndex::default();
        let result = scan(Path::new("/no/existe/musica"), &mut index);
        assert!(result.is_err());
    }

    #[test]
    fn reports_partial_progress_while_scanning() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Musica");
        for index in 0..30 {
            touch(&root.join(format!("Rock/Queen/tema{index}.mp3")));
        }
        for index in 0..30 {
            touch(&root.join(format!("Jazz/Miles Davis/tema{index}.mp3")));
        }

        let mut index = MetadataIndex::default();
        let mut snapshots: Vec<(usize, usize, usize)> = Vec::new();
        let library = scan_with_progress(&root, &mut index, |partial, progress| {
            snapshots.push((progress.files as usize, progress.artists, progress.genres));
            assert_eq!(partial.tracks.len(), progress.files as usize);
        })
        .unwrap();

        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].0, 40);
        assert_eq!(snapshots[0].1, 2);
        assert_eq!(library.tracks.len(), 60);
    }

    #[test]
    fn scans_loose_files_outside_the_strict_structure() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Musica");
        touch(&root.join("suelta.mp3"));
        touch(&root.join("Rock/otra.mp3"));
        touch(&root.join("Rock/Queen/Album/cancion.mp3"));

        let mut index = MetadataIndex::default();
        let library = scan(&root, &mut index).unwrap();

        assert_eq!(library.tracks.len(), 3);
        // Rock + «Sin género»
        assert_eq!(library.genres.len(), 2);
        assert!(library.genres.iter().any(|genre| genre.name == "Sin género"));
        let queen = library
            .artists
            .iter()
            .find(|artist| artist.name == "Queen")
            .unwrap();
        assert_eq!(library.tracks_for_artist(&queen.id).len(), 1);
        let loose = library
            .artists
            .iter()
            .find(|artist| artist.name == "Sin artista")
            .unwrap();
        assert_eq!(library.tracks_for_artist(&loose.id).len(), 1);
    }
}
