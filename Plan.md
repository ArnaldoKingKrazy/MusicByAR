# MusicByAR — Especificación Técnica y Plan de Desarrollo

> **Nota para agentes de código (OpenCode):** Este documento es la fuente de verdad del proyecto. **MusicByAR** es un proyecto **100% independiente** (no comparte código, rutas XDG, puertos, sockets ni `.desktop` con ningún otro proyecto). Sigue las fases en orden y respeta estrictamente las rutas XDG, la jerarquía de carpetas y el layout de 6 zonas descrito aquí.

---

## 1. Resumen y Stack

Reproductor de música local-first, ultraligero y de bajo consumo de RAM para **Linux (CachyOS / KDE Plasma / Wayland)**.

* **Backend:** Rust estable + `axum` + `tokio` (API local en `127.0.0.1`).
* **Motor de audio nativo:** `rodio` + `symphonia` (reproducción en Rust, *gapless*, *seek*, volumen, bajo consumo; no depender de `<audio>` del WebView).
* **Metadatos y letras:** `lofty` (soporte MP3/ID3v2, FLAC, OGG, Opus, M4A/ALAC, WAV) + extracción de letras incrustadas (`SYLT`, `USLT`, `TXXX`).
* **Escaneo y vigilancia:** `walkdir` + `notify` (`inotify` en Linux).
* **Integración OS:**
  * **Instancia única (IPC):** *Unix Domain Socket* en `$XDG_RUNTIME_DIR/musicbyar.sock`.
  * **MPRIS2 (D-Bus):** `zbus` o `mpris-server` (`org.mpris.MediaPlayer2.musicbyar`).
  * **Diálogos nativos:** `rfd` (portales XDG/GTK para Wayland).
* **Ventana nativa:** GTK4 + WebKitGTK 6.0 (con modos opcionales `--browser` y `--no-open`).
* **Frontend:** HTML5 + CSS3 + Vanilla JS (cero *build step*, cero `node_modules`).
* **Empaquetado:** AppImage (`packaging/AppRun`, `packaging/musicbyar.desktop`, `scripts/build-appimage.sh`).

---

## 2. Identidad Aislada y Rutas XDG

Nunca escribir estado ni caché junto al binario ni dentro del AppImage.

| Recurso | Valor / Ruta |
| --- | --- |
| Nombre / App ID | `MusicByAR` / `musicbyar` |
| Crate / Binario | `musicbyar` |
| Desktop entry | `musicbyar.desktop` (`StartupWMClass=musicbyar`) |
| Socket IPC (single-instance) | `$XDG_RUNTIME_DIR/musicbyar.sock` |
| Configuración | `$XDG_CONFIG_HOME/musicbyar/config.json` (fallback `~/.config/musicbyar/`) |
| Listas virtuales | `$XDG_CONFIG_HOME/musicbyar/playlists.json` |
| Imágenes personalizadas de género | `$XDG_CONFIG_HOME/musicbyar/genres.json` |
| Estado de ventana | `$XDG_CONFIG_HOME/musicbyar/window.json` |
| Índice de metadatos | `$XDG_CACHE_HOME/musicbyar/metadata-index.json` (fallback `~/.cache/musicbyar/`) |
| Carátulas cacheadas | `$XDG_CACHE_HOME/musicbyar/covers/` |
| Iconos circulares de géneros | `$XDG_CACHE_HOME/musicbyar/genre_icons/` |

---

## 3. Regla de Estructura de Carpetas y Escaneo

### Primer arranque (`first_run_completed: false` o sin carpeta raíz)

Mostrar una pantalla de bienvenida obligatoria explicando al usuario que estructure su biblioteca así:

```text
Musica/
└── <Genero>/
    └── <Artista>/
        ├── cancion1.mp3
        └── <Subcarpeta_Album_o_CD>/
            └── cancion2.mp3
```

Permitir elegir la carpeta raíz `Musica/` con `rfd` (o ruta manual).

### Reglas estrictas de escaneo (`src/library.rs`)

1. **Nivel 1 (`Musica/`):** Carpeta raíz configurada.
2. **Nivel 2 (`Musica/<Genero>/`):** Cada subcarpeta directa se registra como un **Género** (aparece como círculo en la barra azul).
3. **Nivel 3 (`Musica/<Genero>/<Artista>/`):** Cada subcarpeta directa dentro de un género se registra como un **Artista** (aparece como tarjeta en la sección roja).
4. **Subcarpetas dentro de `<Artista>/` (CRÍTICO):**
   * Si dentro de `<Artista>/` existen subcarpetas (ej. `Album 1/`, `CD1/`, `Singles/`), **NO se crean nuevos artistas ni tarjetas separadas**.
   * Todos los archivos de audio encontrados recursivamente dentro de `<Artista>/` se asignan a ese mismo `<Artista>`.
5. **Archivos ocultos:** Omitir archivos y carpetas que empiecen por `.` por defecto.
6. **Extensiones soportadas:** `.mp3` (prioritario), `.flac`, `.ogg`, `.opus`, `.m4a`, `.wav`, `.aac`, `.webm`.

---

## 4. Especificación de la Interfaz (Layout de 6 Zonas)

Implementar con CSS Grid/Flexbox en `static/index.html` y `static/styles.css` (Dark Mode minimalista):

| Zona | Ubicación | Comportamiento exacto |
| --- | --- | --- |
| **1. Barra de menús** *(naranja en boceto)* | Superior, ancho completo | **Izquierda:** icono de la app + texto `MusicByAR`. **Derecha:** botón engranaje (`⚙`) para abrir **Ajustes** (carpeta raíz, apariencia, audio, caché). |
| **2. Barra de géneros** *(azul en boceto)* | Debajo de la barra superior | Carrusel horizontal de **Géneros** detectados en `Musica/`. Cada género se muestra como **botón circular** (iniciales o imagen). Permitir **agregar/cambiar imagen** por género (guardar en `genre_icons/` y `genres.json`). Incluir opción *"Todos"* para quitar filtro. |
| **3. Panel de artistas** *(rojo en boceto)* | Columna izquierda (cuadrícula) | Cuadrícula de tarjetas cuadradas de **Artistas**. Por defecto muestra **todos los artistas de todos los géneros**. Al hacer clic en un género de la barra superior, filtra y muestra solo los artistas de ese género. |
| **4. Lista de reproducción / Cola** *(verde en boceto)* | Área central | Muestra la cola activa. Al hacer **clic en un artista** en el panel izquierdo: **si la cola está vacía**, carga automáticamente todas sus canciones allí. *(Si ya tiene canciones, ofrecer acción para añadir o reemplazar).* |
| **5. Panel de letras** *(blanco en boceto)* | Columna derecha | Muestra la **letra incrustada del MP3** en reproducción (sincronizada si es `SYLT`, plana si es `USLT`/`TXXX`). Si no tiene letra, mostrar estado vacío: *"Este archivo no contiene letra incrustada"*. |
| **6. Barra de reproducción** *(negra en boceto)* | Inferior | Archivo actual (carátula, título, artista, género), barra de progreso (`seek`), tiempo actual/total, botones **Anterior / Play-Pause / Siguiente** y control de **volumen**. |

---

## 5. Letras Incrustadas en MP3 (100% Offline)

En `src/tags.rs`:

1. Leer etiquetas ID3v2 del archivo sin cargar el audio completo en memoria.
2. Orden de prioridad:
   * `SYLT` (sincronizada con timestamps → resaltar línea actual en el panel de letras).
   * `USLT` (letra plana estándar ID3v2.3 / ID3v2.4).
   * `TXXX` con descripción `LYRICS` o `SYNCEDLYRICS`.
3. Guardar en `metadata-index.json` el campo `has_lyrics: bool` y `lyrics_source` para evitar reparsear la biblioteca en cada arranque.

---

## 6. Contratos de API Local (`src/api.rs`)

El servidor escucha solo en `127.0.0.1`.

| Método | Ruta | Descripción |
| --- | --- | --- |
| `GET` | `/api/health` | Estado del servidor. |
| `GET` | `/api/bootstrap` | Config actual, `first_run_completed`, géneros, artistas y estado del reproductor. |
| `PUT` | `/api/config/root` | Guarda carpeta raíz `Musica/` y ejecuta escaneo inicial. |
| `POST` | `/api/config/root/pick` | Abre diálogo nativo (`rfd`) para elegir `Musica/`. |
| `GET` | `/api/library/genres` | Lista de géneros con su icono/imagen y conteo de artistas. |
| `POST` | `/api/library/genres/{id}/icon` | Asigna imagen personalizada a un género (`rfd` o multipart). |
| `GET` | `/api/library/artists?genre_id=...` | Lista todos los artistas o los filtrados por género. |
| `GET` | `/api/library/artists/{id}/tracks` | Todas las pistas del artista (incluyendo subcarpetas anidadas). |
| `GET` | `/api/track/lyrics?path=...` | `{ "source": "id3_sylt"\|"id3_uslt"\|"id3_txxx"\|"none", "synced": bool, "lines": [...] }`. |
| `GET` | `/api/track/cover?path=...` | Carátula embebida cacheada. |
| `GET` | `/api/player/state` | Estado actual (pista, cola, posición, volumen, playing/paused). |
| `POST` | `/api/player/queue` | Reemplaza o añade pistas a la cola (`{ "mode": "replace"\|"append", "tracks": [...] }`). |
| `POST` | `/api/player/control` | `{ "action": "play"\|"pause"\|"toggle"\|"next"\|"prev"\|"stop" }`. |
| `POST` | `/api/player/seek` | `{ "position_ms": number }`. |
| `POST` | `/api/player/volume` | `{ "volume": 0.0..1.0 }`. |

---

## 7. Integración Externa Linux (KDE/Wayland)

1. **`packaging/musicbyar.desktop`:**
   * `Exec=musicbyar %U`
   * `StartupWMClass=musicbyar`
   * `MimeType=audio/mpeg;audio/flac;audio/ogg;audio/opus;audio/mp4;audio/x-wav;audio/aac;audio/x-flac;audio/webm;`
2. **Registro en el sistema:** instalar `.desktop` en `~/.local/share/applications/` y ejecutar `update-desktop-database ~/.local/share/applications/`. Permitir asignarlo como predeterminado desde Ajustes de KDE o `xdg-mime default musicbyar.desktop audio/mpeg`.
3. **Instancia única y CLI (`src/ipc.rs`):**
   * Al recibir archivos por línea de comandos (`musicbyar archivo1.mp3 archivo2.mp3`):
     * Si `$XDG_RUNTIME_DIR/musicbyar.sock` responde → enviar rutas a la instancia activa (reproducir/encolar), enfocar ventana y salir.
     * Si no → iniciar servidor, audio, MPRIS2, crear socket, abrir ventana y cargar los archivos.
   * Flags: `--enqueue`, `--play-now`, `--port <PUERTO>`, `--browser`, `--no-open`.
4. **MPRIS2 (`src/mpris.rs`):**
   * Exponer `org.mpris.MediaPlayer2.musicbyar` con metadatos (`xesam:title`, `xesam:artist`, `xesam:album`, `mpris:artUrl`, `mpris:length`), estado y comandos `Play`, `Pause`, `PlayPause`, `Next`, `Previous`, `Stop`, `Seek`.

---

## 8. Estructura de Archivos del Proyecto

```text
MusicByAR/
├── Cargo.toml
├── PLAN.md
├── packaging/
│   ├── AppRun
│   ├── musicbyar.desktop
│   ├── musicbyar.svg
│   └── musicbyar.png
├── scripts/
│   └── build-appimage.sh
├── src/
│   ├── main.rs           # CLI (%U), single-instance, arranque
│   ├── paths.rs          # Rutas XDG propias de MusicByAR
│   ├── storage.rs        # Escritura atómica JSON y recuperación
│   ├── config.rs         # Configuración, carpeta raíz y first_run
│   ├── ipc.rs            # Socket Unix de instancia única
│   ├── audio_engine.rs   # Reproducción, cola, gapless, seek, volumen
│   ├── tags.rs           # Metadatos, carátulas y extractor ID3 de letras
│   ├── library.rs        # Escaneo Genero/Artista (subcarpetas recursivas)
│   ├── mpris.rs          # Integración D-Bus MPRIS2
│   ├── api.rs            # Endpoints REST /api/*
│   └── window.rs         # Ventana nativa GTK4 + WebKitGTK 6.0
└── static/
    ├── index.html        # Layout de 6 zonas, bienvenida y ajustes
    ├── styles.css        # Tema oscuro, carrusel circular y cuadrícula
    └── app.js            # Géneros, artistas, cola, controles y letras
```

---

## 9. Orden de Implementación y Criterios de Aceptación

### Fase 1 — MVP Funcional

* \[x\] Inicializar crate `musicbyar`, `paths.rs`, `storage.rs` y `config.rs`.
* \[x\] Implementar `library.rs` respetando `Musica/Genero/Artista/` con **subcarpetas recursivas agrupadas en el mismo artista**.
* \[x\] Implementar `audio_engine.rs` (Play, Pause, Stop, Seek, Volumen, Next/Prev).
* \[x\] Construir `static/` con el layout de 6 zonas y modal de primer arranque.
* \[x\] Implementar `ipc.rs` y `musicbyar.desktop` para probar *«Abrir con…»* en Dolphin/KDE.

### Fase 2 — Letras, Carátulas y MPRIS2

* \[x\] Índice persistente `metadata-index.json` y caché de carátulas.
* \[x\] Extractor de letras ID3 (`SYLT`, `USLT`, `TXXX`) conectado al panel derecho.
* \[x\] Integración **MPRIS2** sobre D-Bus para teclas multimedia y widget de KDE.
* \[x\] Asignación de imágenes circulares por género (`genres.json` + `genre_icons/`).

### Fase 3 — Pulido y AppImage

* \[x\] Vigilancia `inotify` para refrescar biblioteca al añadir carpetas o pistas.
* \[ \] Reproducción *gapless* y atajos de teclado.
* \[x\] `packaging/AppRun` y `scripts/build-appimage.sh` → `dist/musicbyar-<versión>-x86_64.AppImage`.
* \[x\] Verificación: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `node --check static/app.js`.