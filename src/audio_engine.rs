//! Motor de audio nativo con `rodio`.
//!
//! El hilo de audio es el único dueño del `OutputStream` (que no es `Send` en
//! todas las plataformas). El resto de la aplicación se comunica con él por
//! un canal de comandos y lee un resumen compartido del estado.
//!
//! La posición se calcula con relojes propios (base + tiempo transcurrido)
//! en lugar de depender del contador interno del `Sink`: así el avance es
//! continuo, el arrastre responde al instante y un seek conocido no hace
//! saltar la barra hacia atrás.

use std::fs::File;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use rodio::{Decoder, OutputStreamBuilder, Sink, Source};
use rodio::mixer::Mixer;
use serde::{Deserialize, Serialize};

use crate::equalizer::{EqHandle, Equalized, EqualizerSettings};

/// Pista de la cola con lo mínimo que necesita la interfaz.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueTrack {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub genre: String,
    pub duration_ms: u64,
    #[serde(default)]
    pub artist_id: String,
    #[serde(default)]
    pub album: Option<String>,
}

/// Última cola y posición guardadas para reanudar la sesión.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionState {
    pub queue: Vec<QueueTrack>,
    pub current: Option<usize>,
    pub position_ms: u64,
}

/// Modo de repetición de la cola.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

/// Estado del reproductor que consulta la API y MPRIS.
#[derive(Clone, Debug, Default, Serialize)]
pub struct PlayerSnapshot {
    pub queue: Vec<QueueTrack>,
    pub current: Option<usize>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub playing: bool,
    pub volume: f32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    /// Índice de la siguiente pista según aleatorio/repetición.
    pub next: Option<usize>,
    pub error: Option<String>,
}

impl PlayerSnapshot {
    pub fn current_track(&self) -> Option<&QueueTrack> {
        self.current.and_then(|index| self.queue.get(index))
    }
}

enum Command {
    Replace(Vec<QueueTrack>, Option<usize>),
    Append(Vec<QueueTrack>),
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Prev,
    Seek(u64),
    Volume(f32),
    Jump(usize),
    ToggleShuffle,
    CycleRepeat,
    Restore(Vec<QueueTrack>, Option<usize>, u64),
    Remove(usize),
    Move(usize, usize),
    SetCrossfade(u32),
    Preview {
        samples: Vec<f32>,
        sample_rate: u32,
        channels: u16,
    },
    StopPreview,
    UpdateTrack {
        path: String,
        title: Option<String>,
        artist: Option<String>,
        album: Option<String>,
        genre: Option<String>,
        duration_ms: Option<u64>,
    },
}

/// Estado mínimo para actualizar la barra sin enviar toda la cola.
#[derive(Clone, Debug, Default, Serialize)]
pub struct PlayerPosition {
    pub position_ms: u64,
    pub duration_ms: u64,
    pub playing: bool,
    pub current: Option<usize>,
}

/// Handle clonable para controlar el reproductor desde la API, el IPC y MPRIS.
#[derive(Clone)]
pub struct PlayerHandle {
    tx: mpsc::Sender<Command>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    eq: EqHandle,
}

impl PlayerHandle {
    /// Arranca el hilo de audio. Si no hay dispositivo de salida, el error
    /// queda en el snapshot y la aplicación sigue funcionando.
    pub fn spawn(volume: f32) -> Self {
        let (tx, rx) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(PlayerSnapshot {
            volume: volume.clamp(0.0, 1.0),
            ..PlayerSnapshot::default()
        }));
        let thread_snapshot = Arc::clone(&snapshot);
        let eq = EqHandle::new(EqualizerSettings::default());
        let thread_eq = eq.clone();
        thread::Builder::new()
            .name("audio-engine".to_string())
            .spawn(move || audio_loop(rx, thread_snapshot, volume, thread_eq))
            .expect("no se pudo crear el hilo de audio");
        Self { tx, snapshot, eq }
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        self.snapshot
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Solo los datos que cambian con la reproducción (sin clonar la cola).
    pub fn position(&self) -> PlayerPosition {        self.snapshot
            .lock()
            .map(|state| PlayerPosition {
                position_ms: state.position_ms,
                duration_ms: state.duration_ms,
                playing: state.playing,
                current: state.current,
            })
            .unwrap_or_default()
    }

    /// Ruta de la pista actual (sin clonar la cola entera).
    pub fn current_path(&self) -> Option<String> {
        self.snapshot
            .lock()
            .ok()
            .and_then(|state| state.current_track().map(|track| track.path.clone()))
    }

    pub fn replace(&self, tracks: Vec<QueueTrack>, start: Option<usize>) {
        if let Ok(mut state) = self.snapshot.lock() {
            state.current = if tracks.is_empty() {
                None
            } else {
                Some(start.unwrap_or(0).min(tracks.len() - 1))
            };
            state.queue = tracks.clone();
            state.position_ms = 0;
        }
        let _ = self.tx.send(Command::Replace(tracks, start));
    }

    pub fn append(&self, tracks: Vec<QueueTrack>) {
        if let Ok(mut state) = self.snapshot.lock() {
            state.queue.extend(tracks.clone());
            if state.current.is_none() && !state.queue.is_empty() {
                state.current = Some(0);
            }
        }
        let _ = self.tx.send(Command::Append(tracks));
    }

    pub fn play(&self) {
        let _ = self.tx.send(Command::Play);
    }

    pub fn pause(&self) {
        let _ = self.tx.send(Command::Pause);
    }

    pub fn toggle(&self) {
        let _ = self.tx.send(Command::Toggle);
    }

    pub fn stop(&self) {
        if let Ok(mut state) = self.snapshot.lock() {
            state.playing = false;
            state.current = None;
            state.position_ms = 0;
        }
        let _ = self.tx.send(Command::Stop);
    }

    pub fn next(&self) {
        let _ = self.tx.send(Command::Next);
    }

    pub fn prev(&self) {
        let _ = self.tx.send(Command::Prev);
    }

    /// Pide un salto exacto en milisegundos. El snapshot se actualiza al
    /// momento para que la interfaz no muestre la posición anterior.
    pub fn seek(&self, position_ms: u64) {
        if let Ok(mut state) = self.snapshot.lock() {
            state.position_ms = position_ms;
        }
        let _ = self.tx.send(Command::Seek(position_ms));
    }

    pub fn set_volume(&self, volume: f32) {
        let volume = volume.clamp(0.0, 1.0);
        if let Ok(mut state) = self.snapshot.lock() {
            state.volume = volume;
        }
        let _ = self.tx.send(Command::Volume(volume));
    }

    /// Duración del fundido cruzado (0 lo desactiva).
    pub fn set_crossfade(&self, ms: u32) {
        let _ = self.tx.send(Command::SetCrossfade(ms));
    }

    /// Reproduce una muestra del editor de audio (la cola no se toca).
    pub fn preview(&self, samples: Vec<f32>, sample_rate: u32, channels: u16) {
        let _ = self.tx.send(Command::Preview {
            samples,
            sample_rate,
            channels,
        });
    }

    pub fn stop_preview(&self) {
        let _ = self.tx.send(Command::StopPreview);
    }

    /// Reproduce directamente la pista `index` de la cola actual.
    pub fn jump(&self, index: usize) {
        if let Ok(mut state) = self.snapshot.lock() {
            if index < state.queue.len() {
                state.current = Some(index);
                state.position_ms = 0;
            }
        }
        let _ = self.tx.send(Command::Jump(index));
    }

    /// Restaura la última cola y posición, en pausa.
    pub fn restore(&self, session: SessionState) {
        if session.queue.is_empty() {
            return;
        }
        let current = Some(
            session
                .current
                .unwrap_or(0)
                .min(session.queue.len() - 1),
        );
        if let Ok(mut state) = self.snapshot.lock() {
            state.queue = session.queue.clone();
            state.current = current;
            state.position_ms = session.position_ms;
            state.playing = false;
        }
        let _ = self.tx.send(Command::Restore(
            session.queue,
            current,
            session.position_ms,
        ));
    }

    /// Quita una pista de la cola (si era la actual, pasa a la siguiente).
    pub fn remove(&self, index: usize) {
        if let Ok(mut state) = self.snapshot.lock() {
            if index < state.queue.len() {
                state.queue.remove(index);
                if let Some(current) = state.current {
                    if index < current {
                        state.current = Some(current - 1);
                    } else if index == current {
                        state.current = if state.queue.is_empty() {
                            None
                        } else {
                            Some(index.min(state.queue.len() - 1))
                        };
                    }
                }
            }
        }
        let _ = self.tx.send(Command::Remove(index));
    }

    /// Reordena una pista de la cola (arrastrar y soltar).
    pub fn move_track(&self, from: usize, to: usize) {
        if let Ok(mut state) = self.snapshot.lock() {
            if from < state.queue.len() && to < state.queue.len() && from != to {
                let track = state.queue.remove(from);
                state.queue.insert(to, track);
                if let Some(current) = state.current {
                    state.current = Some(moved_index(current, from, to));
                }
            }
        }
        let _ = self.tx.send(Command::Move(from, to));
    }

    /// Refleja en la cola las etiquetas recién editadas de una pista.
    pub fn update_track_metadata(
        &self,
        path: &str,
        title: &str,
        artist: &str,
        album: Option<&str>,
        genre: &str,
    ) {
        if let Ok(mut state) = self.snapshot.lock() {
            for track in &mut state.queue {
                if track.path == path {
                    track.title = title.to_string();
                    track.artist = artist.to_string();
                    track.album = album.map(str::to_string);
                    track.genre = genre.to_string();
                }
            }
        }
        let _ = self.tx.send(Command::UpdateTrack {
            path: path.to_string(),
            title: Some(title.to_string()),
            artist: Some(artist.to_string()),
            album: album.map(str::to_string),
            genre: Some(genre.to_string()),
            duration_ms: None,
        });
    }

    /// Actualiza la duración de una pista de la cola (tras editarla).
    pub fn update_track_duration(&self, path: &str, duration_ms: u64) {
        if let Ok(mut state) = self.snapshot.lock() {
            for track in &mut state.queue {
                if track.path == path {
                    track.duration_ms = duration_ms;
                }
            }
            let is_current = state
                .current
                .and_then(|index| state.queue.get(index))
                .map(|track| track.path == path)
                .unwrap_or(false);
            if is_current {
                state.duration_ms = duration_ms;
            }
        }
        let _ = self.tx.send(Command::UpdateTrack {
            path: path.to_string(),
            title: None,
            artist: None,
            album: None,
            genre: None,
            duration_ms: Some(duration_ms),
        });
    }

    /// Alterna el modo aleatorio.
    pub fn toggle_shuffle(&self) {        if let Ok(mut state) = self.snapshot.lock() {
            state.shuffle = !state.shuffle;
        }
        let _ = self.tx.send(Command::ToggleShuffle);
    }

    /// Cicla la repetición: desactivada → toda la cola → una pista.
    pub fn cycle_repeat(&self) {
        if let Ok(mut state) = self.snapshot.lock() {
            state.repeat = state.repeat.next();
        }
        let _ = self.tx.send(Command::CycleRepeat);
    }

    /// Aplica los ajustes del ecualizador en caliente.
    pub fn set_equalizer(&self, settings: EqualizerSettings) {
        self.eq.set(settings);
    }
}

struct Engine {
    sink: Sink,
    mixer: Mixer,
    preview: Option<Sink>,
    queue: Vec<QueueTrack>,
    current: Option<usize>,
    playing: bool,
    volume: f32,
    duration_ms: u64,
    eq: EqHandle,
    shuffle: bool,
    repeat: RepeatMode,
    /// Orden aleatorio de reproducción y posición dentro de él.
    order: Vec<usize>,
    order_pos: usize,
    /// Fundido cruzado configurado (0 = desactivado).
    crossfade: Duration,
    fade: Option<Fade>,
    /// Posición al empezar el tramo actual (tras cargar o buscar).
    position_base: Duration,
    /// Momento en que arrancó el tramo actual; `None` si está en pausa.
    started_at: Option<Instant>,
    error: Option<String>,
}

/// Fundido cruzado en curso: la pista entrante suena en un segundo `Sink`.
struct Fade {
    sink: Sink,
    index: usize,
    started: Instant,
    duration: Duration,
}

impl Engine {
    fn position(&self) -> Duration {
        let elapsed = self
            .started_at
            .map(|start| start.elapsed())
            .unwrap_or_default();
        let position = self.position_base + elapsed;
        if self.duration_ms > 0 {
            position.min(Duration::from_millis(self.duration_ms))
        } else {
            position
        }
    }

    fn load(&mut self, index: usize) {
        self.load_with(index, true);
    }

    /// Carga la pista; con `autoplay: false` queda en pausa (para restaurar
    /// la sesión anterior sin que suene de golpe).
    fn load_with(&mut self, index: usize, autoplay: bool) {
        self.stop_preview();
        // `stop()` deja el Sink inutilizable; `clear()` lo vacía y lo pausa,
        // y después se reanuda con `play()`.
        self.cancel_fade();
        self.sink.clear();
        self.position_base = Duration::ZERO;
        self.started_at = None;
        self.duration_ms = 0;

        let Some(track) = self.queue.get(index).cloned() else {
            self.current = None;
            self.playing = false;
            return;
        };
        self.current = Some(index);
        self.duration_ms = track.duration_ms;

        let file = match File::open(&track.path) {
            Ok(file) => file,
            Err(error) => {
                self.error = Some(format!("No se pudo abrir {}: {error}", track.path));
                self.playing = false;
                return;
            }
        };
        // `File` directo (sin BufReader): rodio lo envuelve con las
        // optimizaciones de búsqueda que permiten retroceder en la pista.
        let decoder = match Decoder::try_from(file) {
            Ok(decoder) => decoder,
            Err(error) => {
                self.error = Some(format!("Formato no reproducible ({}): {error}", track.path));
                self.playing = false;
                return;
            }
        };
        if self.duration_ms == 0 {
            self.duration_ms = decoder
                .total_duration()
                .map(|duration| duration.as_millis() as u64)
                .unwrap_or(0);
        }
        self.sink.append(Equalized::new(decoder, self.eq.clone()));
        if autoplay {
            self.sink.play();
            self.playing = true;
            self.started_at = Some(Instant::now());
        } else {
            self.sink.pause();
            self.playing = false;
            self.started_at = None;
        }
        self.error = None;
    }

    /// Avanza o retrocede una pista (manual), respetando el orden aleatorio.
    fn step(&mut self, direction: i32) {
        if self.queue.is_empty() {
            return;
        }
        let index = if self.shuffle && self.order.len() == self.queue.len() {
            let length = self.order.len() as i32;
            self.order_pos = (self.order_pos as i32 + direction).rem_euclid(length) as usize;
            self.order[self.order_pos]
        } else {
            let length = self.queue.len() as i32;
            let current = self.current.unwrap_or(0) as i32;
            (current + direction).rem_euclid(length) as usize
        };
        self.load(index);
    }

    /// Fin natural de una pista: aplica la repetición y el aleatorio.
    fn on_track_end(&mut self) {
        match self.repeat {
            RepeatMode::One => {
                if let Some(current) = self.current {
                    self.load(current);
                }
            }
            RepeatMode::All => self.step(1),
            RepeatMode::Off => {
                let last = if self.shuffle && self.order.len() == self.queue.len() {
                    self.order_pos + 1 >= self.order.len()
                } else {
                    self.current
                        .map(|index| index + 1 >= self.queue.len())
                        .unwrap_or(true)
                };
                if last {
                    self.position_base = Duration::from_millis(self.duration_ms);
                    self.started_at = None;
                    self.playing = false;
                } else {
                    self.step(1);
                }
            }
        }
    }

    fn rebuild_order(&mut self) {
        if self.shuffle && !self.queue.is_empty() {
            self.order = shuffled_order(self.queue.len(), self.current);
            self.order_pos = 0;
        } else {
            self.order.clear();
            self.order_pos = 0;
        }
    }

    fn sync_order_pos(&mut self, index: usize) {
        if self.shuffle {
            if let Some(position) = self.order.iter().position(|&value| value == index) {
                self.order_pos = position;
            }
        }
    }

    fn pause(&mut self) {
        self.cancel_fade();
        if self.started_at.is_some() {
            self.position_base = self.position();
        }
        self.started_at = None;
        self.sink.pause();
    }

    fn resume(&mut self) {
        if self.started_at.is_none() {
            self.started_at = Some(Instant::now());
        }
        self.sink.play();
    }

    fn seek(&mut self, target: Duration) {
        self.cancel_fade();
        if self.sink.try_seek(target).is_ok() {
            self.position_base = match self.duration_ms {
                0 => target,
                duration => target.min(Duration::from_millis(duration)),
            };
            self.started_at = if self.playing {
                Some(Instant::now())
            } else {
                None
            };
        }
    }

    /// Índice que seguiría según aleatorio y repetición (vista previa).
    fn peek_next(&self) -> Option<usize> {
        if self.queue.is_empty() {
            return None;
        }
        if self.shuffle && self.order.len() == self.queue.len() {
            if self.order_pos + 1 < self.order.len() {
                return Some(self.order[self.order_pos + 1]);
            }
            return (self.repeat == RepeatMode::All).then(|| self.order[0]);
        }
        match self.current {
            Some(current) if current + 1 < self.queue.len() => Some(current + 1),
            Some(_) if self.repeat == RepeatMode::All => Some(0),
            _ => None,
        }
    }

    /// Arranca el fundido cruzado cuando se acerca el final de la pista.
    fn maybe_crossfade(&mut self, mixer: &Mixer) {
        if self.fade.is_some() || self.crossfade.is_zero() || self.repeat == RepeatMode::One {
            return;
        }
        if self.current.is_none() || self.duration_ms == 0 {
            return;
        }
        let duration = Duration::from_millis(self.duration_ms);
        if self.position() + self.crossfade < duration {
            return;
        }
        let Some(next) = self.peek_next() else {
            return;
        };
        if Some(next) == self.current {
            return;
        }
        let Some(track) = self.queue.get(next).cloned() else {
            return;
        };
        let Ok(file) = File::open(&track.path) else {
            return;
        };
        let Ok(decoder) = Decoder::try_from(file) else {
            return;
        };
        let sink = Sink::connect_new(mixer);
        sink.append(Equalized::new(decoder, self.eq.clone()));
        sink.set_volume(0.0);
        sink.play();
        self.fade = Some(Fade {
            sink,
            index: next,
            started: Instant::now(),
            duration: self.crossfade,
        });
    }

    /// Avanza el fundido y promueve la pista entrante al terminar.
    fn tick_fade(&mut self) {
        let Some(fade) = &self.fade else {
            return;
        };
        let elapsed = fade.started.elapsed();
        let progress = (elapsed.as_secs_f32() / fade.duration.as_secs_f32()).min(1.0);
        self.sink.set_volume(self.volume * (1.0 - progress));
        fade.sink.set_volume(self.volume * progress);
        if progress < 1.0 {
            return;
        }
        let Some(fade) = self.fade.take() else {
            return;
        };
        self.sink.stop();
        self.sink = fade.sink;
        self.sink.set_volume(self.volume);
        self.current = Some(fade.index);
        self.duration_ms = self
            .queue
            .get(fade.index)
            .map(|track| track.duration_ms)
            .unwrap_or(0);
        self.position_base = elapsed;
        self.started_at = Some(Instant::now());
        self.playing = true;
        self.sync_order_pos(fade.index);
    }

    fn cancel_fade(&mut self) {
        if let Some(fade) = self.fade.take() {
            fade.sink.stop();
        }
        self.sink.set_volume(self.volume);
    }

    fn stop_preview(&mut self) {
        if let Some(sink) = self.preview.take() {
            sink.stop();
        }
    }
}

/// Orden aleatorio Fisher-Yates; si se indica `keep`, esa pista va primero.
fn shuffled_order(length: usize, keep: Option<usize>) -> Vec<usize> {
    let mut values: Vec<usize> = (0..length).collect();
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos() as u64)
        .unwrap_or(1)
        ^ (u64::from(std::process::id()) << 16);
    for index in (1..length).rev() {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let swap = ((seed >> 33) as usize) % (index + 1);
        values.swap(index, swap);
    }
    if let Some(keep) = keep {
        if let Some(position) = values.iter().position(|&value| value == keep) {
            values.swap(0, position);
        }
    }
    values
}

fn publish(snapshot: &Arc<Mutex<PlayerSnapshot>>, engine: &Engine, queue_changed: bool) {
    if let Ok(mut state) = snapshot.lock() {
        if queue_changed {
            state.queue = engine.queue.clone();
            state.current = engine.current;
        }
        state.position_ms = engine.position().as_millis() as u64;
        state.duration_ms = engine.duration_ms;
        state.playing = engine.playing && engine.started_at.is_some();
        state.volume = engine.volume;
        state.shuffle = engine.shuffle;
        state.repeat = engine.repeat;
        state.next = engine.peek_next();
        state.error = engine.error.clone();
    }
}

fn audio_loop(
    rx: mpsc::Receiver<Command>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    volume: f32,
    eq: EqHandle,
) {
    let stream = match OutputStreamBuilder::open_default_stream() {
        Ok(stream) => stream,
        Err(error) => {
            degraded_loop(rx, snapshot, volume, error.to_string());
            return;
        }
    };
    let sink = Sink::connect_new(stream.mixer());
    sink.set_volume(volume);
    let mut engine = Engine {
        sink,
        mixer: stream.mixer().clone(),
        preview: None,
        queue: Vec::new(),
        current: None,
        playing: false,
        volume,
        duration_ms: 0,
        eq,
        shuffle: false,
        repeat: RepeatMode::Off,
        order: Vec::new(),
        order_pos: 0,
        crossfade: Duration::ZERO,
        fade: None,
        position_base: Duration::ZERO,
        started_at: None,
        error: None,
    };
    let mixer = stream.mixer();

    loop {
        let mut queue_changed = false;
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(command) => {
                queue_changed = handle_command(&mut engine, command);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        engine.tick_fade();
        engine.maybe_crossfade(mixer);

        // Avance automático al terminar la pista (sin cortar la siguiente).
        if engine.sink.empty()
            && engine.playing
            && engine.started_at.is_some()
            && engine.fade.is_none()
        {
            engine.on_track_end();
            queue_changed = true;
        }
        publish(&snapshot, &engine, queue_changed);
    }

    engine.sink.stop();
}

fn handle_command(engine: &mut Engine, command: Command) -> bool {
    match command {
        Command::Replace(tracks, start) => {
            engine.queue = tracks;
            if engine.queue.is_empty() {
                engine.sink.clear();
                engine.current = None;
                engine.playing = false;
                engine.rebuild_order();
            } else {
                let index = start.unwrap_or(0).min(engine.queue.len() - 1);
                engine.load(index);
                engine.rebuild_order();
            }
            true
        }
        Command::Append(tracks) => {
            engine.queue.extend(tracks);
            if engine.current.is_none() && !engine.queue.is_empty() {
                engine.load(0);
            }
            if engine.shuffle {
                engine.rebuild_order();
            }
            true
        }
        Command::Play => {
            if engine.current.is_none() && !engine.queue.is_empty() {
                engine.load(0);
            } else {
                engine.playing = true;
                engine.resume();
            }
            false
        }
        Command::Pause => {
            engine.pause();
            false
        }
        Command::Toggle => {
            if engine.current.is_none() && !engine.queue.is_empty() {
                engine.load(0);
            } else if engine.started_at.is_some() {
                engine.pause();
            } else {
                engine.playing = true;
                engine.resume();
            }
            false
        }
        Command::Stop => {
            engine.sink.clear();
            engine.playing = false;
            engine.current = None;
            engine.position_base = Duration::ZERO;
            engine.started_at = None;
            engine.duration_ms = 0;
            true
        }
        Command::Next => {
            engine.step(1);
            true
        }
        Command::Prev => {
            engine.step(-1);
            true
        }
        Command::Seek(position_ms) => {
            engine.seek(Duration::from_millis(position_ms));
            false
        }
        Command::Volume(value) => {
            engine.volume = value.clamp(0.0, 1.0);
            engine.sink.set_volume(engine.volume);
            false
        }
        Command::Jump(index) => {
            if index < engine.queue.len() {
                engine.sync_order_pos(index);
                engine.load(index);
            }
            true
        }
        Command::ToggleShuffle => {
            engine.shuffle = !engine.shuffle;
            engine.rebuild_order();
            false
        }
        Command::CycleRepeat => {
            engine.repeat = engine.repeat.next();
            false
        }
        Command::SetCrossfade(ms) => {
            engine.crossfade = Duration::from_millis(u64::from(ms.min(12_000)));
            if engine.crossfade.is_zero() {
                engine.cancel_fade();
            }
            false
        }
        Command::Restore(tracks, current, position) => {
            engine.queue = tracks;
            if engine.queue.is_empty() {
                engine.sink.clear();
                engine.current = None;
                engine.playing = false;
                engine.rebuild_order();
            } else {
                let index = current.unwrap_or(0).min(engine.queue.len() - 1);
                engine.load_with(index, false);
                engine.rebuild_order();
                engine.seek(Duration::from_millis(position));
            }
            true
        }
        Command::Remove(index) => {
            if index < engine.queue.len() {
                let was_current = engine.current == Some(index);
                let autoplay = engine.playing;
                engine.queue.remove(index);
                if let Some(current) = engine.current {
                    if index < current {
                        engine.current = Some(current - 1);
                    }
                }
                if engine.queue.is_empty() {
                    engine.sink.clear();
                    engine.current = None;
                    engine.playing = false;
                    engine.position_base = Duration::ZERO;
                    engine.started_at = None;
                    engine.duration_ms = 0;
                } else if was_current {
                    let next = index.min(engine.queue.len() - 1);
                    engine.load_with(next, autoplay);
                }
                engine.rebuild_order();
            }
            true
        }
        Command::Move(from, to) => {
            let length = engine.queue.len();
            if from < length && to < length && from != to {
                let track = engine.queue.remove(from);
                engine.queue.insert(to, track);
                if let Some(current) = engine.current {
                    engine.current = Some(moved_index(current, from, to));
                }
                engine.rebuild_order();
            }
            true
        }
        Command::UpdateTrack {
            path,
            title,
            artist,
            album,
            genre,
            duration_ms,
        } => {
            for track in &mut engine.queue {
                if track.path != path {
                    continue;
                }
                if let Some(value) = &title {
                    track.title = value.clone();
                }
                if let Some(value) = &artist {
                    track.artist = value.clone();
                }
                if let Some(value) = &album {
                    track.album = Some(value.clone());
                }
                if let Some(value) = &genre {
                    track.genre = value.clone();
                }
                if let Some(value) = duration_ms {
                    track.duration_ms = value;
                }
            }
            if let Some(value) = duration_ms {
                let is_current = engine
                    .current
                    .and_then(|index| engine.queue.get(index))
                    .map(|track| track.path == path)
                    .unwrap_or(false);
                if is_current {
                    engine.duration_ms = value;
                }
            }
            true
        }
        Command::Preview {
            samples,
            sample_rate,
            channels,
        } => {
            engine.stop_preview();
            let sink = Sink::connect_new(&engine.mixer);
            sink.append(rodio::buffer::SamplesBuffer::new(
                channels,
                sample_rate,
                samples,
            ));
            sink.set_volume(engine.volume);
            sink.play();
            engine.preview = Some(sink);
            false
        }
        Command::StopPreview => {
            engine.stop_preview();
            false
        }
    }
}

/// Índice que ocupa la pista actual tras mover `from` a `to`.
fn moved_index(current: usize, from: usize, to: usize) -> usize {
    if current == from {
        to
    } else if from < current && to >= current {
        current - 1
    } else if from > current && to <= current {
        current + 1
    } else {
        current
    }
}

/// Sin dispositivo de salida: se mantiene el estado (cola, pista actual,
/// volumen) para que la interfaz siga siendo coherente aunque no suene nada.
fn degraded_loop(
    rx: mpsc::Receiver<Command>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    volume: f32,
    error: String,
) {
    let mut queue: Vec<QueueTrack> = Vec::new();
    let mut current: Option<usize> = None;
    let mut volume = volume.clamp(0.0, 1.0);
    let mut position_ms: u64 = 0;
    let mut duration_ms: u64 = 0;
    let mut shuffle = false;
    let mut repeat = RepeatMode::Off;
    loop {
        if let Ok(mut state) = snapshot.lock() {
            state.queue = queue.clone();
            state.current = current;
            state.playing = false;
            state.volume = volume;
            state.position_ms = position_ms;
            state.duration_ms = duration_ms;
            state.shuffle = shuffle;
            state.repeat = repeat;
            state.error = Some(error.clone());
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Command::Replace(tracks, start)) => {
                queue = tracks;
                current = if queue.is_empty() {
                    None
                } else {
                    Some(start.unwrap_or(0).min(queue.len() - 1))
                };
                position_ms = 0;
                duration_ms = current
                    .and_then(|index| queue.get(index))
                    .map(|track| track.duration_ms)
                    .unwrap_or(0);
            }
            Ok(Command::Append(tracks)) => {
                queue.extend(tracks);
                if current.is_none() && !queue.is_empty() {
                    current = Some(0);
                }
            }
            Ok(Command::Volume(value)) => volume = value.clamp(0.0, 1.0),
            Ok(Command::Seek(target)) => {
                position_ms = duration_ms.min(target);
            }
            Ok(Command::Stop) => {
                current = None;
                position_ms = 0;
                duration_ms = 0;
            }
            Ok(Command::Next) => {
                if !queue.is_empty() {
                    current = Some(match current {
                        Some(index) => (index + 1) % queue.len(),
                        None => 0,
                    });
                    position_ms = 0;
                }
            }
            Ok(Command::Prev) => {
                if !queue.is_empty() {
                    current = Some(match current {
                        Some(index) => (index + queue.len() - 1) % queue.len(),
                        None => 0,
                    });
                    position_ms = 0;
                }
            }
            Ok(Command::Jump(index)) => {
                if index < queue.len() {
                    current = Some(index);
                    position_ms = 0;
                }
            }
            Ok(Command::ToggleShuffle) => shuffle = !shuffle,
            Ok(Command::CycleRepeat) => {
                repeat = repeat.next();
            }
            Ok(Command::Restore(tracks, current_index, position)) => {
                queue = tracks;
                current = current_index.filter(|index| *index < queue.len());
                position_ms = position;
                duration_ms = current
                    .and_then(|index| queue.get(index))
                    .map(|track| track.duration_ms)
                    .unwrap_or(0);
                if duration_ms > 0 && position_ms > duration_ms {
                    position_ms = duration_ms;
                }
            }
            Ok(Command::Remove(index)) => {
                if index < queue.len() {
                    queue.remove(index);
                    if let Some(position) = current {
                        if index < position {
                            current = Some(position - 1);
                        } else if index == position {
                            current = if queue.is_empty() {
                                None
                            } else {
                                Some(index.min(queue.len() - 1))
                            };
                        }
                    }
                }
            }
            Ok(Command::Move(from, to)) => {
                if from < queue.len() && to < queue.len() && from != to {
                    let track = queue.remove(from);
                    queue.insert(to, track);
                    if let Some(position) = current {
                        current = Some(moved_index(position, from, to));
                    }
                }
            }
            Ok(Command::UpdateTrack {
                path,
                title,
                artist,
                album,
                genre,
                duration_ms: new_duration,
            }) => {
                for track in &mut queue {
                    if track.path != path {
                        continue;
                    }
                    if let Some(value) = &title {
                        track.title = value.clone();
                    }
                    if let Some(value) = &artist {
                        track.artist = value.clone();
                    }
                    if let Some(value) = &album {
                        track.album = Some(value.clone());
                    }
                    if let Some(value) = &genre {
                        track.genre = value.clone();
                    }
                    if let Some(value) = new_duration {
                        track.duration_ms = value;
                    }
                }
                if let Some(value) = new_duration {
                    let is_current = current
                        .and_then(|index| queue.get(index))
                        .map(|track| track.path == path)
                        .unwrap_or(false);
                    if is_current {
                        duration_ms = value;
                    }
                }
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_reports_current_track() {
        let snapshot = PlayerSnapshot {
            queue: vec![QueueTrack {
                path: "/musica/a.mp3".to_string(),
                title: "A".to_string(),
                ..QueueTrack::default()
            }],
            current: Some(0),
            ..PlayerSnapshot::default()
        };
        assert_eq!(snapshot.current_track().unwrap().title, "A");
    }

    #[test]
    fn queue_track_serializes_for_the_api() {
        let track = QueueTrack {
            path: "/musica/a.mp3".to_string(),
            title: "A".to_string(),
            artist: "Artista".to_string(),
            genre: "Rock".to_string(),
            duration_ms: 1000,
            ..QueueTrack::default()
        };
        let json = serde_json::to_value(&track).unwrap();
        assert_eq!(json["artist"], "Artista");
        assert_eq!(json["duration_ms"], 1000);
    }

    #[test]
    fn shuffled_order_keeps_every_track_once() {
        let order = shuffled_order(50, None);
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..50).collect::<Vec<_>>());
    }

    #[test]
    fn shuffled_order_can_keep_the_current_track_first() {
        let order = shuffled_order(20, Some(7));
        assert_eq!(order.len(), 20);
        assert_eq!(order[0], 7);
    }

    #[test]
    fn repeat_mode_cycles() {
        assert_eq!(RepeatMode::Off.next(), RepeatMode::All);
        assert_eq!(RepeatMode::All.next(), RepeatMode::One);
        assert_eq!(RepeatMode::One.next(), RepeatMode::Off);
    }
}
