//! API local sobre Axum (`/api/*`) y estado compartido de la aplicación.

use std::collections::HashMap;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use axum::extract::{Path as UrlPath, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use crate::audio_engine::{PlayerHandle, PlayerPosition, PlayerSnapshot, QueueTrack};
use crate::config::{
    self, ArtistView, BackgroundTheme, BrowseMode, Config, GenreShape, LyricsAlign, SeekStyle,
    Theme,
};
use crate::editor::{self, EditorSessions};
use crate::integration;use crate::equalizer::{EqPreset, EqualizerSettings};
use crate::library::{self, LibraryIndex, MetadataIndex};
use crate::paths::AppPaths;
use crate::storage;
use crate::tags;
use crate::watcher::LibraryWatcher;
use crate::waveform;

/// Estado compartido entre los handlers, el motor de audio y la ventana.
#[derive(Clone)]
pub struct AppState {
    pub paths: AppPaths,
    pub config: Arc<RwLock<Config>>,
    pub library: Arc<RwLock<LibraryIndex>>,
    pub metadata: Arc<Mutex<MetadataIndex>>,
    pub genres: Arc<RwLock<GenresStore>>,
    pub watcher: Option<Arc<LibraryWatcher>>,
    /// Se incrementa cuando la biblioteca cambia en disco.
    pub revision: Arc<AtomicU64>,
    /// Progreso de la carga de música en curso.
    pub scan: Arc<Mutex<ScanStatus>>,
    /// Carátula elegida por artista (`artist_covers.json`).
    pub artist_covers: Arc<Mutex<ArtistCoversStore>>,
    /// Listas de carátulas disponibles y elegida, cacheadas en memoria.
    pub cover_cache: Arc<Mutex<ArtistCoverCache>>,
    /// Limita cuántas carátulas se extraen a la vez del disco.
    pub cover_limits: Arc<Semaphore>,
    /// Sesiones del editor de audio en memoria.
    pub editor: Arc<Mutex<EditorSessions>>,
    /// Carpeta de estáticos resuelta (para instalar el icono de escritorio).
    pub static_dir: PathBuf,
    pub player: PlayerHandle,
    pub warnings: Arc<Vec<String>>,
}

impl AppState {
    /// Construye el estado compartido del servidor.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        paths: AppPaths,
        config: Config,
        library: LibraryIndex,
        metadata: MetadataIndex,
        watcher: Option<Arc<LibraryWatcher>>,
        static_dir: PathBuf,
        player: PlayerHandle,
        warnings: Vec<String>,
    ) -> Self {
        let genres = GenresStore::load(&paths);
        let artist_covers = ArtistCoversStore::load(&paths);
        Self {
            paths,
            config: Arc::new(RwLock::new(config)),
            library: Arc::new(RwLock::new(library)),
            metadata: Arc::new(Mutex::new(metadata)),
            genres: Arc::new(RwLock::new(genres)),
            watcher,
            revision: Arc::new(AtomicU64::new(0)),
            scan: Arc::new(Mutex::new(ScanStatus::default())),
            artist_covers: Arc::new(Mutex::new(artist_covers)),
            cover_cache: Arc::new(Mutex::new(ArtistCoverCache::default())),
            cover_limits: Arc::new(Semaphore::new(2)),
            editor: Arc::new(Mutex::new(EditorSessions::default())),
            static_dir,
            player,
            warnings: Arc::new(warnings),
        }
    }
}

/// Imágenes personalizadas por género (`genres.json`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GenresStore {
    /// id de género → nombre del archivo dentro de `genre_icons/` o
    /// `builtin:<clave>` para un icono del pack.
    pub icons: HashMap<String, String>,
    /// id de género → color del icono (`#rrggbb`).
    pub colors: HashMap<String, String>,
    /// id de género → color de fondo (`#rrggbb`).
    pub backgrounds: HashMap<String, String>,
}

impl GenresStore {
    pub fn load(paths: &AppPaths) -> Self {
        storage::read_json(&paths.genres_file())
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &AppPaths) -> io::Result<()> {
        storage::atomic_write_json(&paths.genres_file(), self)
    }
}

/// Iconos por defecto que la interfaz ofrece para un género.
/// Debe coincidir con el mapa `GENRE_ICONS` de `static/app.js`.
pub const BUILTIN_GENRE_ICONS: &[&str] = &[
    "note", "guitar", "piano", "mic", "drums", "headphones", "sax", "trumpet", "violin", "banjo",
    "vinyl", "fire", "wave", "cassette", "radio", "bolt", "heart", "star",
];

/// Acepta los iconos del pack y las letras del alfabeto (`letter:a`…).
fn valid_builtin_icon(key: &str) -> bool {
    BUILTIN_GENRE_ICONS.contains(&key)
        || key
            .strip_prefix("letter:")
            .map(|letter| {
                letter.len() == 1 && letter.chars().all(|c| c.is_ascii_alphabetic())
            })
            .unwrap_or(false)
}

/// Carátula elegida por artista (`artist_covers.json`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtistCoversStore {
    /// id de artista → nombre del archivo de carátula dentro de `covers/`.
    pub covers: HashMap<String, String>,
}

impl ArtistCoversStore {
    pub fn load(paths: &AppPaths) -> Self {
        storage::read_json(&paths.artist_covers_file())
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &AppPaths) -> io::Result<()> {
        storage::atomic_write_json(&paths.artist_covers_file(), self)
    }
}

/// Caché en memoria de carátulas por artista: la de la tarjeta y la lista
/// completa de opciones (se reconstruye al reescanear la biblioteca).
#[derive(Default)]
pub struct ArtistCoverCache {
    cards: HashMap<String, Option<String>>,
    lists: HashMap<String, Vec<String>>,
}

impl ArtistCoverCache {
    /// Descarta lo cacheado tras un reescaneo de la biblioteca.
    pub fn invalidate(&mut self) {
        self.cards.clear();
        self.lists.clear();
    }
}

type ApiResult<T> = Result<T, ApiError>;

pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({ "error": self.message })),
        )
            .into_response()
    }
}

impl From<io::Error> for ApiError {
    fn from(error: io::Error) -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("error de disco: {error}"),
        )
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/bootstrap", get(bootstrap))
        .route("/config/root", put(set_root))
        .route("/config/root/pick", post(pick_root))
        .route("/config/roots", post(add_root).delete(remove_root))
        .route("/config/roots/pick", post(pick_root_add))
        .route("/config/preferences", put(set_preferences))
        .route("/open-folder", post(open_folder))
        .route("/window/size", post(set_window_size))
        .route(
            "/system/integration",
            get(integration_status)
                .post(integration_enable)
                .delete(integration_disable),
        )
        .route("/library/genres", get(genres))
        .route("/library/revision", get(library_revision))
        .route("/library/scan-status", get(scan_status))
        .route(
            "/library/genres/{id}/icon",
            get(genre_icon)
                .post(set_genre_icon)
                .delete(remove_genre_icon),
        )
        .route("/library/genres/{id}/icon/pick", post(pick_genre_icon))
        .route("/library/artists", get(artists))
        .route("/library/albums", get(albums))
        .route("/library/tracks", get(tracks))
        .route("/library/recent", get(recent_tracks))
        .route("/library/artists/{id}/tracks", get(artist_tracks))
        .route(
            "/library/artists/{id}/cover",
            get(artist_cover).put(set_artist_cover),
        )
        .route("/library/artists/{id}/covers", get(artist_covers))
        .route("/track/lyrics", get(track_lyrics))
        .route("/track/cover", get(track_cover).delete(remove_track_cover))
        .route("/track/cover/pick", post(pick_track_cover))
        .route("/track/waveform", get(track_waveform))
        .route("/track/info", get(track_info).put(update_track_info))
        .route("/track/delete", post(delete_track))
        .route("/editor/open", post(editor_open))
        .route("/editor/{id}", get(editor_info))
        .route("/editor/{id}/peaks", get(editor_peaks))
        .route("/editor/{id}/apply", post(editor_apply))
        .route("/editor/{id}/undo", post(editor_undo))
        .route("/editor/{id}/redo", post(editor_redo))
        .route("/editor/{id}/preview", post(editor_preview))
        .route("/editor/{id}/stop", post(editor_stop))
        .route("/editor/{id}/save", post(editor_save))
        .route("/editor/{id}/save-as/pick", post(editor_pick_path))
        .route("/editor/{id}/cancel", post(editor_cancel))
        .route("/player/state", get(player_state))
        .route("/player/position", get(player_position))
        .route("/player/open", post(player_open))
        .route("/open-files/pick", post(open_files_pick))
        .route("/player/queue", post(player_queue))
        .route("/player/control", post(player_control))
        .route("/player/seek", post(player_seek))
        .route("/player/volume", post(player_volume))
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "app": "MusicByAR",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

#[derive(Serialize)]
struct GenreDto {
    id: String,
    name: String,
    artist_count: usize,
    track_count: usize,
    icon_url: Option<String>,
    /// Clave de icono por defecto (`note`, `guitar`…) cuando no hay imagen.
    icon_builtin: Option<String>,
    /// Color de fondo del icono por defecto.
    icon_color: Option<String>,
    /// Color de fondo del círculo.
    icon_background: Option<String>,
}

fn genre_dto(genre: &library::Genre, store: &GenresStore) -> GenreDto {
    let (icon_url, icon_builtin) = match store.icons.get(&genre.id) {
        Some(value) if value.starts_with("builtin:") => {
            (None, Some(value["builtin:".len()..].to_string()))
        }
        Some(value) => {
            let file = value.strip_prefix("file:").unwrap_or(value);
            (
                Some(format!(
                    "/api/library/genres/{}/icon?v={}",
                    genre.id,
                    storage::stable_hash(file)
                )),
                None,
            )
        }
        None => (None, None),
    };
    let icon_color = if icon_builtin.is_some() {
        store.colors.get(&genre.id).cloned()
    } else {
        None
    };
    let icon_background = if icon_builtin.is_some() {
        store.backgrounds.get(&genre.id).cloned()
    } else {
        None
    };
    GenreDto {
        id: genre.id.clone(),
        name: genre.name.clone(),
        artist_count: genre.artist_count,
        track_count: genre.track_count,
        icon_url,
        icon_builtin,
        icon_color,
        icon_background,
    }
}

fn genres_with_icons(state: &AppState) -> Vec<GenreDto> {
    let library = state.library.read().expect("library lock");
    let store = state.genres.read().expect("genres lock");
    library
        .genres
        .iter()
        .map(|genre| genre_dto(genre, &store))
        .collect()
}

#[derive(Serialize)]
struct Bootstrap {
    config: Config,
    root_exists: bool,
    genres: Vec<GenreDto>,
    artists: Vec<library::Artist>,
    player: PlayerSnapshot,
    scan: ScanStatus,
    version: String,
    warnings: Vec<String>,
}

async fn bootstrap(State(state): State<AppState>) -> Json<Bootstrap> {
    let scan = state.scan.lock().expect("scan lock").clone();
    let config = state.config.read().expect("config lock").clone();
    let root_exists = config
        .root_folder
        .as_deref()
        .map(Path::is_dir)
        .unwrap_or(false);
    let artists = state.library.read().expect("library lock").artists.clone();
    Json(Bootstrap {
        config,
        root_exists,
        genres: genres_with_icons(&state),
        artists,
        player: state.player.snapshot(),
        scan,
        version: env!("CARGO_PKG_VERSION").to_string(),
        warnings: state.warnings.as_ref().clone(),
    })
}

#[derive(Deserialize)]
struct RootRequest {
    path: String,
}

async fn set_root(
    State(state): State<AppState>,
    Json(request): Json<RootRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let path = PathBuf::from(request.path.trim());
    apply_root(&state, path.clone())?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "scanning": true,
        "path": path,
    })))
}

async fn pick_root(State(state): State<AppState>) -> ApiResult<Json<serde_json::Value>> {
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Elige la carpeta Musica")
            .pick_folder()
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    let Some(path) = picked else {
        return Ok(Json(serde_json::json!({ "cancelled": true })));
    };
    apply_root(&state, path.clone())?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "scanning": true,
        "path": path,
    })))
}

/// Añade una carpeta de música a la lista de bibliotecas.
async fn add_root(
    State(state): State<AppState>,
    Json(request): Json<RootRequest>,
) -> ApiResult<Json<Config>> {
    let path = PathBuf::from(request.path.trim());
    if !path.is_dir() {
        return Err(ApiError::bad_request(format!(
            "la carpeta no existe o no es un directorio: {}",
            path.display()
        )));
    }
    let mut config = state.config.write().expect("config lock");
    if !config.root_folders.contains(&path) {
        config.root_folders.push(path);
    }
    config::save(&state.paths, &config)?;
    Ok(Json(config.clone()))
}

/// Elige con el diálogo nativo una carpeta y la añade a la lista.
async fn pick_root_add(State(state): State<AppState>) -> ApiResult<Json<serde_json::Value>> {
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Añadir carpeta de música")
            .pick_folder()
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let Some(path) = picked else {
        return Ok(Json(serde_json::json!({ "cancelled": true })));
    };
    if !path.is_dir() {
        return Err(ApiError::bad_request("la carpeta elegida no existe"));
    }
    let config = {
        let mut config = state.config.write().expect("config lock");
        if !config.root_folders.contains(&path) {
            config.root_folders.push(path);
        }
        config::save(&state.paths, &config)?;
        config.clone()
    };
    serde_json::to_value(config)
        .map(Json)
        .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
}

/// Quita una carpeta de la lista; si era la activa pasa a la siguiente.
async fn remove_root(
    State(state): State<AppState>,
    Json(request): Json<RootRequest>,
) -> ApiResult<Json<Config>> {
    let path = PathBuf::from(request.path.trim());
    let (was_active, next_active) = {
        let mut config = state.config.write().expect("config lock");
        config.root_folders.retain(|root| root != &path);
        let was_active = config.root_folder.as_deref() == Some(path.as_path());
        if was_active {
            config.root_folder = config.root_folders.first().cloned();
        }
        config::save(&state.paths, &config)?;
        (was_active, config.root_folder.clone())
    };
    if was_active {
        match next_active {
            Some(root) => apply_root(&state, root)?,
            None => {
                *state.library.write().expect("library lock") = LibraryIndex::default();
                state.revision.fetch_add(1, Ordering::SeqCst);
            }
        }
    }
    let config = state.config.read().expect("config lock").clone();
    Ok(Json(config))
}

/// Guarda la carpeta raíz, ajusta el vigilante y lanza el escaneo en segundo
/// plano: la respuesta vuelve de inmediato y el progreso se consulta en
/// `/api/library/scan-status`.
pub(crate) fn apply_root(state: &AppState, path: PathBuf) -> ApiResult<()> {    if !path.is_dir() {
        return Err(ApiError::bad_request(format!(
            "la carpeta no existe o no es un directorio: {}",
            path.display()
        )));
    }
    // No se guarda una carpeta nueva si hay una carga en curso: dejaría la
    // configuración apuntando a otra raíz que la del escaneo activo.
    let scanning = state.scan.lock().expect("scan lock").scanning;
    if scanning {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "ya hay una carga de música en curso; espera a que termine",
        ));
    }
    {
        let mut config = state.config.write().expect("config lock");
        config.root_folder = Some(path.clone());
        config.first_run_completed = true;
        if !config.root_folders.contains(&path) {
            config.root_folders.push(path.clone());
        }
        config::save(&state.paths, &config)?;
    }
    if let Some(watcher) = &state.watcher {
        watcher.sync_roots(std::slice::from_ref(&path));
    }
    start_scan(state, path)
}

/// Estado de la carga de música que ve la interfaz.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ScanStatus {
    pub scanning: bool,
    pub finished: bool,
    pub files: u64,
    pub tracks: usize,
    pub artists: usize,
    pub genres: usize,
    pub error: Option<String>,
}

pub fn start_scan(state: &AppState, root: PathBuf) -> ApiResult<()> {
    {
        let mut scan = state.scan.lock().expect("scan lock");
        if scan.scanning {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "ya hay una carga de música en curso",
            ));
        }
        *scan = ScanStatus {
            scanning: true,
            ..ScanStatus::default()
        };
    }

    let state = state.clone();
    tokio::spawn(async move {
        let library_handle = Arc::clone(&state.library);
        let metadata = Arc::clone(&state.metadata);
        let paths = state.paths.clone();
        let cache_paths = state.paths.clone();
        let revision = Arc::clone(&state.revision);
        let scan_state = Arc::clone(&state.scan);
        let cover_cache = Arc::clone(&state.cover_cache);
        let progress_scan = Arc::clone(&scan_state);
        let progress_library = Arc::clone(&library_handle);
        let progress_revision = Arc::clone(&revision);

        let result = tokio::task::spawn_blocking(move || {
            let mut index = metadata.lock().expect("metadata lock");
            let mut last_publish = std::time::Instant::now();
            let outcome = library::scan_with_progress(&root, &mut index, |partial, progress| {
                if let Ok(mut scan) = progress_scan.lock() {
                    scan.files = progress.files;
                    scan.tracks = partial.tracks.len();
                    scan.artists = progress.artists;
                    scan.genres = progress.genres;
                }
                // Publica como mucho cada 400 ms para no saturar la interfaz.
                if last_publish.elapsed() >= std::time::Duration::from_millis(400) {
                    *progress_library.write().expect("library lock") = partial.clone();
                    progress_revision.fetch_add(1, Ordering::SeqCst);
                    last_publish = std::time::Instant::now();
                }
            });
            match outcome {
                Ok(scanned) => {
                    library::save_index(&paths, &index)?;
                    Ok(scanned)
                }
                Err(error) => Err(error),
            }
        })
        .await;

        let final_status = {
            let mut scan = scan_state.lock().expect("scan lock");
            scan.scanning = false;
            scan.finished = true;
            match &result {
                Ok(Ok(scanned)) => {
                    scan.files = scanned.tracks.len() as u64;
                    scan.tracks = scanned.tracks.len();
                    scan.artists = scanned.artists.len();
                    scan.genres = scanned.genres.len();
                }
                Ok(Err(error)) => scan.error = Some(error.to_string()),
                Err(error) => scan.error = Some(error.to_string()),
            }
            scan.clone()
        };

        if let Ok(Ok(scanned)) = result {
            let _ = library::save_cached(&cache_paths, &scanned);
            *library_handle.write().expect("library lock") = scanned;
            cover_cache
                .lock()
                .expect("cover cache")
                .invalidate();
            revision.fetch_add(1, Ordering::SeqCst);
        } else if let Some(error) = final_status.error {
            eprintln!("Error al cargar la música: {error}");
        }
    });
    Ok(())
}

#[derive(Deserialize)]
struct PreferencesRequest {
    theme: Option<Theme>,
    accent: Option<String>,
    sections: Option<config::Sections>,
    seek_style: Option<SeekStyle>,
    artist_view: Option<ArtistView>,
    browse_mode: Option<BrowseMode>,
    equalizer: Option<EqualizerSettings>,
    layout: Option<HashMap<String, u32>>,
    volume_open: Option<bool>,
    remember_session: Option<bool>,
    lyrics_font_size: Option<u32>,
    lyrics_align: Option<LyricsAlign>,
    lyrics_glow: Option<bool>,
    crossfade_ms: Option<u32>,
    player_compact: Option<bool>,
    time_remaining: Option<bool>,
    eq_presets: Option<Vec<EqPreset>>,
    genre_shape: Option<GenreShape>,
    shortcuts: Option<HashMap<String, String>>,
    background_theme: Option<BackgroundTheme>,
}

async fn set_preferences(
    State(state): State<AppState>,
    Json(request): Json<PreferencesRequest>,
) -> ApiResult<Json<Config>> {
    let mut config = state.config.write().expect("config lock");
    if let Some(theme) = request.theme {
        config.theme = theme;
    }
    if let Some(accent) = request.accent {
        if accent.len() == 7 && accent.starts_with('#') {
            config.accent = accent;
        } else {
            return Err(ApiError::bad_request("color de acento no válido"));
        }
    }
    if let Some(sections) = request.sections {
        config.sections = sections;
    }
    if let Some(seek_style) = request.seek_style {
        config.seek_style = seek_style;
    }
    if let Some(artist_view) = request.artist_view {
        config.artist_view = artist_view;
    }
    if let Some(browse_mode) = request.browse_mode {
        config.browse_mode = browse_mode;
    }
    if let Some(equalizer) = request.equalizer {
        let equalizer = equalizer.sanitized();
        config.equalizer = equalizer.clone();
        state.player.set_equalizer(equalizer);
    }
    if let Some(layout) = request.layout {
        config.layout = layout;
    }
    if let Some(volume_open) = request.volume_open {
        config.volume_open = volume_open;
    }
    if let Some(remember_session) = request.remember_session {
        config.remember_session = remember_session;
        if !remember_session {
            // Al desactivarlo se borra la sesión guardada.
            let _ = std::fs::remove_file(state.paths.session_file());
        }
    }
    if let Some(size) = request.lyrics_font_size {
        config.lyrics_font_size = size.clamp(10, 28);
    }
    if let Some(align) = request.lyrics_align {
        config.lyrics_align = align;
    }
    if let Some(glow) = request.lyrics_glow {
        config.lyrics_glow = glow;
    }
    if let Some(crossfade) = request.crossfade_ms {
        config.crossfade_ms = crossfade.min(12_000);
        state.player.set_crossfade(config.crossfade_ms);
    }
    if let Some(compact) = request.player_compact {
        config.player_compact = compact;
    }
    if let Some(remaining) = request.time_remaining {
        config.time_remaining = remaining;
    }
    if let Some(presets) = request.eq_presets {
        config.eq_presets = presets
            .into_iter()
            .map(EqPreset::sanitized)
            .take(20)
            .collect();
    }
    if let Some(shape) = request.genre_shape {
        config.genre_shape = shape;
    }
    if let Some(background) = request.background_theme {
        config.background_theme = background;
    }
    if let Some(shortcuts) = request.shortcuts {
        config.shortcuts = shortcuts;
    }
    config::save(&state.paths, &config)?;
    Ok(Json(config.clone()))
}

#[derive(Deserialize)]
struct OpenFolderRequest {
    path: String,
}

/// Abre el explorador del sistema en la carpeta del archivo (seleccionándolo
/// si el gestor de archivos lo permite).
async fn open_folder(
    State(state): State<AppState>,
    Json(request): Json<OpenFolderRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let target = std::fs::canonicalize(&request.path)
        .map_err(|_| ApiError::not_found("la ruta no existe"))?;
    let root = state
        .config
        .read()
        .expect("config lock")
        .root_folder
        .clone()
        .ok_or_else(|| ApiError::bad_request("no hay carpeta de música configurada"))?;
    let root = std::fs::canonicalize(&root).unwrap_or(root);
    if !target.starts_with(&root) {
        return Err(ApiError::bad_request("la ruta no pertenece a la biblioteca"));
    }

    let folder = if target.is_dir() {
        target.clone()
    } else {
        target
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| target.clone())
    };
    if show_in_file_manager(&target).await.is_err() {
        let _ = Command::new("xdg-open").arg(&folder).spawn();
    }
    Ok(Json(serde_json::json!({ "ok": true, "folder": folder })))
}

/// Selecciona el archivo en el explorador mediante el estándar D-Bus
/// `org.freedesktop.FileManager1.ShowItems` (lo implementan Dolphin,
/// Nautilus, etc.). Si no está disponible, el llamador abre la carpeta.
async fn show_in_file_manager(target: &Path) -> zbus::Result<()> {
    let uri = file_uri(target);
    let connection = zbus::Connection::session().await?;
    connection
        .call_method(
            Some("org.freedesktop.FileManager1"),
            "/org/freedesktop/FileManager1",
            Some("org.freedesktop.FileManager1"),
            "ShowItems",
            &(vec![uri], String::new()),
        )
        .await?;
    Ok(())
}

#[derive(Deserialize)]
struct WindowSizeRequest {
    width: i32,
    height: i32,
    /// Si es true, maximiza en lugar de redimensionar.
    maximize: Option<bool>,
}

/// Redimensiona o maximiza la ventana nativa (mini reproductor / restaurar).
async fn set_window_size(
    Json(request): Json<WindowSizeRequest>,
) -> Json<serde_json::Value> {
    if request.maximize.unwrap_or(false) {
        crate::window::request_maximize();
    } else {
        crate::window::request_size(request.width, request.height);
    }
    Json(serde_json::json!({ "ok": true }))
}

async fn integration_status() -> Json<integration::IntegrationStatus> {
    Json(integration::status())
}

/// Añade «Reproducir con MusicByAR» al sistema (entrada .desktop + icono).
async fn integration_enable(
    State(state): State<AppState>,
) -> ApiResult<Json<integration::IntegrationStatus>> {
    let executable = std::env::current_exe()
        .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let static_dir = state.static_dir.clone();
    let status = tokio::task::spawn_blocking(move || {
        integration::integrate(&static_dir, &executable)
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(status))
}

async fn integration_disable() -> ApiResult<Json<integration::IntegrationStatus>> {
    let status = tokio::task::spawn_blocking(integration::remove)
        .await
        .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(status))
}

/// URI `file://` con el porcentaje mínimo escapado.
fn file_uri(path: &Path) -> String {    let mut uri = String::from("file://");
    for byte in path.as_os_str().as_bytes() {
        match byte {
            b'/' | b'-' | b'_' | b'.' | b'~' => uri.push(*byte as char),
            value if value.is_ascii_alphanumeric() => uri.push(*value as char),
            other => uri.push_str(&format!("%{other:02X}")),
        }
    }
    uri
}

async fn genres(State(state): State<AppState>) -> Json<Vec<GenreDto>> {
    Json(genres_with_icons(&state))
}

#[derive(Serialize)]
struct RevisionResponse {
    revision: u64,
}

/// El frontend consulta esta revisión para refrescar la vista cuando inotify
/// detecta cambios en la biblioteca.
async fn library_revision(State(state): State<AppState>) -> Json<RevisionResponse> {
    Json(RevisionResponse {
        revision: state.revision.load(Ordering::SeqCst),
    })
}

/// Progreso de la carga de música (archivos, artistas y géneros).
async fn scan_status(State(state): State<AppState>) -> Json<ScanStatus> {
    Json(state.scan.lock().expect("scan lock").clone())
}

#[derive(Deserialize)]
struct IconRequest {
    path: Option<String>,
    /// Clave de un icono por defecto (`note`, `guitar`…).
    builtin: Option<String>,
    /// Color del icono (`#rrggbb`).
    color: Option<String>,
    /// Color de fondo (`#rrggbb` o vacío para quitarlo).
    background: Option<String>,
}

fn valid_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Devuelve el archivo de imagen asociado a un valor de `GenresStore::icons`
/// (los iconos por defecto no tienen archivo).
fn icon_file(value: &str) -> Option<&str> {
    if value.starts_with("builtin:") {
        None
    } else {
        Some(value.strip_prefix("file:").unwrap_or(value))
    }
}

async fn set_genre_icon(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<String>,
    Json(request): Json<IconRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if let Some(key) = request.builtin {
        if !valid_builtin_icon(&key) {
            return Err(ApiError::bad_request(format!("icono desconocido: {key}")));
        }
        if let Some(color) = &request.color {
            if !valid_color(color) {
                return Err(ApiError::bad_request("color de icono no válido"));
            }
        }
        if let Some(background) = &request.background {
            if !background.is_empty() && !valid_color(background) {
                return Err(ApiError::bad_request("color de fondo no válido"));
            }
        }
        let mut store = state.genres.write().expect("genres lock");
        let previous = store.icons.insert(id.clone(), format!("builtin:{key}"));
        if let Some(file) = previous.as_deref().and_then(icon_file) {
            let _ = std::fs::remove_file(state.paths.genre_icons_dir().join(file));
        }
        if let Some(color) = request.color {
            store.colors.insert(id.clone(), color);
        }
        if let Some(background) = request.background {
            if background.is_empty() {
                store.backgrounds.remove(&id);
            } else {
                store.backgrounds.insert(id.clone(), background);
            }
        }
        store.save(&state.paths)?;
        return Ok(Json(serde_json::json!({ "ok": true, "builtin": key })));
    }

    let path = request
        .path
        .ok_or_else(|| ApiError::bad_request("falta la imagen o el icono por defecto"))?;
    assign_genre_icon(&state, &id, PathBuf::from(path))?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn pick_genre_icon(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Elige una imagen para el género")
            .add_filter("Imágenes", &["png", "jpg", "jpeg", "webp", "gif"])
            .pick_file()
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    let Some(path) = picked else {
        return Ok(Json(serde_json::json!({ "cancelled": true })));
    };
    let icon_url = assign_genre_icon(&state, &id, path)?;
    Ok(Json(
        serde_json::json!({ "ok": true, "icon_url": icon_url }),
    ))
}

fn assign_genre_icon(
    state: &AppState,
    genre_id: &str,
    source: PathBuf,
) -> ApiResult<Option<String>> {
    if !genre_id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ApiError::bad_request("id de género no válido"));
    }
    if !source.is_file() {
        return Err(ApiError::bad_request(format!(
            "la imagen no existe: {}",
            source.display()
        )));
    }
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_lowercase())
        .filter(|value| matches!(value.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif"))
        .unwrap_or_else(|| "png".to_string());
    let file_name = format!("{}.{extension}", storage::stable_hash(genre_id));
    let destination = state.paths.genre_icons_dir().join(&file_name);
    std::fs::copy(&source, &destination)?;

    let mut store = state.genres.write().expect("genres lock");
    let previous = store
        .icons
        .insert(genre_id.to_string(), format!("file:{file_name}"));
    store.colors.remove(genre_id);
    store.backgrounds.remove(genre_id);
    if let Some(file) = previous.as_deref().and_then(icon_file) {
        if file != file_name {
            let _ = std::fs::remove_file(state.paths.genre_icons_dir().join(file));
        }
    }
    store.save(&state.paths)?;
    Ok(Some(format!(
        "/api/library/genres/{genre_id}/icon?v={}",
        storage::stable_hash(&file_name)
    )))
}

async fn remove_genre_icon(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut store = state.genres.write().expect("genres lock");
    if let Some(value) = store.icons.remove(&id) {
        if let Some(file) = icon_file(&value) {
            let _ = std::fs::remove_file(state.paths.genre_icons_dir().join(file));
        }
        store.colors.remove(&id);
        store.backgrounds.remove(&id);
        store.save(&state.paths)?;
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn genre_icon(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<String>,
) -> ApiResult<Response> {
    let store = state.genres.read().expect("genres lock");
    let file = store
        .icons
        .get(&id)
        .and_then(|value| icon_file(value))
        .ok_or_else(|| ApiError::not_found("el género no tiene imagen"))?
        .to_string();
    drop(store);
    let path = state.paths.genre_icons_dir().join(&file);
    let bytes = std::fs::read(&path)?;
    Ok(([(header::CONTENT_TYPE, mime_for(&path))], bytes).into_response())
}

#[derive(Deserialize)]
struct ArtistFilter {
    genre_id: Option<String>,
}

async fn artists(
    State(state): State<AppState>,
    Query(filter): Query<ArtistFilter>,
) -> Json<Vec<library::Artist>> {
    let library = state.library.read().expect("library lock");
    let list = library
        .artists_for(filter.genre_id.as_deref())
        .into_iter()
        .cloned()
        .collect();
    Json(list)
}

#[derive(Serialize)]
struct AlbumDto {
    id: String,
    name: String,
    artist: String,
    artist_id: String,
    genre_id: String,
    path: String,
    track_count: usize,
    duration_ms: u64,
}

/// Álbumes = carpetas que contienen pistas, agrupadas por artista.
async fn albums(
    State(state): State<AppState>,
    Query(filter): Query<ArtistFilter>,
) -> Json<Vec<AlbumDto>> {
    let library = state.library.read().expect("library lock");
    let mut albums = Vec::new();
    for artist in library.artists_for(filter.genre_id.as_deref()) {
        let mut folders: std::collections::BTreeMap<String, (usize, u64)> =
            std::collections::BTreeMap::new();
        for track in library.tracks_for_artist(&artist.id) {
            let folder = Path::new(&track.path)
                .parent()
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_else(|| track.path.clone());
            let entry = folders.entry(folder).or_insert((0, 0));
            entry.0 += 1;
            entry.1 += track.duration_ms;
        }
        for (folder, (count, duration)) in folders {
            let name = Path::new(&folder)
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| folder.clone());
            albums.push(AlbumDto {
                id: storage::stable_hash(&format!("album:{folder}")),
                name,
                artist: artist.name.clone(),
                artist_id: artist.id.clone(),
                genre_id: artist.genre_id.clone(),
                path: folder,
                track_count: count,
                duration_ms: duration,
            });
        }
    }
    albums.sort_by(|a, b| {
        a.artist
            .to_lowercase()
            .cmp(&b.artist.to_lowercase())
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Json(albums)
}

/// Todas las pistas (opcionalmente de un género).
async fn tracks(
    State(state): State<AppState>,
    Query(filter): Query<ArtistFilter>,
) -> Json<Vec<library::Track>> {
    let library = state.library.read().expect("library lock");
    let genre_name = filter
        .genre_id
        .as_deref()
        .and_then(|id| library.genres.iter().find(|genre| genre.id == id))
        .map(|genre| genre.name.clone());
    let list = library
        .tracks
        .iter()
        .filter(|track| match &genre_name {
            Some(name) => &track.genre == name,
            None => true,
        })
        .cloned()
        .collect();
    Json(list)
}

/// Últimas pistas reproducidas que siguen en la biblioteca.
async fn recent_tracks(State(state): State<AppState>) -> Json<Vec<library::Track>> {
    let recent = state.config.read().expect("config lock").recent.clone();
    let library = state.library.read().expect("library lock");
    let by_path: HashMap<&str, &library::Track> = library
        .tracks
        .iter()
        .map(|track| (track.path.as_str(), track))
        .collect();
    let list = recent
        .iter()
        .filter_map(|path| by_path.get(path.as_str()).map(|track| (*track).clone()))
        .collect();
    Json(list)
}

async fn artist_tracks(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<String>,
) -> Json<Vec<library::Track>> {
    let library = state.library.read().expect("library lock");
    Json(
        library
            .tracks_for_artist(&id)
            .into_iter()
            .cloned()
            .collect(),
    )
}

#[derive(Deserialize)]
struct TrackQuery {
    path: String,
}

/// Solo se sirven archivos que estén en la biblioteca escaneada.
fn authorized_track(state: &AppState, path: &str) -> ApiResult<library::Track> {
    state
        .library
        .read()
        .expect("library lock")
        .track_by_path(path)
        .cloned()
        .ok_or_else(|| ApiError::not_found("la pista no pertenece a la biblioteca"))
}

async fn track_lyrics(
    State(state): State<AppState>,
    Query(query): Query<TrackQuery>,
) -> ApiResult<Json<tags::Lyrics>> {
    let track = authorized_track(&state, &query.path)?;
    Ok(Json(tags::read_lyrics(Path::new(&track.path))))
}

async fn track_cover(
    State(state): State<AppState>,
    Query(query): Query<TrackCoverQuery>,
) -> ApiResult<Response> {
    let track = authorized_track(&state, &query.path)?;
    let covers = state.paths.covers_dir();
    let path = track.path.clone();
    let thumb = matches!(query.thumb.as_deref(), Some("1" | "true" | "yes"));
    let cover = tokio::task::spawn_blocking(move || {
        let cover = tags::extract_cover(Path::new(&path), &covers)?;
        if thumb {
            tags::cover_thumbnail(&cover, &covers)
        } else {
            Some(cover)
        }
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let Some(cover) = cover else {
        return Err(ApiError::not_found("la pista no tiene carátula incrustada"));
    };
    let bytes = std::fs::read(&cover)?;
    Ok(([(header::CONTENT_TYPE, mime_for(&cover))], bytes).into_response())
}

/// Elige una imagen y la incrusta como carátula del archivo.
async fn pick_track_cover(
    State(state): State<AppState>,
    Json(query): Json<TrackQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let track = authorized_track(&state, &query.path)?;
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Elige la carátula")
            .add_filter("Imágenes", &["png", "jpg", "jpeg", "webp", "gif"])
            .pick_file()
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let Some(image) = picked else {
        return Ok(Json(serde_json::json!({ "cancelled": true })));
    };
    let write_path = PathBuf::from(&track.path);
    tokio::task::spawn_blocking(move || tags::write_cover(&write_path, Some(&image)))
        .await
        .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("no se pudo guardar la carátula: {error}"),
            )
        })?;
    state.revision.fetch_add(1, Ordering::SeqCst);
    Ok(Json(serde_json::json!({ "ok": true, "has_cover": true })))
}

/// Quita la carátula incrustada del archivo.
async fn remove_track_cover(
    State(state): State<AppState>,
    Json(query): Json<TrackQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let track = authorized_track(&state, &query.path)?;
    let write_path = PathBuf::from(&track.path);
    tokio::task::spawn_blocking(move || tags::write_cover(&write_path, None))
        .await
        .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("no se pudo quitar la carátula: {error}"),
            )
        })?;
    state.revision.fetch_add(1, Ordering::SeqCst);
    Ok(Json(serde_json::json!({ "ok": true, "has_cover": false })))
}

#[derive(Deserialize)]
struct TrackCoverQuery {
    path: String,
    /// Devuelve la miniatura JPEG en lugar del original (`1`, `true`…).
    thumb: Option<String>,
}

/// Picos de la forma de onda de una pista (para la barra tipo AIMP).
async fn track_waveform(
    State(state): State<AppState>,
    Query(query): Query<TrackQuery>,
) -> ApiResult<Json<waveform::Waveform>> {
    let track = authorized_track(&state, &query.path)?;
    if let Some(cached) = waveform::load_cached(&state.paths, Path::new(&track.path)) {
        return Ok(Json(cached));
    }
    let permit = acquire_cover_permit(&state).await?;
    let paths = state.paths.clone();
    let path = track.path.clone();
    let computed = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        waveform::compute_and_cache(&paths, Path::new(&path))
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    computed
        .map(Json)
        .ok_or_else(|| ApiError::not_found("no se pudo analizar la forma de onda"))
}

/// Información del archivo para la ventana de detalles de la cola.
async fn track_info(
    State(state): State<AppState>,
    Query(query): Query<TrackQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let track = authorized_track(&state, &query.path)?;
    let metadata = std::fs::metadata(&track.path)?;
    let modified_ms = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0);
    Ok(Json(serde_json::json!({
        "id": track.id,
        "path": track.path,
        "title": track.title,
        "artist": track.artist,
        "album": track.album,
        "genre": track.genre,
        "duration_ms": track.duration_ms,
        "has_lyrics": track.has_lyrics,
        "lyrics_source": track.lyrics_source,
        "has_cover": tags::has_cover(Path::new(&track.path)),
        "size": metadata.len(),
        "modified_ms": modified_ms,
    })))
}

#[derive(Deserialize)]
struct UpdateInfoRequest {
    path: String,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    genre: Option<String>,
    lyrics: Option<String>,
}

/// Escribe las etiquetas editadas en el archivo y refresca índice y vista.
async fn update_track_info(
    State(state): State<AppState>,
    Json(request): Json<UpdateInfoRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let track = authorized_track(&state, &request.path)?;
    let title = request.title.map(|value| value.trim().to_string());
    let artist = request.artist.map(|value| value.trim().to_string());
    let album = request.album.map(|value| value.trim().to_string());
    let genre = request.genre.map(|value| value.trim().to_string());
    let lyrics = request.lyrics;
    if title.as_deref().map(str::is_empty).unwrap_or(false) {
        return Err(ApiError::bad_request("el título no puede quedar vacío"));
    }

    let write_path = PathBuf::from(&track.path);
    let (write_title, write_artist, write_album, write_genre, write_lyrics) = (
        title.clone(),
        artist.clone(),
        album.clone(),
        genre.clone(),
        lyrics.clone(),
    );
    // Tras escribir se releen las etiquetas para refrescar letra y metadatos.
    let refreshed = tokio::task::spawn_blocking(move || {
        tags::write_tags(
            &write_path,
            write_title.as_deref(),
            write_artist.as_deref(),
            write_album.as_deref(),
            write_genre.as_deref(),
            write_lyrics.as_deref(),
        )?;
        Ok::<_, String>(tags::read_tags(&write_path))
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
    .map_err(|error| {
        ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("no se pudieron guardar las etiquetas: {error}"),
        )
    })?;

    {
        let mut index = state.metadata.lock().expect("metadata lock");
        if let Some(entry) = index.entries.get_mut(&track.path) {
            if let Some(title) = &title {
                entry.title = Some(title.clone());
            }
            if let Some(artist) = &artist {
                entry.artist = Some(artist.clone());
            }
            if let Some(album) = &album {
                entry.album = Some(album.clone());
            }
            if let Some(genre) = &genre {
                entry.genre = Some(genre.clone());
            }
            entry.has_lyrics = refreshed.has_lyrics;
            entry.lyrics_source = refreshed.lyrics_source;
        }
        library::save_index(&state.paths, &index)?;
    }
    {
        let mut library = state.library.write().expect("library lock");
        if let Some(item) = library
            .tracks
            .iter_mut()
            .find(|item| item.path == track.path)
        {
            if let Some(title) = &title {
                item.title = title.clone();
            }
            if let Some(artist) = &artist {
                item.artist = artist.clone();
            }
            if let Some(album) = &album {
                item.album = Some(album.clone());
            }
            if let Some(genre) = &genre {
                item.genre = genre.clone();
            }
            item.has_lyrics = refreshed.has_lyrics;
            item.lyrics_source = refreshed.lyrics_source.as_str().to_string();
        }
        let _ = library::save_cached(&state.paths, &library);
    }

    // Refleja lo editado en la cola activa (título, artista, álbum, género).
    let queue_title = refreshed
        .title
        .clone()
        .unwrap_or_else(|| track.title.clone());
    let queue_artist = refreshed
        .artist
        .clone()
        .unwrap_or_else(|| track.artist.clone());
    let queue_album = refreshed.album.clone().or_else(|| track.album.clone());
    let queue_genre = refreshed
        .genre
        .clone()
        .unwrap_or_else(|| track.genre.clone());
    state.player.update_track_metadata(
        &track.path,
        &queue_title,
        &queue_artist,
        queue_album.as_deref(),
        &queue_genre,
    );
    state.revision.fetch_add(1, Ordering::SeqCst);
    Ok(Json(serde_json::json!({ "ok": true })))
}

/* ---------- Editor de audio ---------- */

/// Elimina un archivo de la biblioteca (a la papelera del sistema).
async fn delete_track(
    State(state): State<AppState>,
    Json(query): Json<TrackQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let track = authorized_track(&state, &query.path)?;
    let delete_path = PathBuf::from(&track.path);
    tokio::task::spawn_blocking(move || {
        trash::delete(&delete_path).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
    .map_err(|error| {
        ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("no se pudo eliminar el archivo: {error}"),
        )
    })?;

    {
        let mut index = state.metadata.lock().expect("metadata lock");
        index.entries.remove(&track.path);
        let _ = library::save_index(&state.paths, &index);
    }
    {
        let mut library = state.library.write().expect("library lock");
        library.tracks.retain(|item| item.path != track.path);
        let _ = library::save_cached(&state.paths, &library);
    }
    state.revision.fetch_add(1, Ordering::SeqCst);
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
struct EditorApplyRequest {
    operation: editor::EditOperation,
}

#[derive(Deserialize)]
struct EditorPeaksQuery {
    length: Option<usize>,
}

#[derive(Deserialize)]
struct EditorPreviewRequest {
    start_ms: Option<u64>,
    end_ms: Option<u64>,
}

#[derive(Deserialize)]
struct EditorSaveRequest {
    mode: editor::SaveMode,
    path: Option<String>,
    format: Option<String>,
}

/// Ejecuta trabajo del editor en un hilo bloqueante.
async fn run_editor<T, F>(sessions: Arc<Mutex<EditorSessions>>, work: F) -> ApiResult<T>
where
    T: Send + 'static,
    F: FnOnce(&mut EditorSessions) -> Result<T, String> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        let mut guard = sessions.lock().expect("editor lock");
        work(&mut guard)
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
    .map_err(|error| {
        if error == "no existe" {
            ApiError::not_found("esa sesión de edición no existe")
        } else {
            ApiError::new(StatusCode::BAD_REQUEST, error)
        }
    })
}

async fn editor_open(
    State(state): State<AppState>,
    Json(query): Json<TrackQuery>,
) -> ApiResult<Json<editor::EditorInfo>> {
    let track = authorized_track(&state, &query.path)?;
    let path = PathBuf::from(track.path);
    let info = run_editor(Arc::clone(&state.editor), move |sessions| {
        sessions.open(&path)
    })
    .await?;
    Ok(Json(info))
}

async fn editor_info(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<u64>,
) -> ApiResult<Json<editor::EditorInfo>> {
    let sessions = state.editor.lock().expect("editor lock");
    let info = sessions
        .get(id)
        .map(|session| session.info(editor::DISPLAY_PEAKS))
        .ok_or_else(|| ApiError::not_found("esa sesión de edición no existe"))?;
    Ok(Json(info))
}

async fn editor_peaks(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<u64>,
    Query(query): Query<EditorPeaksQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let sessions = state.editor.lock().expect("editor lock");
    let session = sessions
        .get(id)
        .ok_or_else(|| ApiError::not_found("esa sesión de edición no existe"))?;
    Ok(Json(serde_json::json!({
        "peaks": session.peaks(query.length.unwrap_or(editor::DISPLAY_PEAKS)),
    })))
}

async fn editor_apply(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<u64>,
    Json(request): Json<EditorApplyRequest>,
) -> ApiResult<Json<editor::EditorInfo>> {
    let info = run_editor(Arc::clone(&state.editor), move |sessions| {
        let session = sessions.get_mut(id).ok_or_else(|| "no existe".to_string())?;
        session.apply(request.operation)
    })
    .await?;
    Ok(Json(info))
}

async fn editor_undo(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<u64>,
) -> ApiResult<Json<editor::EditorInfo>> {
    let info = run_editor(Arc::clone(&state.editor), move |sessions| {
        let session = sessions.get_mut(id).ok_or_else(|| "no existe".to_string())?;
        Ok(session.undo())
    })
    .await?;
    Ok(Json(info))
}

async fn editor_redo(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<u64>,
) -> ApiResult<Json<editor::EditorInfo>> {
    let info = run_editor(Arc::clone(&state.editor), move |sessions| {
        let session = sessions.get_mut(id).ok_or_else(|| "no existe".to_string())?;
        Ok(session.redo())
    })
    .await?;
    Ok(Json(info))
}

async fn editor_preview(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<u64>,
    Json(request): Json<EditorPreviewRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let (samples, sample_rate, channels) = {
        let sessions = state.editor.lock().expect("editor lock");
        let session = sessions
            .get(id)
            .ok_or_else(|| ApiError::not_found("esa sesión de edición no existe"))?;
        session.preview_samples(request.start_ms, request.end_ms)
    };
    state.player.preview(samples, sample_rate, channels);
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn editor_stop(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.player.stop_preview();
    Json(serde_json::json!({ "ok": true }))
}

async fn editor_save(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<u64>,
    Json(request): Json<EditorSaveRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let path = request.path.map(PathBuf::from);
    let format = request.format;
    let replace = matches!(request.mode, editor::SaveMode::Replace);
    let (written, duration, original) = run_editor(Arc::clone(&state.editor), move |sessions| {
        let session = sessions.get_mut(id).ok_or_else(|| "no existe".to_string())?;
        let original = session.path.clone();
        let written = session.save(request.mode, path.as_deref(), format.as_deref())?;
        Ok((written, session.duration_ms(), original))
    })
    .await?;
    if replace {
        // La cola conoce la nueva duración (la forma de onda se recarga aparte).
        state
            .player
            .update_track_duration(&original.to_string_lossy(), duration);
    }
    state.revision.fetch_add(1, Ordering::SeqCst);
    Ok(Json(serde_json::json!({
        "ok": true,
        "path": written.to_string_lossy(),
    })))
}

async fn editor_pick_path(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<u64>,
) -> ApiResult<Json<serde_json::Value>> {
    let title = {
        let sessions = state.editor.lock().expect("editor lock");
        sessions
            .get(id)
            .map(|session| session.title.clone())
            .ok_or_else(|| ApiError::not_found("esa sesión de edición no existe"))?
    };
    let picked = tokio::task::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_title("Guardar como")
            .set_file_name(format!("{title} (editado).wav"))
            .add_filter("WAV", &["wav"])
            .add_filter("MP3", &["mp3"])
            .add_filter("FLAC", &["flac"])
            .save_file()
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    match picked {
        Some(path) => Ok(Json(serde_json::json!({
            "path": path.to_string_lossy().to_string(),
            "format": path
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or("wav")
                .to_lowercase(),
        }))),
        None => Ok(Json(serde_json::json!({ "cancelled": true }))),
    }
}

async fn editor_cancel(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<u64>,
) -> Json<serde_json::Value> {
    state.editor.lock().expect("editor lock").close(id);
    Json(serde_json::json!({ "ok": true }))
}

/* ---------- Carátulas de artistas ---------- */

#[derive(Serialize)]
struct ArtistCoverOption {
    id: String,
    url: String,
}

#[derive(Serialize)]
struct ArtistCoversDto {
    selected: String,
    covers: Vec<ArtistCoverOption>,
}

#[derive(Deserialize)]
struct CoverQuery {
    /// Carátula concreta; sin ella se usa la elegida o una al azar.
    c: Option<String>,
}

#[derive(Deserialize)]
struct ArtistCoverRequest {
    cover_id: String,
}

fn artist_cover_url(artist_id: &str, cover_id: &str) -> String {
    format!("/api/library/artists/{artist_id}/cover?c={cover_id}")
}

/// Elección pseudoaleatoria estable por petición (sin dependencias extra).
fn pseudo_random(max: usize) -> usize {
    if max == 0 {
        return 0;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos() as usize)
        .unwrap_or(0);
    (nanos ^ std::process::id() as usize) % max
}

fn artist_track_paths(state: &AppState, artist_id: &str) -> Vec<String> {
    state
        .library
        .read()
        .expect("library lock")
        .tracks_for_artist(artist_id)
        .into_iter()
        .map(|track| track.path.clone())
        .collect()
}

async fn acquire_cover_permit(state: &AppState) -> ApiResult<tokio::sync::OwnedSemaphorePermit> {
    Arc::clone(&state.cover_limits)
        .acquire_owned()
        .await
        .map_err(|_| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "el límite de extracción de carátulas está cerrado",
            )
        })
}

/// Lista completa de carátulas del artista, extrayéndolas de sus archivos la
/// primera vez (con permisos limitados para no saturar el disco).
async fn ensure_artist_cover_list(state: &AppState, artist_id: &str) -> ApiResult<Vec<String>> {
    if let Some(list) = state
        .cover_cache
        .lock()
        .expect("cover cache")
        .lists
        .get(artist_id)
    {
        return Ok(list.clone());
    }
    let paths = artist_track_paths(state, artist_id);
    if paths.is_empty() {
        return Err(ApiError::not_found("el artista no tiene pistas"));
    }
    let permit = acquire_cover_permit(state).await?;
    let covers_dir = state.paths.covers_dir();
    let list = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let mut set = std::collections::BTreeSet::new();
        for path in paths {
            if let Some(cover) = tags::extract_cover(Path::new(&path), &covers_dir) {
                if let Some(name) = cover.file_name() {
                    set.insert(name.to_string_lossy().to_string());
                }
            }
        }
        set.into_iter().collect::<Vec<_>>()
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    if list.is_empty() {
        return Err(ApiError::not_found("el artista no tiene carátulas incrustadas"));
    }
    state
        .cover_cache
        .lock()
        .expect("cover cache")
        .lists
        .insert(artist_id.to_string(), list.clone());
    Ok(list)
}

/// Carátula de la tarjeta: la elegida o una al azar. Para no recorrer toda la
/// discografía al pintar la cuadrícula, se prueban como mucho 12 archivos.
async fn ensure_artist_card_cover(state: &AppState, artist_id: &str) -> ApiResult<String> {
    if let Some(cached) = state
        .cover_cache
        .lock()
        .expect("cover cache")
        .cards
        .get(artist_id)
    {
        return cached
            .clone()
            .ok_or_else(|| ApiError::not_found("el artista no tiene carátulas"));
    }
    if let Some(selected) = state
        .artist_covers
        .lock()
        .expect("artist covers")
        .covers
        .get(artist_id)
        .cloned()
    {
        state
            .cover_cache
            .lock()
            .expect("cover cache")
            .cards
            .insert(artist_id.to_string(), Some(selected.clone()));
        return Ok(selected);
    }

    let paths = artist_track_paths(state, artist_id);
    if paths.is_empty() {
        return Err(ApiError::not_found("el artista no tiene pistas"));
    }
    let start = pseudo_random(paths.len());
    let candidates: Vec<String> = (0..paths.len().min(12))
        .map(|offset| paths[(start + offset) % paths.len()].clone())
        .collect();
    let permit = acquire_cover_permit(state).await?;
    let covers_dir = state.paths.covers_dir();
    let found = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        for path in candidates {
            if let Some(cover) = tags::extract_cover(Path::new(&path), &covers_dir) {
                if let Some(name) = cover.file_name() {
                    return Some(name.to_string_lossy().to_string());
                }
            }
        }
        None
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    let Some(found) = found else {
        state
            .cover_cache
            .lock()
            .expect("cover cache")
            .cards
            .insert(artist_id.to_string(), None);
        return Err(ApiError::not_found("el artista no tiene carátulas incrustadas"));
    };
    {
        let mut store = state.artist_covers.lock().expect("artist covers");
        store.covers.insert(artist_id.to_string(), found.clone());
        store.save(&state.paths)?;
    }
    state
        .cover_cache
        .lock()
        .expect("cover cache")
        .cards
        .insert(artist_id.to_string(), Some(found.clone()));
    Ok(found)
}

async fn artist_cover(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<String>,
    Query(query): Query<CoverQuery>,
) -> ApiResult<Response> {
    let cover_id = match query.c {
        Some(requested) => {
            let list = ensure_artist_cover_list(&state, &id).await?;
            if !list.contains(&requested) {
                return Err(ApiError::not_found("esa carátula no pertenece al artista"));
            }
            requested
        }
        None => ensure_artist_card_cover(&state, &id).await?,
    };

    let covers_dir = state.paths.covers_dir();
    let original = covers_dir.join(&cover_id);
    let thumb = tokio::task::spawn_blocking(move || {
        tags::cover_thumbnail(&original, &covers_dir)
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
    .ok_or_else(|| ApiError::not_found("no se pudo generar la miniatura de la carátula"))?;

    let bytes = std::fs::read(&thumb)?;
    Ok(([(header::CONTENT_TYPE, "image/jpeg")], bytes).into_response())
}

async fn artist_covers(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<String>,
) -> ApiResult<Json<ArtistCoversDto>> {
    let list = ensure_artist_cover_list(&state, &id).await?;
    let selected = {
        let mut store = state.artist_covers.lock().expect("artist covers");
        let current = store
            .covers
            .get(&id)
            .cloned()
            .filter(|cover| list.contains(cover));
        match current {
            Some(cover) => cover,
            None => {
                let pick = list[pseudo_random(list.len())].clone();
                store.covers.insert(id.clone(), pick.clone());
                store.save(&state.paths)?;
                state
                    .cover_cache
                    .lock()
                    .expect("cover cache")
                    .cards
                    .insert(id.clone(), Some(pick.clone()));
                pick
            }
        }
    };
    Ok(Json(ArtistCoversDto {
        selected,
        covers: list
            .into_iter()
            .map(|cover| ArtistCoverOption {
                url: artist_cover_url(&id, &cover),
                id: cover,
            })
            .collect(),
    }))
}

async fn set_artist_cover(
    State(state): State<AppState>,
    UrlPath(id): UrlPath<String>,
    Json(request): Json<ArtistCoverRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let list = ensure_artist_cover_list(&state, &id).await?;
    if !list.contains(&request.cover_id) {
        return Err(ApiError::bad_request("esa carátula no pertenece al artista"));
    }
    {
        let mut store = state.artist_covers.lock().expect("artist covers");
        store.covers.insert(id.clone(), request.cover_id.clone());
        store.save(&state.paths)?;
    }
    state
        .cover_cache
        .lock()
        .expect("cover cache")
        .cards
        .insert(id, Some(request.cover_id));
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn player_state(State(state): State<AppState>) -> Json<PlayerSnapshot> {
    Json(state.player.snapshot())
}

/// Sondeo ligero: posición y pista actual sin enviar toda la cola.
async fn player_position(State(state): State<AppState>) -> Json<PlayerPosition> {
    Json(state.player.position())
}

#[derive(Deserialize)]
struct OpenFilesRequest {
    paths: Vec<String>,
}

/// Añade a la cola archivos que no tienen por qué estar en la biblioteca.
async fn player_open(
    State(state): State<AppState>,
    Json(request): Json<OpenFilesRequest>,
) -> ApiResult<Json<PlayerSnapshot>> {
    let tracks: Vec<QueueTrack> = request
        .paths
        .iter()
        .filter(|path| Path::new(path).is_file())
        .map(|path| {
            let file = Path::new(path);
            let tags = tags::read_tags(file);
            let fallback = file
                .file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone());
            QueueTrack {
                path: path.clone(),
                title: tags.title.unwrap_or(fallback),
                artist: tags.artist.unwrap_or_default(),
                genre: tags.genre.unwrap_or_default(),
                duration_ms: tags.duration_ms,
                artist_id: String::new(),
                album: tags.album,
            }
        })
        .collect();
    if tracks.is_empty() {
        return Err(ApiError::bad_request("ningún archivo de audio válido"));
    }
    state.player.append(tracks);
    Ok(Json(state.player.snapshot()))
}

/// Diálogo nativo para elegir archivos de audio sueltos.
async fn open_files_pick() -> ApiResult<Json<serde_json::Value>> {
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Abrir archivos de audio")
            .add_filter(
                "Audio",
                &["mp3", "flac", "ogg", "opus", "m4a", "wav", "aac", "webm"],
            )
            .pick_files()
    })
    .await
    .map_err(|error| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    match picked {
        Some(paths) => Ok(Json(serde_json::json!({
            "paths": paths
                .iter()
                .map(|path| path.to_string_lossy().to_string())
                .collect::<Vec<_>>(),
        }))),
        None => Ok(Json(serde_json::json!({ "cancelled": true }))),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum QueueMode {
    Replace,
    Append,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TrackRef {
    Path(String),
    Object { path: String },
}

impl TrackRef {
    fn path(&self) -> &str {
        match self {
            Self::Path(path) => path,
            Self::Object { path } => path,
        }
    }
}

#[derive(Deserialize)]
struct QueueRequest {
    mode: QueueMode,
    tracks: Vec<TrackRef>,
    /// Índice por el que empezar al reemplazar la cola.
    start: Option<usize>,
}

async fn player_queue(
    State(state): State<AppState>,
    Json(request): Json<QueueRequest>,
) -> ApiResult<Json<PlayerSnapshot>> {
    let library = state.library.read().expect("library lock");
    let tracks: Vec<QueueTrack> = request
        .tracks
        .iter()
        .filter_map(|item| library.track_by_path(item.path()))
        .map(|track| QueueTrack {
            path: track.path.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            genre: track.genre.clone(),
            duration_ms: track.duration_ms,
            artist_id: track.artist_id.clone(),
            album: track.album.clone(),
        })
        .collect();
    drop(library);
    if tracks.is_empty() {
        return Err(ApiError::bad_request(
            "ninguna de las pistas pertenece a la biblioteca",
        ));
    }
    match request.mode {
        QueueMode::Replace => state.player.replace(tracks, request.start),
        QueueMode::Append => state.player.append(tracks),
    }
    Ok(Json(state.player.snapshot()))
}

#[derive(Deserialize)]
struct ControlRequest {
    action: String,
    index: Option<usize>,
    from: Option<usize>,
    to: Option<usize>,
    /// Cola completa para reordenar/filtrar desde la interfaz.
    queue: Option<Vec<QueueTrack>>,
}

async fn player_control(
    State(state): State<AppState>,
    Json(request): Json<ControlRequest>,
) -> ApiResult<Json<PlayerSnapshot>> {
    match request.action.as_str() {
        "play" => state.player.play(),
        "pause" => state.player.pause(),
        "toggle" => state.player.toggle(),
        "next" => state.player.next(),
        "prev" => state.player.prev(),
        "stop" => state.player.stop(),
        "shuffle" => state.player.toggle_shuffle(),
        "repeat" => state.player.cycle_repeat(),
        "clear_queue" => state.player.replace(Vec::new(), None),
        "play_index" => {
            let index = request
                .index
                .ok_or_else(|| ApiError::bad_request("falta el índice de la pista"))?;
            state.player.jump(index);
        }
        "remove_index" => {
            let index = request
                .index
                .ok_or_else(|| ApiError::bad_request("falta el índice de la pista"))?;
            state.player.remove(index);
        }
        "move_index" => {
            let from = request
                .from
                .ok_or_else(|| ApiError::bad_request("falta el índice de origen"))?;
            let to = request
                .to
                .ok_or_else(|| ApiError::bad_request("falta el índice de destino"))?;
            state.player.move_track(from, to);
        }
        "set_queue" => {
            let queue = request
                .queue
                .ok_or_else(|| ApiError::bad_request("falta la cola"))?;
            if queue.is_empty() {
                state.player.replace(Vec::new(), None);
            } else {
                let start = request.index.unwrap_or(0).min(queue.len() - 1);
                state.player.replace(queue, Some(start));
            }
        }
        other => {
            return Err(ApiError::bad_request(format!(
                "acción desconocida: {other}"
            )))
        }
    }
    Ok(Json(state.player.snapshot()))
}

#[derive(Deserialize)]
struct SeekRequest {
    /// Se acepta decimal: el navegador calcula la posición proporcional.
    position_ms: f64,
}

async fn player_seek(
    State(state): State<AppState>,
    Json(request): Json<SeekRequest>,
) -> Json<PlayerSnapshot> {
    let position = if request.position_ms.is_finite() {
        request.position_ms.max(0.0).round() as u64
    } else {
        0
    };
    state.player.seek(position);
    Json(state.player.snapshot())
}

#[derive(Deserialize)]
struct VolumeRequest {
    volume: f32,
}

async fn player_volume(
    State(state): State<AppState>,
    Json(request): Json<VolumeRequest>,
) -> ApiResult<Json<PlayerSnapshot>> {
    if !request.volume.is_finite() {
        return Err(ApiError::bad_request("volumen no válido"));
    }
    let volume = request.volume.clamp(0.0, 1.0);
    state.player.set_volume(volume);
    {
        let mut config = state.config.write().expect("config lock");
        config.volume = volume;
        config::save(&state.paths, &config)?;
    }
    Ok(Json(state.player.snapshot()))
}

fn mime_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/jpeg",
    }
}
