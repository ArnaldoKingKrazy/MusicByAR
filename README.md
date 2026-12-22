# MusicByAR

Reproductor de música local-first, ultraligero y de bajo consumo de RAM para Linux (KDE Plasma / Wayland incluido). Backend **Rust** con `axum` + `tokio`, motor de audio nativo con `rodio` + `symphonia`, metadatos y letras con `lofty`, ventana nativa **GTK4 + WebKitGTK 6.0** y frontend **HTML/CSS/JS** sin paso de compilación ni `node_modules`.

## Capturas

| Biblioteca | Ecualizador y volumen |
| --- | --- |
| ![Biblioteca](docs/screenshots/01-biblioteca.png) | ![Ecualizador](docs/screenshots/02-ecualizador.png) |

| Paleta de comandos | Atajos de teclado |
| --- | --- |
| ![Paleta](docs/screenshots/03-paleta.png) | ![Atajos](docs/screenshots/04-atajos.png) |

## Características

- **Biblioteca estricta** `Musica/<Género>/<Artista>/...`: cada carpeta de primer nivel es un género y cada una dentro de él un artista. Las subcarpetas de un artista (álbumes, CDs, singles) se recorren recursivamente y se agrupan en el mismo artista.
- **Interfaz de 6 zonas**: barra de menús, carrusel circular de géneros (con imagen personalizada o icono por defecto), cuadrícula de artistas, cola, panel de letras y barra de reproducción con carátula, progreso (`seek`), tiempos, anterior/reproducir/siguiente y volumen. La ventana nativa y los diálogos son redimensionables y el layout se adapta al tamaño.
- **Barra de progreso con forma de onda** (estilo AIMP, o de una línea desde Ajustes): se decodifica la pista una vez, se guardan 480 picos normalizados en `$XDG_CACHE_HOME/musicbyar/waveforms/` y se dibujan como barras simétricas cuyo relleno de acento avanza con la reproducción; se puede hacer clic o arrastrar (el audio sigue el arrastre) y `←`/`→` con el foco puesto.
- **Secciones activables y paneles redimensionables**: desde Ajustes se puede ocultar la barra de géneros, artistas, cola, letras o la barra de reproducción, y el layout se reajusta al cambio. Los paneles se redimensionan arrastrando sus asas (horizontal y vertical) y los tamaños se guardan en `config.json`, así que se recuperan en el siguiente arranque.
- **Ecualizador de 5 bandas** (60 Hz – 14 kHz, ±12 dB) con panel deslizante, presets (Plano, Rock, Pop, Jazz, Grave, Voz) y activación opcional; el DSP se aplica en caliente sobre el audio con filtros biquad y los ajustes persisten en `config.json`.
- **Carátulas de artista**: cada tarjeta usa una carátula incrustada de los archivos del artista (elegida al azar la primera vez) ocupando toda la ficha, y se puede cambiar entre todas las que existan en esa carpeta desde el botón ✎; la elección se guarda en `artist_covers.json`. Las miniaturas se generan a 200 px en JPEG para no cargar el WebView.
- **Iconos de género**: además de elegir una imagen propia, el selector del círculo ofrece un conjunto de iconos por defecto (nota, guitarra, piano, micrófono, batería, auriculares, saxofón, trompeta, violín, banjo, vinilo, fuego) guardados en `genres.json`.
- **Audio nativo** con `rodio`: reproducción, pausa, parada, búsqueda, volumen y avance automático al terminar cada pista.
- **Letras incrustadas**: `SYLT` (sincronizada, resaltado de la línea actual), `USLT` y `TXXX` (`LYRICS`/`SYNCEDLYRICS`). Si no hay letra se muestra un estado vacío.
- **Carátulas** incrustadas extraídas a caché y servidas por la API.
- **Índice persistente** de metadatos: al reabrir solo se releen los archivos cuyo tamaño o fecha cambiaron.
- **Actualización automática** con `inotify` (implementado sobre `libc`, sin dependencias extra): al añadir carpetas o pistas se reescanea la biblioteca en segundo plano y la interfaz se refresca sola.
- **Carga progresiva**: al elegir la carpeta `Musica/`, el escaneo corre en segundo plano (la petición responde al instante) y el aviso de la esquina muestra canciones/artistas/géneros según se van procesando; la biblioteca aparece en la interfaz mientras se carga. El arranque siguiente es inmediato porque reutiliza el último índice guardado.
- **Instancia única** por socket Unix: `musicbyar archivo.mp3` se envía a la instancia activa y el proceso nuevo termina. Soporta `--enqueue` y `--play-now`.
- **Cola con duración total** y agrupada por carpeta: si un artista tiene varios álbumes/CDs, la cola muestra una división por cada carpeta con su número de pistas y duración.
- **Menú contextual propio** en la cola, artistas, géneros y carátula: reproducir ahora/artista, añadir a la cola, cambiar carátula o icono, quitar de la cola y copiar ruta o nombre.
- **Panel de biblioteca con vistas**: Artistas (cuadrícula o lista), Álbumes, Pistas y Archivos. El botón de la cabecera abre el selector; la vista predeterminada se configura en Ajustes y se recuerda. Álbumes agrupa cada carpeta con sus pistas y duración; Archivos es un explorador de carpetas navegable con migas de pan; Pistas lista todo con búsqueda.
- **Abrir en el explorador**: desde los menús contextuales de pistas, cola, artistas, álbumes y carátula; usa `org.freedesktop.FileManager1` para abrir la carpeta (seleccionando el archivo si el gestor lo soporta) y recurre a `xdg-open` si no.
- **Varias bibliotecas**: desde Ajustes → Biblioteca se pueden añadir carpetas de música, marcar cuál está activa y quitarlas. Cada carpeta es una biblioteca independiente y al cambiar se reescanea sola.
- **Ajustes por pestañas**: Apariencia, Biblioteca, Reproducción y Sesión, con desplegables al estilo de la interfaz.
- **Búsqueda de artistas**: campo de búsqueda en el panel de artistas que filtra al escribir, sin distinguir mayúsculas ni tildes, con vista en cuadrícula o lista (se recuerda la elegida).
- **Sesión recordada**: al cerrar se guarda la última cola, pista y posición, y al abrir se restauran en pausa. Se puede desactivar en Ajustes → Sesión (al desactivarlo se borra la sesión guardada).
- **Iconos propios**: toda la interfaz usa un pack único de SVG de línea (reproducir, pausa, volumen, aleatorio, repetir, buscar, ajustes…), incluidos los iconos por defecto de los géneros.
- **MPRIS2** en D-Bus (`org.mpris.MediaPlayer2.musicbyar`): teclas multimedia y widget de KDE, incluidos `Shuffle` y `LoopStatus`.
- **Aleatorio y repetir**: botones en los controles; repetir cicla entre desactivado, toda la cola y una pista, y el aleatorio recorre un orden barajado (anterior/siguiente respetan ese orden).
- **Ventana nativa recordada** (tamaño y maximizado) y modos `--browser` / `--no-open`.
- **Persistencia XDG**: nunca escribe estado junto al binario ni dentro del AppImage.

## Estado y rutas XDG

| Dato | Ruta |
| --- | --- |
| Configuración | `$XDG_CONFIG_HOME/musicbyar/config.json` (o `~/.config/musicbyar/`) |
| Listas virtuales | `$XDG_CONFIG_HOME/musicbyar/playlists.json` |
| Imágenes de género | `$XDG_CONFIG_HOME/musicbyar/genres.json` |
| Estado de la ventana | `$XDG_CONFIG_HOME/musicbyar/window.json` |
| Última sesión (cola y posición) | `$XDG_CONFIG_HOME/musicbyar/session.json` |
| Carátulas elegidas por artista | `$XDG_CONFIG_HOME/musicbyar/artist_covers.json` |
| Índice de metadatos | `$XDG_CACHE_HOME/musicbyar/metadata-index.json` (o `~/.cache/musicbyar/`) |
| Carátulas | `$XDG_CACHE_HOME/musicbyar/covers/` |
| Iconos de géneros | `$XDG_CACHE_HOME/musicbyar/genre_icons/` |
| Socket de instancia única | `$XDG_RUNTIME_DIR/musicbyar.sock` |

## Requisitos

- Linux con Rust estable (probado con `rustc` 1.99).
- `gtk4` (4.20+) y `webkitgtk-6.0` en el sistema. En CachyOS/Arch:
  `sudo pacman -S --needed base-devel pkgconf gtk4 webkitgtk-6.0`
- ALSA para la salida de audio (lo aporta el sistema).
- Opcional: `node` para `node --check static/app.js` y `appimagetool` (o `curl`) para el AppImage.

## Desarrollo y ejecución

```bash
cd /mnt/DATA/Proyectos/MusicByAR

cargo run                      # ventana nativa
cargo run -- --no-open         # solo servidor
cargo run -- --browser         # en el navegador
cargo run -- --port 8123
cargo run -- --enqueue cancion.mp3
```

Opciones:

```text
musicbyar [OPCIONES] [ARCHIVOS...]

  --port <PUERTO>        Puerto local (por defecto uno libre; solo 127.0.0.1)
  --browser              Abre la interfaz en el navegador
  --no-open              No abre ventana ni navegador
  --static-dir <RUTA>    Directorio con index.html, styles.css y app.js
  --enqueue              Añade los archivos a la cola existente
  --play-now             Reproduce los archivos ahora (predeterminado)
  -h, --help             Muestra la ayuda
  -V, --version          Muestra la versión
```

Variables: `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_RUNTIME_DIR` y `MUSICBYAR_STATIC_DIR`.

## API local

El servidor escucha solo en `127.0.0.1` y sirve la API bajo `/api`:

| Método | Ruta | Descripción |
| --- | --- | --- |
| `GET` | `/api/health` | Estado del servidor |
| `GET` | `/api/bootstrap` | Configuración, géneros, artistas, reproductor y avisos |
| `PUT` | `/api/config/root` | Guarda la carpeta `Musica/` y lanza el escaneo en segundo plano (`{"path":"..."}`) |
| `POST` | `/api/config/root/pick` | Elige la carpeta con el diálogo nativo |
| `PUT` | `/api/config/preferences` | Cambia tema, color de acento o volumen |
| `GET` | `/api/library/genres` | Géneros con icono y conteos |
| `GET` | `/api/library/scan-status` | Progreso de la carga de música |
| `GET/POST/DELETE` | `/api/library/genres/{id}/icon` | Ver, asignar o quitar la imagen del género |
| `POST` | `/api/library/genres/{id}/icon/pick` | Elige la imagen con el diálogo nativo |
| `GET` | `/api/library/artists?genre_id=...` | Artistas (todos o filtrados por género) |
| `GET` | `/api/library/albums?genre_id=...` | Álbumes (carpetas con pistas) |
| `GET` | `/api/library/tracks?genre_id=...` | Todas las pistas (o de un género) |
| `GET` | `/api/library/artists/{id}/tracks` | Pistas del artista (subcarpetas incluidas) |
| `GET` | `/api/library/artists/{id}/cover` | Carátula actual del artista (miniatura JPEG); `?c=<id>` sirve una concreta |
| `PUT` | `/api/library/artists/{id}/cover` | Elige la carátula (`{"cover_id":"..."}`) |
| `GET` | `/api/library/artists/{id}/covers` | Carátulas disponibles del artista y la seleccionada |
| `GET` | `/api/library/revision` | Revisión de biblioteca (cambia con inotify) |
| `GET` | `/api/track/lyrics?path=...` | `{source, synced, lines}` |
| `GET` | `/api/track/cover?path=...` | Carátula incrustada cacheada |
| `GET` | `/api/track/waveform?path=...` | Picos de la forma de onda (`{peaks, duration_ms}`) |
| `GET` | `/api/player/state` | Estado del reproductor |
| `POST` | `/api/player/queue` | `{"mode":"replace"\|"append","tracks":[...]}` |
| `POST` | `/api/player/control` | `{"action":"play"\|"pause"\|"toggle"\|"next"\|"prev"\|"stop"\|"play_index"\|"remove_index"\|"shuffle"\|"repeat","index":n}` |
| `POST` | `/api/player/seek` | `{"position_ms": n}` |
| `POST` | `/api/player/volume` | `{"volume": 0.0..1.0}` |

## Pruebas

```bash
cargo test
cargo clippy --all-targets -- -D warnings
node --check static/app.js
```

## AppImage

```bash
./scripts/build-appimage.sh
# Resultado: dist/musicbyar-<versión>-x86_64.AppImage
```

El script compila en release, monta `build/AppDir` con el binario, los estáticos, el `.desktop` y el icono, y usa `appimagetool` del sistema o lo descarga si falta. El AppImage no incluye GTK4 ni WebKitGTK: se usan las del sistema.

## Instalación local

```bash
./scripts/install.sh
# Instala binario, estáticos, iconos y .desktop en ~/.local
```

### Paquete nativo (Arch/CachyOS)

```bash
cd packaging/arch
makepkg -f
sudo pacman -U musicbyar-<versión>-1-x86_64.pkg.tar.zst
```

Requiere `base-devel` y un compilador de Rust en el PATH (rustup o el paquete `rust`).

La **integración con el sistema** («Reproducir con MusicByAR» y acciones *Reproducir* / *Añadir a la cola*) se puede activar o quitar desde **Ajustes → General**, sin cambiar tu reproductor predeterminado. También acepta carpetas por línea de comandos (`musicbyar /ruta/Musica`) para abrirlas como biblioteca, útil para «Abrir con…» desde el explorador.

## Flatpak

```bash
./scripts/build-flatpak.sh
# Requiere flatpak y flatpak-builder
# Resultado: dist/MusicByAR.flatpak
```

El manifiesto está en `packaging/flatpak/` (id `io.github.ArnaldoKingKrazy.MusicByAR`, runtime GNOME 49, acceso a archivos del host, MPRIS y PulseAudio).

## Estructura del proyecto

```text
MusicByAR/
├── Cargo.toml
├── Plan.md
├── packaging/
│   ├── AppRun
│   ├── musicbyar.desktop
│   ├── musicbyar.svg
│   └── musicbyar.png
├── scripts/
│   └── build-appimage.sh
├── src/
│   ├── main.rs           # CLI, instancia única, arranque
│   ├── paths.rs          # Rutas XDG propias de MusicByAR
│   ├── storage.rs        # Escritura atómica JSON y utilidades
│   ├── config.rs         # Configuración y primer arranque
│   ├── ipc.rs            # Socket Unix de instancia única
│   ├── audio_engine.rs   # Reproducción, cola, seek y volumen
│   ├── tags.rs           # Metadatos, carátulas y letras ID3
│   ├── equalizer.rs      # Ecualizador de 5 bandas (biquad)
│   ├── waveform.rs       # Picos de forma de onda para la barra
│   ├── library.rs        # Escaneo Género/Artista e índice
│   ├── mpris.rs          # Integración D-Bus MPRIS2
│   ├── api.rs            # Endpoints REST /api/*
│   └── window.rs         # Ventana nativa GTK4 + WebKitGTK 6.0
└── static/
    ├── index.html        # Layout de 6 zonas
    ├── styles.css        # Tema oscuro/claro
    └── app.js            # Géneros, artistas, cola, controles y letras
```
