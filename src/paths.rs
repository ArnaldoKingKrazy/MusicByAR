//! Resolución de rutas persistentes según la especificación XDG.
//!
//! - Configuración: `$XDG_CONFIG_HOME/musicbyar` (o `~/.config/musicbyar`).
//! - Caché: `$XDG_CACHE_HOME/musicbyar` (o `~/.cache/musicbyar`).
//!
//! Nunca se escribe estado junto al ejecutable ni dentro del AppImage.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const APP_DIR_NAME: &str = "musicbyar";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppPaths {
    config_dir: PathBuf,
    cache_dir: PathBuf,
}

impl AppPaths {
    /// Resuelve las rutas a partir del entorno real del proceso.
    pub fn resolve() -> io::Result<Self> {
        Self::resolve_with(|key| env::var_os(key))
    }

    /// Resolución inyectable para pruebas.
    fn resolve_with<F>(lookup: F) -> io::Result<Self>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let xdg_config = absolute_env(&lookup, "XDG_CONFIG_HOME");
        let xdg_cache = absolute_env(&lookup, "XDG_CACHE_HOME");

        let home = if xdg_config.is_none() || xdg_cache.is_none() {
            Some(home_dir(&lookup).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "no se pudo determinar el directorio home: define HOME o XDG_CONFIG_HOME/XDG_CACHE_HOME absolutos",
                )
            })?)
        } else {
            None
        };

        let config_base = match (xdg_config, &home) {
            (Some(dir), _) => dir,
            (None, Some(home)) => home.join(".config"),
            (None, None) => unreachable!("el home es obligatorio si falta XDG_CONFIG_HOME"),
        };
        let cache_base = match (xdg_cache, &home) {
            (Some(dir), _) => dir,
            (None, Some(home)) => home.join(".cache"),
            (None, None) => unreachable!("el home es obligatorio si falta XDG_CACHE_HOME"),
        };

        Ok(Self {
            config_dir: config_base.join(APP_DIR_NAME),
            cache_dir: cache_base.join(APP_DIR_NAME),
        })
    }

    /// Crea los directorios de estado y caché si aún no existen.
    pub fn ensure(&self) -> io::Result<()> {
        fs::create_dir_all(&self.config_dir)?;
        fs::create_dir_all(self.covers_dir())?;
        fs::create_dir_all(self.waveforms_dir())?;
        fs::create_dir_all(self.libraries_dir())?;
        fs::create_dir_all(self.genre_icons_dir())?;
        Ok(())
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.json")
    }

    /// Listas virtuales (playlists) definidas por el usuario. Reservado para
    /// la fase de listas; la ruta ya forma parte del contrato XDG.
    #[allow(dead_code)]
    pub fn playlists_file(&self) -> PathBuf {
        self.config_dir.join("playlists.json")
    }

    /// Imágenes personalizadas de los géneros.
    pub fn genres_file(&self) -> PathBuf {
        self.config_dir.join("genres.json")
    }

    /// Carátula elegida para cada artista.
    pub fn artist_covers_file(&self) -> PathBuf {
        self.config_dir.join("artist_covers.json")
    }

    /// Última cola y reproducción (si el usuario activó recordarla).
    pub fn session_file(&self) -> PathBuf {
        self.config_dir.join("session.json")
    }

    /// Tamaño y estado de la ventana nativa entre ejecuciones.
    pub fn window_state_file(&self) -> PathBuf {
        self.config_dir.join("window.json")
    }

    /// Índice persistente de metadatos de la biblioteca.
    pub fn metadata_index_file(&self) -> PathBuf {
        self.cache_dir.join("metadata-index.json")
    }

    /// Última biblioteca escaneada: permite abrir la interfaz al instante
    /// mientras el escaneo de arranque se ejecuta en segundo plano.
    pub fn libraries_dir(&self) -> PathBuf {
        self.cache_dir.join("libraries")
    }

    /// Carátulas extraídas de los archivos de audio.
    pub fn covers_dir(&self) -> PathBuf {
        self.cache_dir.join("covers")
    }

    /// Picos de forma de onda para la barra de reproducción.
    pub fn waveforms_dir(&self) -> PathBuf {
        self.cache_dir.join("waveforms")
    }

    /// Iconos circulares de los géneros.
    pub fn genre_icons_dir(&self) -> PathBuf {
        self.cache_dir.join("genre_icons")
    }

    /// Socket de instancia única en el directorio de runtime del usuario.
    pub fn runtime_socket(&self) -> PathBuf {
        runtime_dir().join("musicbyar.sock")
    }

    /// Construye rutas aisladas para pruebas sin tocar el entorno del proceso.
    #[cfg(test)]
    pub(crate) fn for_tests(config_home: &Path, cache_home: &Path) -> Self {
        Self::resolve_with(|key| match key {
            "XDG_CONFIG_HOME" => Some(config_home.as_os_str().to_os_string()),
            "XDG_CACHE_HOME" => Some(cache_home.as_os_str().to_os_string()),
            _ => None,
        })
        .expect("las rutas de prueba deben ser absolutas")
    }
}

/// `$XDG_RUNTIME_DIR` o, si falta, `/tmp` con el uid para no colisionar.
fn runtime_dir() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/tmp/musicbyar-{}", unsafe { libc::geteuid() })))
}

fn absolute_env<F>(lookup: &F, key: &str) -> Option<PathBuf>
where
    F: Fn(&str) -> Option<OsString>,
{
    let value = lookup(key)?;
    if value.is_empty() {
        return None;
    }
    let path = PathBuf::from(value);
    // XDG Base Directory Specification: las rutas relativas se ignoran.
    path.is_absolute().then_some(path)
}

fn home_dir<F>(lookup: &F) -> Option<PathBuf>
where
    F: Fn(&str) -> Option<OsString>,
{
    let value = lookup("HOME")?;
    if value.is_empty() {
        return None;
    }
    let path = PathBuf::from(value);
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn resolver(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = vars
            .iter()
            .map(|(key, value)| ((*key).to_string(), OsString::from(value)))
            .collect();
        move |key| map.get(key).cloned()
    }

    #[test]
    fn uses_xdg_variables_when_absolute() {
        let paths = AppPaths::resolve_with(resolver(&[
            ("HOME", "/home/persona"),
            ("XDG_CONFIG_HOME", "/datos/config"),
            ("XDG_CACHE_HOME", "/datos/cache"),
        ]))
        .unwrap();

        assert_eq!(
            paths.config_file(),
            PathBuf::from("/datos/config/musicbyar/config.json")
        );
        assert_eq!(
            paths.genres_file(),
            PathBuf::from("/datos/config/musicbyar/genres.json")
        );
        assert_eq!(
            paths.covers_dir(),
            PathBuf::from("/datos/cache/musicbyar/covers")
        );
        assert_eq!(
            paths.metadata_index_file(),
            PathBuf::from("/datos/cache/musicbyar/metadata-index.json")
        );
    }

    #[test]
    fn falls_back_to_home_when_variables_are_missing() {
        let paths = AppPaths::resolve_with(resolver(&[("HOME", "/home/persona")])).unwrap();

        assert_eq!(
            paths.config_file(),
            PathBuf::from("/home/persona/.config/musicbyar/config.json")
        );
        assert_eq!(
            paths.metadata_index_file(),
            PathBuf::from("/home/persona/.cache/musicbyar/metadata-index.json")
        );
    }

    #[test]
    fn ignores_empty_or_relative_xdg_variables() {
        let paths = AppPaths::resolve_with(resolver(&[
            ("HOME", "/home/persona"),
            ("XDG_CONFIG_HOME", "relativo/config"),
            ("XDG_CACHE_HOME", ""),
        ]))
        .unwrap();

        assert_eq!(
            paths.config_file(),
            PathBuf::from("/home/persona/.config/musicbyar/config.json")
        );
        assert_eq!(
            paths.cache_dir(),
            Path::new("/home/persona/.cache/musicbyar")
        );
    }

    #[test]
    fn works_without_home_if_both_xdg_paths_exist() {
        let paths = AppPaths::resolve_with(resolver(&[
            ("XDG_CONFIG_HOME", "/tmp/cfg"),
            ("XDG_CACHE_HOME", "/tmp/cache"),
        ]))
        .unwrap();

        assert_eq!(paths.config_dir(), Path::new("/tmp/cfg/musicbyar"));
        assert_eq!(paths.cache_dir(), Path::new("/tmp/cache/musicbyar"));
    }

    #[test]
    fn fails_without_any_base_directory() {
        let result = AppPaths::resolve_with(resolver(&[]));
        assert!(result.is_err());
    }

    #[test]
    fn ensure_creates_state_and_cache_directories() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("cfg");
        let cache = dir.path().join("cache");
        let paths = AppPaths::resolve_with(resolver(&[
            ("XDG_CONFIG_HOME", config.to_str().unwrap()),
            ("XDG_CACHE_HOME", cache.to_str().unwrap()),
        ]))
        .unwrap();

        paths.ensure().unwrap();
        assert!(paths.config_dir().is_dir());
        assert!(paths.covers_dir().is_dir());
        assert!(paths.genre_icons_dir().is_dir());
    }
}
