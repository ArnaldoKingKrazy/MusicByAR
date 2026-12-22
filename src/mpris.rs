//! MPRIS2 sobre D-Bus (`org.mpris.MediaPlayer2.musicbyar`): teclas
//! multimedia, widget de KDE y control desde otros reproductores.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zbus::names::InterfaceName;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};
use zbus::Connection;

use crate::audio_engine::{PlayerHandle, PlayerSnapshot, RepeatMode};
use crate::tags;

pub const BUS_NAME: &str = "org.mpris.MediaPlayer2.musicbyar";
pub const OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER_INTERFACE: &str = "org.mpris.MediaPlayer2.Player";
const TRACK_ID: &str = "/org/mpris/MediaPlayer2/Track/1";

/// Registra MPRIS2 en la sesión D-Bus y lanza la tarea que emite los cambios
/// de propiedades. Sin sesión D-Bus devuelve error y la app sigue.
pub async fn start(player: PlayerHandle, covers_dir: PathBuf) -> zbus::Result<Connection> {
    let connection = Connection::session().await?;
    connection.request_name(BUS_NAME).await?;

    let iface = MprisPlayer::new(player, covers_dir);
    connection
        .object_server()
        .at(OBJECT_PATH, MprisRoot)
        .await?;
    connection
        .object_server()
        .at(OBJECT_PATH, iface.clone())
        .await?;

    let emitter = SignalEmitter::new(&connection, OBJECT_PATH)?;
    tokio::spawn(update_properties(iface, emitter));
    Ok(connection)
}

pub struct MprisRoot;

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl MprisRoot {
    #[zbus(property)]
    fn identity(&self) -> &str {
        "MusicByAR"
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        "musicbyar"
    }

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        [
            "audio/mpeg",
            "audio/flac",
            "audio/ogg",
            "audio/opus",
            "audio/mp4",
            "audio/x-wav",
            "audio/aac",
            "audio/webm",
        ]
        .into_iter()
        .map(str::to_string)
        .collect()
    }
}

#[derive(Clone)]
pub struct MprisPlayer {
    player: PlayerHandle,
    covers_dir: PathBuf,
    art_cache: Arc<Mutex<HashMap<String, Option<String>>>>,
}

impl MprisPlayer {
    fn new(player: PlayerHandle, covers_dir: PathBuf) -> Self {
        Self {
            player,
            covers_dir,
            art_cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn snapshot(&self) -> PlayerSnapshot {
        self.player.snapshot()
    }

    fn status_label(&self) -> &'static str {
        let snapshot = self.snapshot();
        if snapshot.current.is_none() {
            "Stopped"
        } else if snapshot.playing {
            "Playing"
        } else {
            "Paused"
        }
    }

    fn art_url(&self, track_path: &str) -> Option<String> {
        if let Ok(cache) = self.art_cache.lock() {
            if let Some(cached) = cache.get(track_path) {
                return cached.clone();
            }
        }
        let cover = tags::extract_cover(std::path::Path::new(track_path), &self.covers_dir);
        let url = cover.map(|path| format!("file://{}", path.display()));
        if let Ok(mut cache) = self.art_cache.lock() {
            cache.insert(track_path.to_string(), url.clone());
        }
        url
    }

    fn metadata_map(&self) -> HashMap<String, OwnedValue> {
        let snapshot = self.snapshot();
        let mut metadata = HashMap::new();
        let Some(track) = snapshot.current_track() else {
            return metadata;
        };
        if let Ok(path) = ObjectPath::try_from(TRACK_ID) {
            metadata.insert("mpris:trackid".to_string(), owned(path));
        }
        metadata.insert(
            "mpris:length".to_string(),
            owned(snapshot.duration_ms as i64 * 1000),
        );
        metadata.insert("xesam:title".to_string(), owned(track.title.clone()));
        metadata.insert(
            "xesam:artist".to_string(),
            owned(vec![track.artist.clone()]),
        );
        if !track.genre.is_empty() {
            metadata.insert("xesam:genre".to_string(), owned(vec![track.genre.clone()]));
        }
        if let Some(url) = self.art_url(&track.path) {
            metadata.insert("mpris:artUrl".to_string(), owned(url));
        }
        metadata
    }
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl MprisPlayer {
    fn play(&self) {
        self.player.play();
    }

    fn pause(&self) {
        self.player.pause();
    }

    fn play_pause(&self) {
        self.player.toggle();
    }

    fn next(&self) {
        self.player.next();
    }

    fn previous(&self) {
        self.player.prev();
    }

    fn stop(&self) {
        self.player.stop();
    }

    async fn seek(
        &self,
        offset: i64,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        let snapshot = self.snapshot();
        let target = (snapshot.position_ms as i64 + offset / 1000).max(0) as u64;
        self.player.seek(target);
        emitter
            .emit(PLAYER_INTERFACE, "Seeked", &(target as i64 * 1000))
            .await?;
        Ok(())
    }

    #[zbus(property)]
    fn playback_status(&self) -> &'static str {
        self.status_label()
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        self.metadata_map()
    }

    #[zbus(property)]
    fn position(&self) -> i64 {
        self.snapshot().position_ms as i64 * 1000
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        f64::from(self.snapshot().volume)
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn loop_status(&self) -> String {
        loop_status(self.snapshot().repeat).to_string()
    }

    #[zbus(property)]
    fn shuffle(&self) -> bool {
        self.snapshot().shuffle
    }
}

fn loop_status(repeat: RepeatMode) -> &'static str {
    match repeat {
        RepeatMode::Off => "None",
        RepeatMode::All => "Playlist",
        RepeatMode::One => "Track",
    }
}

fn owned<T>(value: T) -> OwnedValue
where
    Value<'static>: From<T>,
{
    OwnedValue::try_from(Value::from(value)).expect("valor MPRIS convertible")
}

/// Sondea el estado del reproductor y emite `PropertiesChanged` cuando
/// cambian la pista, el estado o el volumen.
async fn update_properties(iface: MprisPlayer, emitter: SignalEmitter<'static>) {
    let mut last = iface.snapshot();
    loop {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let now = iface.snapshot();
        let track_changed = now.current != last.current;
        let status_changed = track_changed || now.playing != last.playing;
        let volume_changed = (now.volume - last.volume).abs() > f32::EPSILON;
        let modes_changed = now.shuffle != last.shuffle || now.repeat != last.repeat;

        let mut changed: HashMap<&str, Value<'_>> = HashMap::new();
        if status_changed {
            changed.insert("PlaybackStatus", Value::from(iface.status_label()));
        }
        if track_changed {
            changed.insert("Metadata", Value::from(iface.metadata_map()));
        }
        if volume_changed {
            changed.insert("Volume", Value::from(f64::from(now.volume)));
        }
        if modes_changed {
            changed.insert("Shuffle", Value::from(now.shuffle));
            changed.insert("LoopStatus", Value::from(loop_status(now.repeat)));
        }
        if !changed.is_empty() {
            let interface = match InterfaceName::try_from(PLAYER_INTERFACE) {
                Ok(interface) => interface,
                Err(_) => return,
            };
            let _ = zbus::fdo::Properties::properties_changed(
                &emitter,
                interface,
                changed,
                Cow::Borrowed(&[]),
            )
            .await;
        }
        last = now;
    }
}
