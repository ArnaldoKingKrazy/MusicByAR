//! Ventana nativa (GTK4 + WebKitGTK 6.0) para la interfaz local.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};

use gtk::gio;
use gtk::{Application, ApplicationWindow, InterfaceColorScheme};
use gtk4 as gtk;
use serde::{Deserialize, Serialize};
use webkit6::glib;
use webkit6::prelude::*;
use webkit6::WebView;

const APP_ID: &str = "musicbyar";

/// Órdenes para la ventana nativa (se aplican en el hilo de GTK).
enum WindowCommand {
    Size(i32, i32),
    Maximize,
}

static WINDOW_COMMANDS: OnceLock<Mutex<Sender<WindowCommand>>> = OnceLock::new();

/// Pide redimensionar la ventana nativa; si no hay ventana (modo navegador)
/// no hace nada.
pub fn request_size(width: i32, height: i32) {
    if let Some(sender) = WINDOW_COMMANDS.get() {
        if let Ok(sender) = sender.lock() {
            let _ = sender.send(WindowCommand::Size(width, height));
        }
    }
}

/// Pide maximizar la ventana nativa.
pub fn request_maximize() {
    if let Some(sender) = WINDOW_COMMANDS.get() {
        if let Ok(sender) = sender.lock() {
            let _ = sender.send(WindowCommand::Maximize);
        }
    }
}

/// Atiende las órdenes pendientes desde el bucle principal de GTK.
fn handle_commands(receiver: Receiver<WindowCommand>, window: ApplicationWindow) {
    glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
        while let Ok(command) = receiver.try_recv() {
            match command {
                WindowCommand::Maximize => window.maximize(),
                WindowCommand::Size(width, height) => {
                    let width = width.max(360);
                    let height = height.max(320);
                    // Una ventana maximizada o a pantalla completa ignora las
                    // peticiones de tamaño: primero se restaura y luego se
                    // aplica el tamaño en el siguiente ciclo del bucle.
                    window.unmaximize();
                    window.unfullscreen();
                    let window = window.clone();
                    glib::timeout_add_local(
                        std::time::Duration::from_millis(150),
                        move || {
                            // `set_default_size` solo no redimensiona una
                            // ventana ya visible en GTK4; la petición de
                            // tamaño sí, y se libera enseguida para que la
                            // ventana siga siendo redimensionable.
                            window.set_default_size(width, height);
                            window.set_size_request(width, height);
                            let window = window.clone();
                            glib::timeout_add_local(
                                std::time::Duration::from_millis(250),
                                move || {
                                    window.set_size_request(-1, -1);
                                    glib::ControlFlow::Break
                                },
                            );
                            glib::ControlFlow::Break
                        },
                    );
                }
            }
        }
        glib::ControlFlow::Continue
    });
}

/// Tamaño y estado de la ventana nativa entre ejecuciones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub width: i32,
    pub height: i32,
    #[serde(default)]
    pub maximized: bool,
}

/// Indica si hay una sesión gráfica disponible para abrir la ventana nativa.
pub fn has_display() -> bool {
    let has_env = |name: &str| {
        std::env::var_os(name)
            .map(|value| !value.is_empty())
            .unwrap_or(false)
    };
    has_env("WAYLAND_DISPLAY") || has_env("DISPLAY")
}

/// Abre la interfaz en una ventana propia y bloquea hasta que se cierra.
/// Devuelve el tamaño final para recordarlo en la próxima ejecución.
pub fn run(url: &str, geometry: Option<WindowGeometry>) -> Result<Option<WindowGeometry>, String> {
    let app = Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();

    let url = url.to_string();
    let saved = Rc::new(RefCell::new(None));
    let saved_for_window = Rc::clone(&saved);

    // Órdenes de tamaño desde el servidor (modo mini).
    let (sender, receiver) = mpsc::channel();
    let _ = WINDOW_COMMANDS.set(Mutex::new(sender));
    let receiver = Rc::new(RefCell::new(Some(receiver)));
    let receiver_for_window = Rc::clone(&receiver);

    app.connect_activate(move |app| {
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_interface_color_scheme(InterfaceColorScheme::Dark);
        }

        let (default_width, default_height) = geometry
            .map(|geometry| (geometry.width, geometry.height))
            .unwrap_or((1280, 800));
        let window = ApplicationWindow::builder()
            .application(app)
            .title("MusicByAR")
            .default_width(default_width)
            .default_height(default_height)
            .resizable(true)
            .width_request(640)
            .height_request(420)
            .build();
        if geometry.map(|geometry| geometry.maximized).unwrap_or(false) {
            window.maximize();
        }
        {
            let saved = Rc::clone(&saved_for_window);
            window.connect_close_request(move |window| {
                let (width, height) = window
                    .surface()
                    .map(|surface| (surface.width(), surface.height()))
                    .unwrap_or((window.width(), window.height()));
                *saved.borrow_mut() = Some(WindowGeometry {
                    width: width.max(640),
                    height: height.max(420),
                    maximized: window.is_maximized(),
                });
                glib::Propagation::Proceed
            });
        }

        let webview = WebView::new();
        webview.set_background_color(&gtk::gdk::RGBA::new(0.035, 0.039, 0.05, 1.0));
        if let Some(settings) = webkit6::prelude::WebViewExt::settings(&webview) {
            settings.set_enable_developer_extras(false);
        }
        webview.load_uri(&url);

        window.set_child(Some(&webview));
        window.present();

        if let Some(receiver) = receiver_for_window.borrow_mut().take() {
            handle_commands(receiver, window.clone());
        }
    });

    // No pasar los argumentos propios del servidor (--port, --no-open…) a
    // GTK, que los interpretaría como opciones desconocidas.
    let program = std::env::args()
        .next()
        .unwrap_or_else(|| "musicbyar".to_string());
    app.run_with_args(&[program]);
    let geometry = *saved.borrow();
    Ok(geometry)
}
