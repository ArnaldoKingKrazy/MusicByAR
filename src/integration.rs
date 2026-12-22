//! Integración con el escritorio: entrada `.desktop` e icono en
//! `$XDG_DATA_HOME`, para que MusicByAR aparezca en «Abrir con…».

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

const DESKTOP_NAME: &str = "musicbyar.desktop";
const MIME_TYPES: &str = "audio/mpeg;audio/flac;audio/ogg;audio/opus;audio/mp4;audio/x-m4a;audio/aac;audio/wav;audio/x-wav;audio/webm;application/ogg;";

#[derive(Clone, Debug, Serialize)]
pub struct IntegrationStatus {
    pub integrated: bool,
    pub desktop_file: String,
    pub icon_file: String,
}

pub fn data_home() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join(".local/share")
        })
}

pub fn desktop_file() -> PathBuf {
    data_home().join("applications").join(DESKTOP_NAME)
}

pub fn icon_file() -> PathBuf {
    data_home()
        .join("icons/hicolor/128x128/apps/musicbyar.png")
}

pub fn icon_svg_file() -> PathBuf {
    data_home()
        .join("icons/hicolor/scalable/apps/musicbyar.svg")
}

pub fn status() -> IntegrationStatus {
    IntegrationStatus {
        integrated: desktop_file().is_file(),
        desktop_file: desktop_file().to_string_lossy().to_string(),
        icon_file: icon_file().to_string_lossy().to_string(),
    }
}

/// Ruta que debe usar el lanzador: el AppImage real o el ejecutable.
fn launcher_path(executable: &Path) -> PathBuf {
    std::env::var_os("APPIMAGE")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| executable.to_path_buf())
}

/// Escapa una ruta para el campo `Exec=` de la entrada de escritorio.
fn desktop_quote(path: &Path) -> String {
    let text = path.to_string_lossy();
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Crea la entrada `.desktop` y el icono del usuario.
pub fn integrate(static_dir: &Path, executable: &Path) -> Result<IntegrationStatus, String> {
    let launcher = desktop_quote(&launcher_path(executable));
    let desktop = desktop_file();
    let icon = icon_file();
    if let Some(parent) = desktop.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    if let Some(parent) = icon.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let source_icon = static_dir.join("icon.png");
    if source_icon.is_file() {
        std::fs::copy(&source_icon, &icon).map_err(|error| error.to_string())?;
    }
    // SVG escalable: KDE lo prefiere para el lanzador.
    let source_svg = static_dir.join("icon.svg");
    if source_svg.is_file() {
        let target = icon_svg_file();
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        std::fs::copy(&source_svg, &target).map_err(|error| error.to_string())?;
    }

    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name=MusicByAR\n\
         GenericName=Reproductor de música\n\
         Comment=Reproductor de música local-first\n\
         Exec={launcher} %U\n\
         Icon=musicbyar\n\
         Terminal=false\n\
         Categories=AudioVideo;Audio;Player;\n\
         Keywords=music;musica;player;reproductor;audio;\n\
         StartupNotify=true\n\
         StartupWMClass=musicbyar\n\
         MimeType={MIME_TYPES}\n\
         Actions=play;enqueue;\n\
         \n\
         [Desktop Action play]\n\
         Name=Reproducir\n\
         Exec={launcher} --play-now %U\n\
         \n\
         [Desktop Action enqueue]\n\
         Name=Añadir a la cola\n\
         Exec={launcher} --enqueue %U\n"
    );
    crate::storage::atomic_write_bytes(&desktop, content.as_bytes())
        .map_err(|error| error.to_string())?;
    update_database();
    Ok(status())
}

/// Quita la entrada `.desktop` y el icono.
pub fn remove() -> Result<IntegrationStatus, String> {
    let _ = std::fs::remove_file(desktop_file());
    let _ = std::fs::remove_file(icon_file());
    let _ = std::fs::remove_file(icon_svg_file());
    update_database();
    Ok(status())
}

fn update_database() {
    if let Some(parent) = desktop_file().parent() {
        let _ = Command::new("update-desktop-database").arg(parent).spawn();
    }
    // KDE mantiene su propia caché del menú de aplicaciones.
    let _ = Command::new("kbuildsycoca6")
        .arg("--noincremental")
        .spawn();
    // Caché de iconos del tema del usuario.
    if let Some(theme_root) = icon_file().ancestors().nth(3) {
        let _ = Command::new("gtk-update-icon-cache")
            .args(["-q", "-t", "-f"])
            .arg(theme_root)
            .spawn();
    }
}
