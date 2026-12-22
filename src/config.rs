//! Configuración persistente (`config.json`): carpeta raíz, primer arranque,
//! volumen y apariencia.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::equalizer::{EqPreset, EqualizerSettings};
use crate::paths::AppPaths;
use crate::storage;

pub const CONFIG_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    /// Sigue la preferencia del sistema (antiguo `auto`).
    #[serde(alias = "auto")]
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sections {
    pub genres: bool,
    pub artists: bool,
    pub queue: bool,
    pub lyrics: bool,
    pub player: bool,
}

impl Default for Sections {
    fn default() -> Self {
        Self {
            genres: true,
            artists: true,
            queue: true,
            lyrics: true,
            player: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistView {
    #[default]
    Grid,
    List,
}

/// Alineación del texto del panel de letras.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricsAlign {
    Left,
    #[default]
    Center,
    Right,
}

/// Forma de los iconos de la barra de categorías.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreShape {
    #[default]
    Circle,
    Square,
}

/// Fondo de la interfaz: los del sistema o una paleta predefinida.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundTheme {
    /// Sigue al tema (oscuro/claro/sistema).
    #[default]
    System,
    // 10 oscuros
    Midnight,
    Charcoal,
    Navy,
    Black,
    Onyx,
    Graphite,
    Forest,
    Wine,
    Plum,
    Slate,
    // 10 claros
    Light,
    Warm,
    Paper,
    Snow,
    Sand,
    Mint,
    Rose,
    Sky,
    Lavender,
    Lemon,
}

/// Qué muestra el panel de la biblioteca.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowseMode {
    #[default]
    Artists,
    Albums,
    Tracks,
    Files,
    Recent,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeekStyle {
    /// Forma de onda de la canción (estilo AIMP).
    #[default]
    Waveform,
    /// Barra de progreso de una línea.
    Line,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    /// Carpeta `Musica/` elegida por el usuario.
    pub root_folder: Option<PathBuf>,
    /// Todas las carpetas de música registradas (cada una es una biblioteca).
    pub root_folders: Vec<PathBuf>,
    /// `true` cuando el usuario ya completó la pantalla de bienvenida.
    pub first_run_completed: bool,
    /// Volumen recordado entre sesiones (0.0..=1.0).
    pub volume: f32,
    pub theme: Theme,
    /// Color de acento en formato `#rrggbb`.
    pub accent: String,
    /// Zonas visibles de la interfaz.
    pub sections: Sections,
    /// Estilo de la barra de progreso.
    pub seek_style: SeekStyle,
    /// Vista del panel de artistas (cuadrícula o lista).
    pub artist_view: ArtistView,
    /// Vista predeterminada del panel de la biblioteca.
    pub browse_mode: BrowseMode,
    /// Ajustes del ecualizador de 5 bandas.
    pub equalizer: EqualizerSettings,
    /// Si el panel de volumen quedó desplegado.
    pub volume_open: bool,
    /// Recordar la última cola y reproducción entre arranques.
    pub remember_session: bool,
    /// Tamaño de fuente del panel de letras (px).
    pub lyrics_font_size: u32,
    /// Alineación del texto de la letra.
    pub lyrics_align: LyricsAlign,
    /// Resplandor/sombra para resaltar la letra.
    pub lyrics_glow: bool,
    /// Forma de los iconos de categorías.
    pub genre_shape: GenreShape,
    /// Fondo de la interfaz.
    pub background_theme: BackgroundTheme,
    /// Reproductor en modo compacto (mini reproductor).
    pub player_compact: bool,
    /// Mostrar tiempo restante en lugar del transcurrido.
    pub time_remaining: bool,
    /// Duración del fundido cruzado entre pistas (0 = desactivado).
    pub crossfade_ms: u32,
    /// Presets propios del ecualizador.
    pub eq_presets: Vec<EqPreset>,
    /// Atajos de teclado personalizados (acción → código de tecla).
    pub shortcuts: HashMap<String, String>,
    /// Últimas pistas reproducidas (rutas absolutas, la más reciente primero).
    pub recent: Vec<String>,
    /// Tamaños de las secciones (anchos y altos en px) elegidos por el usuario.
    pub layout: HashMap<String, u32>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            root_folder: None,
            root_folders: Vec::new(),
            first_run_completed: false,
            volume: 0.8,
            theme: Theme::Dark,
            accent: "#ff8a3d".to_string(),
            sections: Sections::default(),
            seek_style: SeekStyle::default(),
            artist_view: ArtistView::default(),
            browse_mode: BrowseMode::default(),
            equalizer: EqualizerSettings::default(),
            volume_open: false,
            remember_session: true,
            lyrics_font_size: 14,
            lyrics_align: LyricsAlign::default(),
            lyrics_glow: false,
            genre_shape: GenreShape::default(),
            background_theme: BackgroundTheme::default(),
            player_compact: false,
            time_remaining: false,
            crossfade_ms: 0,
            eq_presets: Vec::new(),
            shortcuts: HashMap::new(),
            recent: Vec::new(),
            layout: HashMap::new(),
        }
    }
}

impl Config {
    fn sanitize(&mut self) {
        self.version = CONFIG_VERSION;
        self.volume = if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0)
        } else {
            0.8
        };
        if self.accent.len() != 7 || !self.accent.starts_with('#') {
            self.accent = "#ff8a3d".to_string();
        }
        if let Some(root) = &self.root_folder {
            if !root.is_absolute() {
                self.root_folder = None;
            }
        }
        // Coherencia entre la carpeta activa y la lista de bibliotecas.
        if self.root_folders.is_empty() {
            if let Some(root) = &self.root_folder {
                self.root_folders.push(root.clone());
            }
        }
        self.root_folders.retain(|root| root.is_absolute());
        let mut seen = HashSet::new();
        self.root_folders.retain(|root| seen.insert(root.clone()));
        match &self.root_folder {
            Some(active) => {
                if !self.root_folders.contains(active) {
                    self.root_folders.push(active.clone());
                }
            }
            None => self.root_folder = self.root_folders.first().cloned(),
        }
        self.equalizer = self.equalizer.clone().sanitized();
        self.lyrics_font_size = self.lyrics_font_size.clamp(10, 28);
        self.crossfade_ms = self.crossfade_ms.min(12_000);
        let mut seen_presets = HashSet::new();
        self.eq_presets = std::mem::take(&mut self.eq_presets)
            .into_iter()
            .map(EqPreset::sanitized)
            .filter(|preset| {
                !preset.name.is_empty() && seen_presets.insert(preset.name.to_lowercase())
            })
            .take(20)
            .collect();
        self.shortcuts
            .retain(|action, code| action.len() <= 40 && code.len() <= 40);
        let mut seen_recent = HashSet::new();
        self.recent = std::mem::take(&mut self.recent)
            .into_iter()
            .filter(|path| seen_recent.insert(path.clone()))
            .take(50)
            .collect();
    }
}

pub struct LoadedConfig {
    pub config: Config,
    pub warning: Option<String>,
}

/// Carga `config.json` o crea uno por defecto. Si el JSON es inválido se
/// conserva como `*.invalido-<fecha>` y se devuelve un aviso para la interfaz.
pub fn load_or_init(paths: &AppPaths) -> io::Result<LoadedConfig> {
    let path = paths.config_file();
    match storage::read_json::<Config>(&path) {
        Ok(Some(mut config)) => {
            config.sanitize();
            Ok(LoadedConfig {
                config,
                warning: None,
            })
        }
        Ok(None) => {
            let config = Config::default();
            storage::atomic_write_json(&path, &config)?;
            Ok(LoadedConfig {
                config,
                warning: None,
            })
        }
        Err(error) => {
            let preserved = storage::preserve_invalid_file(&path)?;
            let config = Config::default();
            storage::atomic_write_json(&path, &config)?;
            Ok(LoadedConfig {
                config,
                warning: Some(match preserved {
                    Some(file) => format!(
                        "La configuración no era válida ({error}); se conservó en {} y se recreó la predeterminada.",
                        file.display()
                    ),
                    None => format!("La configuración no era válida ({error}); se recreó la predeterminada."),
                }),
            })
        }
    }
}

pub fn save(paths: &AppPaths, config: &Config) -> io::Result<()> {
    storage::atomic_write_json(&paths.config_file(), config)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_paths(dir: &tempfile::TempDir) -> AppPaths {
        AppPaths::for_tests(&dir.path().join("cfg"), &dir.path().join("cache"))
    }

    #[test]
    fn creates_default_config_on_first_run() {
        let dir = tempfile::tempdir().unwrap();
        let paths = test_paths(&dir);
        let loaded = load_or_init(&paths).unwrap();
        assert!(!loaded.config.first_run_completed);
        assert!(loaded.config.root_folder.is_none());
        assert!(paths.config_file().is_file());
        assert!(loaded.warning.is_none());
    }

    #[test]
    fn roundtrips_and_sanitizes() {
        let dir = tempfile::tempdir().unwrap();
        let paths = test_paths(&dir);
        let config = Config {
            root_folder: Some(PathBuf::from("/mnt/DATA/Musica")),
            first_run_completed: true,
            volume: 3.0,
            ..Default::default()
        };
        save(&paths, &config).unwrap();

        let loaded = load_or_init(&paths).unwrap();
        assert_eq!(loaded.config.volume, 1.0);
        assert_eq!(
            loaded.config.root_folder,
            Some(PathBuf::from("/mnt/DATA/Musica"))
        );
        assert!(loaded.config.first_run_completed);
    }

    #[test]
    fn preserves_invalid_config() {
        let dir = tempfile::tempdir().unwrap();
        let paths = test_paths(&dir);
        std::fs::create_dir_all(paths.config_dir()).unwrap();
        std::fs::write(paths.config_file(), b"{ roto").unwrap();

        let loaded = load_or_init(&paths).unwrap();
        assert!(loaded.warning.is_some());
        assert_eq!(loaded.config, Config::default());
        let preserved: Vec<_> = std::fs::read_dir(paths.config_dir())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains(".invalido-"))
            .collect();
        assert_eq!(preserved.len(), 1);
    }
}
