//! MusicByAR: reproductor de música local. Servidor Axum + ventana nativa
//! GTK4/WebKitGTK, motor de audio rodio, instancia única y MPRIS2.

mod api;
mod audio_engine;
mod config;
mod editor;
mod equalizer;
mod ipc;
mod library;
mod mpris;
mod integration;
mod paths;
mod storage;
mod tags;
mod waveform;
mod watcher;
mod window;

use std::env;
use std::ffi::OsString;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use tokio::net::TcpListener;
use tower_http::services::{ServeDir, ServeFile};

use crate::api::AppState;
use crate::audio_engine::{PlayerHandle, QueueTrack, SessionState};
use crate::ipc::{IpcMode, SocketGuard};
use crate::paths::AppPaths;

const APP_NAME: &str = "MusicByAR";
const STATIC_ENV: &str = "MUSICBYAR_STATIC_DIR";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Options {
    port: u16,
    no_open: bool,
    browser: bool,
    static_dir: Option<PathBuf>,
    enqueue: bool,
    play_now: bool,
    files: Vec<PathBuf>,
    show_help: bool,
    show_version: bool,
}

fn parse_args<I>(args: I) -> Result<Options, String>
where
    I: IntoIterator<Item = OsString>,
{
    let mut options = Options::default();
    let mut args = args.into_iter();

    while let Some(arg) = args.next() {
        let Some(text) = arg.to_str() else {
            // Un archivo con nombre no UTF-8 sigue valiendo como ruta.
            options.files.push(PathBuf::from(arg));
            continue;
        };
        match text {
            "-h" | "--help" => options.show_help = true,
            "-V" | "--version" => options.show_version = true,
            "--no-open" => options.no_open = true,
            "--browser" => options.browser = true,
            "--enqueue" => options.enqueue = true,
            "--play-now" => options.play_now = true,
            "--port" => {
                let value = args
                    .next()
                    .ok_or_else(|| "falta el valor de --port".to_string())?;
                options.port = parse_port(&value)?;
            }
            "--static-dir" => {
                let value = args
                    .next()
                    .ok_or_else(|| "falta el valor de --static-dir".to_string())?;
                options.static_dir = Some(PathBuf::from(value));
            }
            _ if text.starts_with("--port=") => {
                let value = &text["--port=".len()..];
                options.port = value
                    .parse::<u16>()
                    .map_err(|_| format!("puerto no válido: {value}"))?;
            }
            _ if text.starts_with("--static-dir=") => {
                let value = &text["--static-dir=".len()..];
                if value.is_empty() {
                    return Err("--static-dir no puede estar vacío".to_string());
                }
                options.static_dir = Some(PathBuf::from(value));
            }
            _ if text.starts_with('-') => return Err(format!("opción desconocida: {text}")),
            _ => options.files.push(PathBuf::from(text)),
        }
    }
    Ok(options)
}

fn parse_port(value: &OsString) -> Result<u16, String> {
    let text = value
        .to_str()
        .ok_or_else(|| "el puerto no es UTF-8".to_string())?;
    text.parse::<u16>()
        .map_err(|_| format!("puerto no válido: {text}"))
}

fn help_text() -> String {
    format!(
        "{APP_NAME} {version}\n\
         Reproductor de música local para Linux.\n\n\
         USO:\n\
         \x20 musicbyar [OPCIONES] [ARCHIVOS...]\n\n\
         OPCIONES:\n\
         \x20 --port <PUERTO>        Puerto local (por defecto uno libre; escucha solo en 127.0.0.1)\n\
         \x20 --browser             Abre la interfaz en el navegador en lugar de la ventana nativa\n\
         \x20 --no-open             No abre ventana ni navegador (solo servidor local)\n\
         \x20 --static-dir <RUTA>   Directorio que contiene index.html, styles.css y app.js\n\
         \x20 --enqueue             Añade los archivos a la cola de la instancia activa\n\
         \x20 --play-now            Reproduce los archivos ahora (predeterminado)\n\
         \x20 -h, --help            Muestra esta ayuda\n\
         \x20 -V, --version         Muestra la versión\n\n\
         Variables: XDG_CONFIG_HOME, XDG_CACHE_HOME, XDG_RUNTIME_DIR y {STATIC_ENV}.\n",
        version = env!("CARGO_PKG_VERSION")
    )
}

fn index_exists(dir: &Path) -> bool {
    dir.join("index.html").is_file()
}

fn push_static_candidate(found: &mut Vec<PathBuf>, base: &Path, relative: &[&str]) {
    let mut candidate = base.to_path_buf();
    for part in relative {
        candidate.push(part);
    }
    if index_exists(&candidate) {
        found.push(candidate);
    }
}

/// Busca `static/` de forma compatible con la ejecución desde `target/release`,
/// desde un AppDir/AppImage y desde el directorio del proyecto.
fn static_dir_candidates(
    appdir: Option<&Path>,
    exe_dir: Option<&Path>,
    cwd: Option<&Path>,
    manifest_dir: &Path,
) -> Vec<PathBuf> {
    let mut found = Vec::new();
    if let Some(appdir) = appdir {
        push_static_candidate(&mut found, appdir, &["usr", "share", "musicbyar", "static"]);
        push_static_candidate(&mut found, appdir, &["static"]);
    }
    if let Some(exe_dir) = exe_dir {
        push_static_candidate(&mut found, exe_dir, &["static"]);
        push_static_candidate(&mut found, exe_dir, &["..", "share", "musicbyar", "static"]);
        push_static_candidate(&mut found, exe_dir, &["..", "..", "static"]);
    }
    if let Some(cwd) = cwd {
        push_static_candidate(&mut found, cwd, &["static"]);
    }
    push_static_candidate(&mut found, manifest_dir, &["static"]);
    found
}

fn resolve_static_dir(explicit: Option<PathBuf>) -> io::Result<PathBuf> {
    if let Some(dir) = explicit {
        if index_exists(&dir) {
            return std::fs::canonicalize(&dir);
        }
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "el directorio de estáticos indicado no contiene index.html: {}",
                dir.display()
            ),
        ));
    }

    let appdir = env::var_os("APPDIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let cwd = env::current_dir().ok();
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    for candidate in static_dir_candidates(
        appdir.as_deref(),
        exe_dir.as_deref(),
        cwd.as_deref(),
        &manifest_dir,
    ) {
        if let Ok(canonical) = std::fs::canonicalize(&candidate) {
            return Ok(canonical);
        }
    }

    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "no se encontró el directorio static/ con index.html (usa --static-dir o MUSICBYAR_STATIC_DIR)",
    ))
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

/// Construye una pista de cola a partir de una ruta, leyendo sus etiquetas.
fn queue_track(path: &Path) -> QueueTrack {
    let tags = tags::read_tags(path);
    let fallback = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    QueueTrack {
        path: path.to_string_lossy().to_string(),
        title: tags.title.unwrap_or(fallback),
        artist: tags.artist.unwrap_or_default(),
        genre: tags.genre.unwrap_or_default(),
        duration_ms: tags.duration_ms,
        artist_id: String::new(),
        album: tags.album,
    }
}

fn queue_tracks(paths: &[PathBuf]) -> Vec<QueueTrack> {
    paths
        .iter()
        .filter(|path| path.is_file())
        .map(|path| queue_track(path))
        .collect()
}

/// Reescanea la biblioteca (con debounce) cuando inotify detecta cambios y
/// avisa al frontend incrementando la revisión.
fn spawn_library_watch(
    state: AppState,
    mut events: tokio::sync::broadcast::Receiver<Vec<PathBuf>>,
) {
    tokio::spawn(async move {
        while events.recv().await.is_ok() {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            while events.try_recv().is_ok() {}
            let root = state
                .config
                .read()
                .expect("config lock")
                .root_folder
                .clone();
            let Some(root) = root.filter(|root| root.is_dir()) else {
                continue;
            };
            let library = Arc::clone(&state.library);
            let metadata = Arc::clone(&state.metadata);
            let paths = state.paths.clone();
            let revision = Arc::clone(&state.revision);
            let result = tokio::task::spawn_blocking(move || {
                let mut index = metadata.lock().expect("metadata lock");
                let scanned = library::scan(&root, &mut index)?;
                library::save_index(&paths, &index)?;
                let _ = library::save_cached(&paths, &scanned);
                Ok::<_, io::Error>(scanned)
            })
            .await;
            if let Ok(Ok(scanned)) = result {
                *library.write().expect("library lock") = scanned;
                state
                    .cover_cache
                    .lock()
                    .expect("cover cache")
                    .invalidate();
                revision.fetch_add(1, Ordering::SeqCst);
            }
        }
    });
}

/// Guarda cada pocos segundos la cola y la posición (si el usuario activó
/// recordar la sesión) para reanudarla en el siguiente arranque.
fn spawn_session_saver(state: AppState) {
    tokio::spawn(async move {
        let mut last = String::new();
        let mut last_recent: Option<String> = None;
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;

            // «Recientes»: se guarda la pista actual cuando cambia.
            let current = state.player.current_path();
            if current != last_recent {
                last_recent = current.clone();
                if let Some(path) = current {
                    let mut config = state.config.write().expect("config lock");
                    config.recent.retain(|item| item != &path);
                    config.recent.insert(0, path);
                    config.recent.truncate(50);
                    let _ = config::save(&state.paths, &config);
                }
            }

            if !state.config.read().expect("config lock").remember_session {
                continue;
            }
            let snapshot = state.player.snapshot();
            if snapshot.queue.is_empty() {
                continue;
            }
            let session = SessionState {
                queue: snapshot.queue,
                current: snapshot.current,
                position_ms: snapshot.position_ms,
            };
            let json = serde_json::to_string(&session).unwrap_or_default();
            if json == last {
                continue;
            }
            last = json;
            let _ = storage::atomic_write_json(&state.paths.session_file(), &session);
        }
    });
}

/// Borra carátulas y formas de onda viejas o que excedan el tamaño máximo.
fn spawn_cache_cleanup(paths: AppPaths) {
    tokio::task::spawn_blocking(move || {
        for dir in [paths.covers_dir(), paths.waveforms_dir()] {
            let _ = cleanup_cache_dir(&dir, 60, 2 * 1024 * 1024 * 1024);
        }
    });
}

fn cleanup_cache_dir(dir: &Path, max_age_days: u64, max_bytes: u64) -> io::Result<()> {
    let cutoff = std::time::SystemTime::now()
        .checked_sub(Duration::from_secs(max_age_days * 86_400))
        .unwrap_or(std::time::UNIX_EPOCH);
    let mut entries: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
    let Ok(read) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in read.flatten() {
        let path = entry.path();
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let modified = metadata.modified().unwrap_or(std::time::UNIX_EPOCH);
        if modified < cutoff {
            let _ = std::fs::remove_file(&path);
            continue;
        }
        entries.push((path, metadata.len(), modified));
    }
    let mut total: u64 = entries.iter().map(|(_, size, _)| *size).sum();
    if total > max_bytes {
        entries.sort_by_key(|(_, _, modified)| *modified);
        for (path, size, _) in entries {
            if total <= max_bytes {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(size);
            }
        }
    }
    Ok(())
}

fn open_in_browser(url: &str) {
    match Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => {}
        Err(error) => eprintln!(
            "No se pudo abrir el navegador automáticamente ({error}); abre {url} manualmente."
        ),
    }
}

async fn run() -> Result<(), String> {
    let options = parse_args(env::args_os().skip(1))
        .map_err(|error| format!("{error}\nUsa --help para ver las opciones."))?;
    if options.show_help {
        print!("{}", help_text());
        return Ok(());
    }
    if options.show_version {
        println!("{APP_NAME} {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let paths = AppPaths::resolve().map_err(|error| error.to_string())?;
    paths.ensure().map_err(|error| {
        format!(
            "no se pudieron crear los directorios de estado {} y caché {}: {error}",
            paths.config_dir().display(),
            paths.cache_dir().display()
        )
    })?;

    // Instancia única: si otra MusicByAR está activa, se le pasan los
    // archivos y este proceso termina.
    let socket = paths.runtime_socket();
    let directories: Vec<PathBuf> = options
        .files
        .iter()
        .filter(|path| path.is_dir())
        .cloned()
        .collect();
    let files: Vec<PathBuf> = options
        .files
        .iter()
        .filter(|path| path.is_file())
        .cloned()
        .collect();
    if !directories.is_empty() || !files.is_empty() {
        let (mode, payload) = if !directories.is_empty() && !options.enqueue {
            (IpcMode::Library, directories.as_slice())
        } else if options.enqueue && !options.play_now {
            (IpcMode::Enqueue, files.as_slice())
        } else {
            (IpcMode::PlayNow, files.as_slice())
        };
        if !payload.is_empty() && ipc::send_request(&socket, mode, payload) {
            println!("Enviado a la instancia activa de {APP_NAME}.");
            return Ok(());
        }
    }

    let mut warnings = Vec::new();

    let loaded_config = config::load_or_init(&paths).map_err(|error| {
        format!(
            "no se pudo cargar {}: {error}",
            paths.config_file().display()
        )
    })?;
    if let Some(warning) = loaded_config.warning {
        warnings.push(warning);
    }
    let mut config = loaded_config.config;

    // Una carpeta por CLI (Dolphin → «Abrir con») pasa a ser la biblioteca.
    if let Some(directory) = directories.first() {
        if directory.is_dir() {
            config.root_folder = Some(directory.clone());
            if !config.root_folders.contains(directory) {
                config.root_folders.push(directory.clone());
            }
            let _ = config::save(&paths, &config);
        }
    }

    let mut metadata = library::load_index(&paths);
    if library::prune_index(&mut metadata) {
        let _ = library::save_index(&paths, &metadata);
    }
    // La interfaz se pinta al instante con la última biblioteca escaneada;
    // el escaneo de arranque se ejecuta después en segundo plano.
    let library = match config.root_folder.as_deref() {
        Some(root) if root.is_dir() => {
            library::load_cached(&paths, root).unwrap_or_default()
        }
        Some(root) => {
            warnings.push(format!(
                "La carpeta de música ya no existe: {}",
                root.display()
            ));
            library::LibraryIndex::default()
        }
        None => library::LibraryIndex::default(),
    };

    let player = PlayerHandle::spawn(config.volume);
    player.set_equalizer(config.equalizer.clone());
    player.set_crossfade(config.crossfade_ms);

    // Última cola y reproducción (si el usuario lo activó).
    if config.remember_session {
        if let Ok(Some(session)) =
            storage::read_json::<SessionState>(&paths.session_file())
        {
            player.restore(session);
        }
    }

    // Archivos pasados por CLI cuando no había instancia activa.
    if !options.files.is_empty() {
        let tracks = queue_tracks(&options.files);
        if tracks.is_empty() {
            warnings.push("Ninguno de los archivos indicados existe.".to_string());
        } else if options.enqueue {
            player.append(tracks);
        } else {
            player.replace(tracks, None);
        }
    }

    // IPC: atiende aperturas posteriores («Abrir con…»).
    let (ipc_tx, ipc_rx) = mpsc::channel::<ipc::IpcRequest>();
    ipc::spawn_listener(socket.clone(), ipc_tx).map_err(|error| {
        format!(
            "no se pudo crear el socket IPC {}: {error}",
            socket.display()
        )
    })?;
    let socket_guard = SocketGuard(socket);

    let explicit_static = options.static_dir.or_else(|| {
        env::var_os(STATIC_ENV)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    });
    let static_dir = resolve_static_dir(explicit_static).map_err(|error| error.to_string())?;

    // MPRIS2 en segundo plano: no retrasa la apertura de la ventana.
    let mpris_player = player.clone();
    let covers_dir = paths.covers_dir();
    tokio::spawn(async move {
        match tokio::time::timeout(
            std::time::Duration::from_secs(3),
            mpris::start(mpris_player, covers_dir),
        )
        .await
        {
            Ok(Ok(_connection)) => {
                // Mantiene viva la conexión D-Bus mientras el proceso exista.
                std::future::pending::<()>().await;
            }
            Ok(Err(error)) => eprintln!(
                "MPRIS2 no disponible ({error}): las teclas multimedia no controlarán {APP_NAME}."
            ),
            Err(_) => eprintln!(
                "MPRIS2 no respondió a tiempo; se continúa sin integración."
            ),
        }
    });

    config.volume = player.snapshot().volume;
    let library_root = library.root.clone();

    // Vigilancia inotify de la biblioteca (si el sistema lo permite).
    let library_watcher = match config.root_folder.clone() {
        Some(root) if root.is_dir() => match watcher::LibraryWatcher::new(&[root]) {
            Ok(library_watcher) => Some(std::sync::Arc::new(library_watcher)),
            Err(error) => {
                warnings.push(format!(
                    "No se pudo vigilar la biblioteca ({error}); la actualización automática queda desactivada."
                ));
                None
            }
        },
        _ => None,
    };
    let state = AppState::new(
        paths.clone(),
        config,
        library,
        metadata,
        library_watcher.clone(),
        static_dir.clone(),
        player.clone(),
        warnings.clone(),
    );
    if let Some(library_watcher) = &library_watcher {
        spawn_library_watch(state.clone(), library_watcher.subscribe());
    }
    spawn_session_saver(state.clone());
    spawn_cache_cleanup(paths.clone());

    // IPC: atiende aperturas posteriores («Abrir con…», carpetas, archivos).
    {
        let state = state.clone();
        std::thread::Builder::new()
            .name("ipc-handler".to_string())
            .spawn(move || {
                for request in ipc_rx {
                    match request.mode {
                        IpcMode::Library => {
                            for path in &request.paths {
                                if path.is_dir()
                                    && api::apply_root(&state, path.clone()).is_err()
                                {
                                    eprintln!(
                                        "No se pudo abrir la biblioteca {}",
                                        path.display()
                                    );
                                }
                            }
                        }
                        IpcMode::PlayNow | IpcMode::Enqueue => {
                            let tracks = queue_tracks(&request.paths);
                            if tracks.is_empty() {
                                continue;
                            }
                            if request.mode == IpcMode::PlayNow {
                                state.player.replace(tracks, None);
                            } else {
                                state.player.append(tracks);
                            }
                        }
                    }
                }
            })
            .map_err(|error| format!("no se pudo crear el hilo IPC: {error}"))?;
    }
    // Escaneo de arranque en segundo plano: la ventana ya puede abrirse y
    // la interfaz muestra el progreso en la esquina.
    if let Some(root) = state.config.read().expect("config lock").root_folder.clone() {
        if root.is_dir() && api::start_scan(&state, root).is_err() {
            eprintln!("No se pudo iniciar el escaneo de arranque.");
        }
    }

    let static_service = ServeDir::new(&static_dir)
        .append_index_html_on_directories(true)
        .fallback(ServeFile::new(static_dir.join("index.html")));
    let app = Router::new()
        .nest("/api", api::router(state))
        .fallback_service(static_service);

    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, options.port));
    let listener = TcpListener::bind(address)
        .await
        .map_err(|error| format!("no se pudo abrir el puerto local {address}: {error}"))?;
    let local_address = listener
        .local_addr()
        .map_err(|error| format!("no se pudo obtener la dirección local: {error}"))?;
    let url = format!("http://127.0.0.1:{}/", local_address.port());

    println!("{APP_NAME} {}", env!("CARGO_PKG_VERSION"));
    println!("  URL:           {url}");
    println!("  Configuración: {}", paths.config_file().display());
    if !library_root.as_os_str().is_empty() {
        println!("  Biblioteca:    {}", library_root.display());
    }
    println!("  Índice:        {}", paths.metadata_index_file().display());
    println!("  Estáticos:     {}", static_dir.display());
    for warning in &warnings {
        eprintln!("  Aviso: {warning}");
    }
    println!("Pulsa Ctrl+C para detener el servidor.");

    if options.no_open {
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal())
            .await
            .map_err(|error| format!("el servidor se detuvo con error: {error}"))?;
        drop(socket_guard);
        return Ok(());
    }

    if !options.browser && window::has_display() {
        let server = tokio::spawn(async move {
            if let Err(error) = axum::serve(listener, app).await {
                eprintln!("Error: el servidor se detuvo con error: {error}");
            }
        });
        let native_url = format!("{url}?native=1");
        let window_state_file = paths.window_state_file();
        let geometry = storage::read_json::<window::WindowGeometry>(&window_state_file)
            .ok()
            .flatten();
        match window::run(&native_url, geometry) {
            Ok(saved) => {
                if let Some(saved) = saved {
                    let _ = storage::atomic_write_json(&window_state_file, &saved);
                }
                server.abort();
                drop(socket_guard);
                return Ok(());
            }
            Err(error) => {
                eprintln!(
                    "No se pudo abrir la ventana nativa ({error}); se abrirá en el navegador."
                );
                open_in_browser(&url);
                let _ = server.await;
                return Ok(());
            }
        }
    }

    open_in_browser(&url);
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|error| format!("el servidor se detuvo con error: {error}"))?;
    Ok(())
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch_index(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("index.html"), "<!doctype html>").unwrap();
    }

    #[test]
    fn parses_arguments() {
        let options = parse_args([
            OsString::from("--no-open"),
            OsString::from("--port"),
            OsString::from("8123"),
            OsString::from("--enqueue"),
            OsString::from("/musica/a.mp3"),
        ])
        .unwrap();
        assert_eq!(options.port, 8123);
        assert!(options.no_open);
        assert!(options.enqueue);
        assert_eq!(options.files, vec![PathBuf::from("/musica/a.mp3")]);

        let equals =
            parse_args([OsString::from("--port=9000"), OsString::from("--play-now")]).unwrap();
        assert_eq!(equals.port, 9000);
        assert!(equals.play_now);

        assert!(parse_args([OsString::from("--port"), OsString::from("99999")]).is_err());
        assert!(parse_args([OsString::from("--desconocido")]).is_err());
    }

    #[test]
    fn finds_static_from_appdir_and_target_layouts() {
        let dir = tempfile::tempdir().unwrap();
        let appdir = dir.path().join("AppDir");
        let expected = appdir.join("usr/share/musicbyar/static");
        touch_index(&expected);

        let candidates =
            static_dir_candidates(Some(&appdir), None, None, &dir.path().join("no-manifest"));
        assert_eq!(candidates.first(), Some(&expected));

        let project = dir.path().join("MusicByAR");
        let static_dir = project.join("static");
        touch_index(&static_dir);
        let exe_dir = project.join("target/release");
        std::fs::create_dir_all(&exe_dir).unwrap();
        let candidates =
            static_dir_candidates(None, Some(&exe_dir), None, &project.join("no-manifest"));
        let expected_canonical = std::fs::canonicalize(&static_dir).unwrap();
        assert!(candidates.iter().any(|candidate| {
            std::fs::canonicalize(candidate)
                .map(|canonical| canonical == expected_canonical)
                .unwrap_or(false)
        }));
    }
}
