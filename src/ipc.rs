//! Instancia única mediante un socket Unix en
//! `$XDG_RUNTIME_DIR/musicbyar.sock`.
//!
//! El proceso nuevo envía los archivos recibidos por línea de comandos a la
//! instancia activa y termina. Si el socket está muerto se elimina y se
//! vuelve a crear.

use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpcMode {
    PlayNow,
    Enqueue,
    /// Cambiar la biblioteca activa a la carpeta indicada.
    Library,
}

impl IpcMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::PlayNow => "play",
            Self::Enqueue => "enqueue",
            Self::Library => "library",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "play" => Some(Self::PlayNow),
            "enqueue" => Some(Self::Enqueue),
            "library" => Some(Self::Library),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IpcRequest {
    pub mode: IpcMode,
    pub paths: Vec<PathBuf>,
}

/// Intenta entregar una petición a la instancia activa.
/// Devuelve `true` si el socket respondió y la petición se envió.
pub fn send_request(socket: &Path, mode: IpcMode, paths: &[PathBuf]) -> bool {
    let Ok(mut stream) = UnixStream::connect(socket) else {
        return false;
    };
    if writeln!(stream, "{}", mode.as_str()).is_err() {
        return false;
    }
    for path in paths {
        if writeln!(stream, "{}", path.display()).is_err() {
            return false;
        }
    }
    stream.flush().is_ok()
}

/// Arranca el listener del socket en un hilo propio (bloqueante).
pub fn spawn_listener(socket: PathBuf, requests: Sender<IpcRequest>) -> io::Result<()> {
    let listener = bind(&socket)?;
    std::thread::Builder::new()
        .name("ipc-listener".to_string())
        .spawn(move || accept_loop(listener, requests))?;
    Ok(())
}

fn bind(socket: &Path) -> io::Result<UnixListener> {
    if socket.exists() {
        // Si el socket responde hay otra instancia; si no, es viejo.
        if UnixStream::connect(socket).is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                "ya hay otra instancia de MusicByAR en ejecución",
            ));
        }
        let _ = std::fs::remove_file(socket);
    }
    if let Some(parent) = socket.parent() {
        std::fs::create_dir_all(parent)?;
    }
    UnixListener::bind(socket)
}

fn accept_loop(listener: UnixListener, requests: Sender<IpcRequest>) {
    for stream in listener.incoming().flatten() {
        if let Some(request) = read_request(stream) {
            if requests.send(request).is_err() {
                break;
            }
        }
    }
}

fn read_request(stream: UnixStream) -> Option<IpcRequest> {
    let reader = BufReader::new(stream);
    let mut lines = reader.lines().map_while(Result::ok);
    let mode = IpcMode::parse(&lines.next()?)?;
    let paths = lines
        .filter(|line| !line.trim().is_empty())
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    if paths.is_empty() {
        return None;
    }
    Some(IpcRequest { mode, paths })
}

/// Elimina el socket al salir.
pub struct SocketGuard(pub PathBuf);

impl Drop for SocketGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn delivers_requests_through_the_socket() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("musicbyar.sock");
        let (tx, rx) = mpsc::channel();
        spawn_listener(socket.clone(), tx).unwrap();

        let paths = vec![
            PathBuf::from("/musica/a.mp3"),
            PathBuf::from("/musica/b.mp3"),
        ];
        assert!(send_request(&socket, IpcMode::Enqueue, &paths));

        let request = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(request.mode, IpcMode::Enqueue);
        assert_eq!(request.paths, paths);
    }

    #[test]
    fn send_fails_without_a_listener() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!send_request(
            &dir.path().join("no.sock"),
            IpcMode::PlayNow,
            &[PathBuf::from("/x.mp3")]
        ));
    }
}
