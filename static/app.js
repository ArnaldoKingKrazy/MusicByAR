"use strict";

const $ = (selector) => document.querySelector(selector);

const state = {
  config: null,
  genres: [],
  artists: [],
  albums: [],
  tracks: [],
  browseMode: "artists",
  browseCache: new Map(),
  version: "",
  explorerPath: null,
  artistDetail: null,
  artistDetailTracks: [],
  artistSelection: new Set(),
  artistFilter: "",
  artistLetter: null,
  sortMode: "title",
  artistView: "grid",
  activeGenre: null,
  player: null,
  currentPath: null,
  lyrics: null,
  lyricLines: [],
  activeLyric: -1,
  seekDragging: false,
  volumeDragging: false,
  lastCoverPath: null,
  lastPositionMs: 0,
  lastRenderAt: 0,
  lastTimeText: 0,
  waveformPath: null,
  waveform: null,
  waveformBars: [],
  playedIndex: -1,
  pendingSeek: null,
  pendingTracks: null,
  pendingArtist: null,
  settingsTab: "appearance",
  shortcuts: {},
  recordingShortcut: null,
  mini: false,
  info: null,
  infoEditing: false,
  infoLyrics: null,
  coverVersion: 0,
  genreDraft: null,
  timeRemaining: false,
  playerCompact: false,
  eqPresets: [],
  genreToEdit: null,
  artistToEdit: null,
  equalizer: null,
  coverStamp: new Map(),
  queueSignature: null,
  queueItems: [],
  queueHighlight: null,
  queueNowPath: null,
  dragIndex: null,
  scrollHandler: null,
  paletteData: null,
  paletteResults: [],
  paletteActive: 0,
  integrated: false,
  pollTimer: null,
  lastRevision: null,
  revisionCheckAt: 0,
  revisionBusy: false,
  scanning: false,
  scanHideTimer: null,
  muteMemory: 0.8,
};

const SOURCE_LABELS = {
  id3_sylt: "SYLT · sincronizada",
  id3_uslt: "USLT · plana",
  id3_txxx: "TXXX · plana",
  embedded_tag: "Etiqueta · plana",
};

/// Iconos por defecto para los géneros. Las claves deben coincidir con
/// `BUILTIN_GENRE_ICONS` en `src/api.rs`.
const GENRE_ICONS = {
  note: "g-note",
  guitar: "g-guitar",
  piano: "g-piano",
  mic: "g-mic",
  drums: "g-drums",
  headphones: "g-headphones",
  sax: "g-sax",
  trumpet: "g-trumpet",
  violin: "g-violin",
  banjo: "g-banjo",
  vinyl: "g-vinyl",
  fire: "g-fire",
  wave: "g-wave",
  cassette: "g-cassette",
  radio: "g-radio",
  bolt: "g-bolt",
  heart: "g-heart",
  star: "g-star",
};

const GENRE_COLORS = [
  "#ff8a3d",
  "#ff5d6c",
  "#ffd166",
  "#4ade80",
  "#4aa8ff",
  "#a78bfa",
  "#f472b6",
  "#e9ecf4",
];

const ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Fondos predefinidos: 10 oscuros y 10 claros (ids del backend).
const DARK_BACKGROUNDS = [
  "midnight",
  "charcoal",
  "navy",
  "black",
  "onyx",
  "graphite",
  "forest",
  "wine",
  "plum",
  "slate",
];
const LIGHT_BACKGROUNDS = [
  "light",
  "warm",
  "paper",
  "snow",
  "sand",
  "mint",
  "rose",
  "sky",
  "lavender",
  "lemon",
];
const BACKGROUND_LABELS = {
  midnight: "Medianoche",
  charcoal: "Carbón",
  navy: "Azul profundo",
  black: "Negro",
  onyx: "Ónix",
  graphite: "Grafito",
  forest: "Bosque",
  wine: "Vino",
  plum: "Ciruela",
  slate: "Pizarra",
  light: "Claro",
  warm: "Cálido",
  paper: "Papel",
  snow: "Nieve",
  sand: "Arena",
  mint: "Menta",
  rose: "Rosa",
  sky: "Cielo",
  lavender: "Lavanda",
  lemon: "Limón",
};

/// Atajos editables por defecto (acción → código de tecla).
const SHORTCUT_DEFAULTS = {
  toggle: "Space",
  seek_forward: "ArrowRight",
  seek_back: "ArrowLeft",
  volume_up: "ArrowUp",
  volume_down: "ArrowDown",
  mute: "KeyM",
  next: "KeyN",
  prev: "KeyP",
  shuffle: "KeyS",
  repeat: "KeyR",
  volume_panel: "KeyV",
  equalizer: "KeyE",
  compact: "KeyC",
  mini: "KeyF",
  lyrics_bigger: "Equal",
  lyrics_smaller: "Minus",
};

const SHORTCUT_LABELS = {
  toggle: "Reproducir / pausar",
  seek_forward: "Avanzar 5 s",
  seek_back: "Retroceder 5 s",
  volume_up: "Subir volumen",
  volume_down: "Bajar volumen",
  mute: "Silenciar",
  next: "Siguiente pista",
  prev: "Pista anterior",
  shuffle: "Aleatorio",
  repeat: "Repetir",
  volume_panel: "Panel de volumen",
  equalizer: "Ecualizador",
  compact: "Mini reproductor",
  mini: "Mini reproductor cuadrado",
  lyrics_bigger: "Agrandar letra",
  lyrics_smaller: "Reducir letra",
};

/// Atajos fijos, no editables.
const FIXED_SHORTCUTS = [
  ["Ctrl + F", "Buscar artista"],
  ["Ctrl + K", "Paleta de comandos"],
  ["F1 / ?", "Mostrar estos atajos"],
  ["Esc", "Cerrar ventanas y paneles"],
];

/// Atajos del editor de audio (pestaña aparte).
const EDITOR_SHORTCUTS = [
  ["Espacio", "Reproducir / pausar"],
  ["Ctrl + Z", "Deshacer"],
  ["Ctrl + Y", "Rehacer"],
  ["Ctrl + S", "Guardar"],
  ["Ctrl + rueda", "Zoom de la onda"],
  ["+ / −", "Zoom de la onda"],
  ["Inicio / Fin", "Ir al principio / final de la vista"],
  ["RePág / AvPág", "Desplazar la vista"],
  ["Clic en la onda", "Mover el cabezal"],
  ["Arrastrar", "Seleccionar un tramo"],
  ["C", "Recortar"],
  ["D", "Eliminar"],
  ["S", "Silenciar"],
  ["I / O", "Fundido de entrada / salida"],
  ["G", "Subir 3 dB"],
  ["N", "Normalizar"],
  ["V", "Invertir"],
];

/// Acción que ejecuta cada atajo editable.
const SHORTCUT_ACTIONS = {
  toggle: () => control("toggle").catch(showError),
  seek_forward: () => seekRelative(5000),
  seek_back: () => seekRelative(-5000),
  volume_up: () => animateVolume(Number($("#volume").value) + 5),
  volume_down: () => animateVolume(Number($("#volume").value) - 5),
  mute: () => toggleMute(),
  next: () => control("next").catch(showError),
  prev: () => control("prev").catch(showError),
  shuffle: () => control("shuffle").catch(showError),
  repeat: () => control("repeat").catch(showError),
  volume_panel: () => toggleVolumePanel(),
  equalizer: () => toggleEqPanel(),
  compact: () => toggleCompact(),
  mini: () => toggleMini(),
  lyrics_bigger: () => changeLyricsSize(1),
  lyrics_smaller: () => changeLyricsSize(-1),
};

/// Etiquetas de las 5 bandas del ecualizador (deben coincidir con
/// `BAND_LABELS` en `src/equalizer.rs`).
const EQ_BANDS = ["60 Hz", "230 Hz", "910 Hz", "3.6 kHz", "14 kHz"];
const EQ_PRESETS = {
  Plano: [0, 0, 0, 0, 0],
  Rock: [5, 3, -1, 2, 4],
  Pop: [-1, 2, 4, 3, -1],
  Jazz: [3, 1, -1, 2, 3],
  Grave: [10, 7, 1, -2, -4],
  Voz: [-3, 0, 4, 5, 2],
};

/// Vistas del panel de la biblioteca.
const BROWSE_LABELS = {
  artists: "Artistas",
  albums: "Álbumes",
  tracks: "Pistas",
  files: "Archivos",
  recent: "Recientes",
};

const BROWSE_ICONS = {
  artists: "grid",
  albums: "g-vinyl",
  tracks: "note",
  files: "folder",
  recent: "clock",
};

const SEARCH_PLACEHOLDERS = {
  artists: "Buscar artista…",
  albums: "Buscar álbum…",
  tracks: "Buscar pista…",
  files: "Buscar archivo…",
  recent: "Buscar en recientes…",
};

/* ---------- Utilidades ---------- */

async function api(path, options = {}) {
  const response = await fetch(`/api${path}`, {
    headers: { "Content-Type": "application/json" },
    ...options,
  });
  const text = await response.text();
  let data = null;
  if (text) {
    try {
      data = JSON.parse(text);
    } catch {
      // Respuestas de error de Axum que no son JSON (texto plano).
      data = { error: text };
    }
  }
  if (!response.ok) {
    throw new Error(data?.error || `Error ${response.status}`);
  }
  return data;
}

function formatTime(ms) {
  const total = Math.max(0, Math.floor((ms || 0) / 1000));
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

/// Tiempo mostrado: transcurrido o restante según la preferencia.
function formatPosition(positionMs, durationMs) {
  const duration = durationMs || 0;
  const position = Math.max(
    0,
    Math.min(positionMs || 0, duration || positionMs || 0),
  );
  if (state.timeRemaining && duration > 0) {
    const remaining = Math.max(0, duration - position);
    // Al final no se muestra «-0:00».
    return remaining < 1000 ? formatTime(0) : `-${formatTime(remaining)}`;
  }
  return formatTime(position);
}

function initials(name) {
  return (name || "?")
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((word) => word[0].toUpperCase())
    .join("");
}

function hash(text) {
  let value = 0;
  for (const char of String(text)) {
    value = (value * 31 + char.codePointAt(0)) >>> 0;
  }
  return value;
}

/// Texto en minúsculas y sin acentos, para buscar sin preocuparse por tildes.
function normalizeText(text) {
  return String(text ?? "")
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "");
}

function avatarColor(name) {
  const hue = hash(name) % 360;
  return `hsl(${hue} 62% 64%)`;
}

/// Marca de versión de la carátula para evitar la caché del navegador
/// cuando el usuario cambia la imagen (persiste entre sesiones).
function coverStampFor(id) {
  if (state.coverStamp.has(id)) return state.coverStamp.get(id);
  try {
    return localStorage.getItem(`cover-stamp:${id}`);
  } catch {
    return null;
  }
}

function setCoverStamp(id) {
  const stamp = Date.now();
  state.coverStamp.set(id, stamp);
  try {
    localStorage.setItem(`cover-stamp:${id}`, String(stamp));
  } catch {
    /* almacenamiento no disponible */
  }
}

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

/// Icono del pack propio (`#i-<nombre>` en el sprite de index.html).
function iconMarkup(name) {
  return `<svg class="icon" aria-hidden="true"><use href="#i-${name}"></use></svg>`;
}

/// Cambia el icono de un elemento sin rehacer su DOM.
function setIcon(element, name) {
  if (!element) return;
  const use = element.querySelector("use");
  if (use) {
    use.setAttribute("href", `#i-${name}`);
  } else {
    element.innerHTML = iconMarkup(name);
  }
}

const iconCache = new Map();

/// Clona un icono ya construido: mucho más rápido que `innerHTML` por nodo
/// cuando se crean cientos de elementos (cola, listas).
function iconNode(name) {
  let template = iconCache.get(name);
  if (!template) {
    const wrapper = document.createElement("span");
    wrapper.innerHTML = iconMarkup(name);
    template = wrapper.firstElementChild;
    iconCache.set(name, template);
  }
  return template.cloneNode(true);
}

let toastTimer = null;
function toast(message, isError = false) {
  const node = $("#toast");
  node.textContent = message;
  node.classList.toggle("error", isError);
  node.classList.remove("hidden");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => node.classList.add("hidden"), 4200);
}

function showError(error) {
  toast(error instanceof Error ? error.message : String(error), true);
}

/* ---------- Menú contextual propio ---------- */

function openContextMenu(x, y, items) {
  closeContextMenu();
  // El panel que hay debajo del clic siempre ofrece ocultarse.
  const section = sectionAt(x, y);
  const all = section ? [...items, ...hidePanelItem(section)] : items;
  if (!all.length) return;
  const menu = $("#context-menu");
  menu.replaceChildren();
  for (const item of all) {
    if (item.separator) {
      menu.append(el("div", "context-separator"));
      continue;
    }
    const button = el("button", `context-item${item.danger ? " danger" : ""}`);
    button.type = "button";
    if (item.icon) {
      const icon = el("span");
      icon.innerHTML = iconMarkup(item.icon);
      button.append(icon);
    }
    button.append(document.createTextNode(item.label));
    if (item.checked) {
      const check = el("span", "context-check");
      check.innerHTML = iconMarkup("check");
      button.append(check);
    }
    button.addEventListener("click", () => {
      closeContextMenu();
      item.action();
    });
    menu.append(button);
  }
  menu.classList.remove("hidden");
  menu.style.left = "0px";
  menu.style.top = "0px";
  const rect = menu.getBoundingClientRect();
  menu.style.left = `${Math.min(x, window.innerWidth - rect.width - 8)}px`;
  menu.style.top = `${Math.min(y, window.innerHeight - rect.height - 8)}px`;
}

function closeContextMenu() {
  $("#context-menu")?.classList.add("hidden");
  $("#browse-mode-btn")?.setAttribute("aria-expanded", "false");
}

/// Sección oculta bajo un punto de la pantalla (para el menú contextual).
function sectionAt(x, y) {
  const node = document.elementFromPoint(x, y);
  return node?.closest("[data-section-key]")?.dataset.sectionKey || null;
}

/// Elementos extra del menú contextual para ocultar el panel de la vista.
function hidePanelItem(key) {
  if (!SECTION_LABELS[key]) return [];
  return [
    { separator: true },
    {
      label: `Ocultar ${SECTION_LABELS[key]}`,
      icon: "close",
      action: () => hideSectionAnimated(key),
    },
  ];
}

/// Oculta una sección como si se desmarcara en Ajustes (se aplica al
/// instante para que no parpadee tras la animación).
function hideSection(key) {
  const sections = { ...(state.config?.sections || {}), [key]: false };
  state.config = { ...(state.config || {}), sections };
  applySections();
  savePreferences({ sections });
}

/// Clic derecho en el fondo de cada panel: el menú solo ofrece ocultarlo
/// (lo añade `openContextMenu` según la sección bajo el cursor).
function bindPanelMenus() {
  const panels = [
    [".genres", ".genre"],
    [".artists-panel", ".artist-card"],
    [".queue-panel", ".queue-item"],
    [".lyrics-panel", null],
    [".player", ".cover-wrap"],
  ];
  for (const [selector, skip] of panels) {
    const node = document.querySelector(selector);
    if (!node) continue;
    node.addEventListener("contextmenu", (event) => {
      // Si una fila o tarjeta ya abrió su menú, no se reemplaza.
      if (event.defaultPrevented) return;
      if (event.target.closest("input, textarea, select")) return;
      if (skip && event.target.closest(skip)) return;
      event.preventDefault();
      const items =
        selector === ".queue-panel"
          ? [
              {
                label: "Ordenar por álbum",
                icon: "g-vinyl",
                action: () => sortQueueByAlbum(),
              },
              {
                label: "Quitar duplicados",
                icon: "close",
                action: () => dedupeQueue(),
              },
              {
                label: "Aleatorio en la cola",
                icon: "shuffle",
                action: () => shuffleQueue(),
              },
              { separator: true },
              {
                label: "Vaciar la cola",
                icon: "close",
                danger: true,
                action: () => clearQueue(),
              },
            ]
          : [];
      openContextMenu(event.clientX, event.clientY, items);
    });
  }
}

/// Copia al portapapeles con alternativa para WebViews sin permiso.
async function copyText(text) {
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
    toast("Copiado al portapapeles.");
  } catch {
    const area = document.createElement("textarea");
    area.value = text;
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.append(area);
    area.select();
    try {
      document.execCommand("copy");
      toast("Copiado al portapapeles.");
    } catch {
      toast("No se pudo copiar.", true);
    }
    area.remove();
  }
}

/// Confirmación propia (los diálogos nativos no son fiables en WebView).
function askConfirm(title, text, acceptLabel = "Aceptar") {
  return new Promise((resolve) => {
    const dialog = $("#confirm-dialog");
    $("#confirm-title").textContent = title;
    $("#confirm-text").textContent = text;
    const accept = $("#confirm-accept");
    const cancel = $("#confirm-cancel");
    accept.textContent = acceptLabel;
    const finish = (value) => {
      accept.removeEventListener("click", onAccept);
      cancel.removeEventListener("click", onCancel);
      dialog.removeEventListener("close", onClose);
      dialog.close();
      resolve(value);
    };
    const onAccept = () => finish(true);
    const onCancel = () => finish(false);
    const onClose = () => resolve(false);
    accept.addEventListener("click", onAccept);
    cancel.addEventListener("click", onCancel);
    dialog.addEventListener("close", onClose);
    dialog.showModal();
  });
}

/// Pide confirmación y envía el archivo a la papelera del sistema.
async function confirmDeleteTrack(track) {
  const ok = await askConfirm(
    "Eliminar del disco",
    `«${track.title}» se enviará a la papelera del sistema. No se puede deshacer desde la app.`,
    "Eliminar",
  );
  if (!ok) return;
  try {
    await api("/track/delete", {
      method: "POST",
      body: JSON.stringify({ path: track.path }),
    });
    // Quita la pista de la cola de atrás hacia delante para no mover índices.
    const indices = (state.player?.queue || [])
      .map((item, index) => (item.path === track.path ? index : -1))
      .filter((index) => index >= 0)
      .reverse();
    for (const index of indices) {
      await control("remove_index", { index }).catch(() => {});
    }
    state.browseCache.clear();
    state.paletteData = null;
    await loadBrowse();
    toast("Archivo eliminado.");
  } catch (error) {
    showError(error);
  }
}

/// Ventana centrada con la información del archivo de una pista.
async function showTrackInfo(track, { edit = false } = {}) {
  try {
    const info = await api(`/track/info?path=${encodeURIComponent(track.path)}`);
    $("#track-info-title").textContent = info.title || "Información del archivo";
    $("#track-info-subtitle").textContent = info.artist || "";

    const file = $("#track-info-file");
    file.replaceChildren();
    const add = (list, label, value) => {
      if (value === null || value === undefined || value === "") return;
      list.append(el("dt", "", label), el("dd", "", String(value)));
    };
    add(file, "Duración", formatLongTime(info.duration_ms));
    add(file, "Tamaño", formatBytes(info.size));
    add(
      file,
      "Modificado",
      info.modified_ms ? new Date(info.modified_ms).toLocaleString() : null,
    );
    $("#track-info-path").textContent = info.path;

    state.info = info;
    state.infoEditing = Boolean(edit);
    renderInfoTags();

    const lyricsBox = $("#track-info-lyrics");
    lyricsBox.replaceChildren();
    state.infoLyrics = null;
    loadInfoLyrics(info);

    const infoDialog = $("#track-info-dialog");
    applyDialogSize(infoDialog, "info");
    infoDialog.showModal();
    observeDialogSize(infoDialog, "info");
    const cover = $("#track-info-cover");
    cover.classList.remove("hidden");
    cover.onerror = () => cover.classList.add("hidden");
    cover.src = `/api/track/cover?path=${encodeURIComponent(info.path)}&thumb=1${
      state.coverVersion ? `&t=${state.coverVersion}` : ""
    }`;
  } catch (error) {
    showError(error);
  }
}

/// Pinta las etiquetas: texto normal o campos editables según el modo.
function renderInfoTags() {
  const info = state.info;
  if (!info) return;
  const tags = $("#track-info-tags");
  tags.replaceChildren();
  const fields = [
    ["Título", "title", info.title],
    ["Artista", "artist", info.artist],
    ["Álbum", "album", info.album],
    ["Género", "genre", info.genre],
  ];
  for (const [label, key, value] of fields) {
    tags.append(el("dt", "", label));
    if (state.infoEditing) {
      const input = document.createElement("input");
      input.className = "info-input";
      input.dataset.field = key;
      input.value = value || "";
      const dd = el("dd");
      dd.append(input);
      tags.append(dd);
    } else {
      tags.append(el("dd", "", value || "—"));
    }
  }
  tags.append(el("dt", "", "Letra"));
  tags.append(
    el(
      "dd",
      "",
      info.has_lyrics
        ? `Sí (${SOURCE_LABELS[info.lyrics_source] || info.lyrics_source})`
        : "No",
    ),
  );
  $("#track-info-edit").classList.toggle("hidden", state.infoEditing);
  $("#track-info-save").classList.toggle("hidden", !state.infoEditing);
  $("#track-info-cancel").classList.toggle("hidden", !state.infoEditing);

  const coverActions = $("#track-info-cover-actions");
  if (coverActions) {
    coverActions.classList.toggle("hidden", !state.infoEditing);
    const removeCover = $("#track-info-cover-remove");
    if (removeCover) removeCover.disabled = !state.info?.has_cover;
  }
}

/// Pinta la letra a la derecha: texto con scroll o área editable.
function renderInfoLyrics() {
  const box = $("#track-info-lyrics");
  box.replaceChildren();
  if (state.infoEditing) {
    const textarea = document.createElement("textarea");
    textarea.id = "track-info-lyrics-input";
    textarea.className = "info-lyrics-input";
    textarea.placeholder = "Escribe la letra…";
    textarea.value = (state.infoLyrics?.lines || [])
      .map((line) => line.text)
      .join("\n");
    box.append(textarea);
    return;
  }
  if (!state.info?.has_lyrics || !state.infoLyrics?.lines?.length) {
    box.append(el("p", "muted", "Sin letra incrustada."));
    return;
  }
  for (const line of state.infoLyrics.lines) {
    const row = el("div", "info-lyric-line");
    if (line.timestamp_ms !== null && line.timestamp_ms !== undefined) {
      row.append(el("span", "info-lyric-time", formatTime(line.timestamp_ms)));
    }
    row.append(document.createTextNode(line.text || "♪"));
    box.append(row);
  }
}

function loadInfoLyrics(info) {
  state.infoLyrics = null;
  if (!info.has_lyrics) {
    renderInfoLyrics();
    return;
  }
  const box = $("#track-info-lyrics");
  box.replaceChildren(el("p", "muted", "Cargando letra…"));
  api(`/track/lyrics?path=${encodeURIComponent(info.path)}`)
    .then((lyrics) => {
      if (state.info?.path !== info.path) return;
      state.infoLyrics = lyrics;
      renderInfoLyrics();
    })
    .catch(() => {
      if (state.info?.path === info.path) {
        box.replaceChildren(el("p", "muted", "No se pudo leer la letra."));
      }
    });
}

async function saveTrackInfo() {
  const info = state.info;
  if (!info) return;
  const fields = {};
  document.querySelectorAll("#track-info-tags .info-input").forEach((input) => {
    fields[input.dataset.field] = input.value;
  });
  const lyricsInput = $("#track-info-lyrics-input");
  if (lyricsInput) fields.lyrics = lyricsInput.value;
  try {
    await api("/track/info", {
      method: "PUT",
      body: JSON.stringify({ path: info.path, ...fields }),
    });
    state.info = { ...info, ...fields };
    if (fields.lyrics !== undefined) {
      state.info.has_lyrics = Boolean(fields.lyrics.trim());
    }
    state.infoEditing = false;
    $("#track-info-title").textContent =
      state.info.title || "Información del archivo";
    $("#track-info-subtitle").textContent = state.info.artist || "";
    renderInfoTags();
    loadInfoLyrics(state.info);
    // Si la pista editada es la que suena, refresca el panel de letras.
    const current = state.player?.queue?.[state.player?.current];
    if (current?.path === info.path) {
      loadLyrics(info.path);
    }
    // Refresca la cola con las etiquetas nuevas (sin esperar al sondeo).
    try {
      renderPlayer(await api("/player/state"));
    } catch {
      /* se actualizará en el siguiente sondeo */
    }
    toast("Etiquetas guardadas.");
  } catch (error) {
    showError(error);
  }
}

/// Elige y guarda una carátula nueva para el archivo abierto.
async function pickTrackCover() {
  const info = state.info;
  if (!info) return;
  try {
    const result = await api("/track/cover/pick", {
      method: "POST",
      body: JSON.stringify({ path: info.path }),
    });
    if (result?.cancelled) return;
    state.info.has_cover = true;
    state.coverVersion = Date.now();
    refreshInfoCover();
    refreshPlayingCover();
    renderInfoTags();
    toast("Carátula actualizada.");
  } catch (error) {
    showError(error);
  }
}

/// Quita la carátula del archivo abierto.
async function removeTrackCover() {
  const info = state.info;
  if (!info) return;
  try {
    await api("/track/cover", {
      method: "DELETE",
      body: JSON.stringify({ path: info.path }),
    });
    state.info.has_cover = false;
    state.coverVersion = Date.now();
    $("#track-info-cover").classList.add("hidden");
    refreshPlayingCover();
    renderInfoTags();
    toast("Carátula quitada.");
  } catch (error) {
    showError(error);
  }
}

function refreshInfoCover() {
  const info = state.info;
  const cover = $("#track-info-cover");
  if (!info || !cover) return;
  cover.classList.remove("hidden");
  cover.onerror = () => cover.classList.add("hidden");
  cover.src = `/api/track/cover?path=${encodeURIComponent(info.path)}&thumb=1&t=${state.coverVersion}`;
}

/// Refresca la carátula del reproductor si la pista editada es la actual.
function refreshPlayingCover() {
  const track = state.player?.queue?.[state.player?.current];
  if (!track || track.path !== state.info?.path) return;
  state.lastCoverPath = null;
  updateCover(track);
}

function formatBytes(bytes) {
  const value = Number(bytes) || 0;
  if (value >= 1073741824) return `${(value / 1073741824).toFixed(1)} GB`;
  if (value >= 1048576) return `${(value / 1048576).toFixed(1)} MB`;
  if (value >= 1024) return `${(value / 1024).toFixed(0)} KB`;
  return `${value} B`;
}

/* ---------- Apariencia ---------- */

function applyAppearance(config) {
  const theme = config?.theme || "dark";
  const resolved =
    theme === "system"
      ? window.matchMedia("(prefers-color-scheme: light)").matches
        ? "light"
        : "dark"
      : theme;
  document.documentElement.dataset.theme = resolved;
  document.documentElement.style.setProperty(
    "--accent",
    config?.accent || "#ff8a3d",
  );
}

/// Tema resuelto (sistema incluido).
function resolvedTheme(config) {
  const theme = config?.theme || "dark";
  if (theme === "system") {
    return window.matchMedia("(prefers-color-scheme: light)").matches
      ? "light"
      : "dark";
  }
  return theme;
}

/// Forma (redonda o cuadrada) de los iconos de categorías.
function applyGenreShape() {
  const shape = state.config?.genre_shape || "circle";
  $(".genres").classList.toggle("square", shape === "square");
  const select = $("#settings-genre-shape");
  if (select) select.value = shape;
}

/// Alterna entre la forma de onda y la barra de una línea.
function applySeekStyle() {
  const style = state.config?.seek_style || "waveform";
  $("#seek")?.classList.toggle("hidden", style === "line");
  $("#seek-line")?.classList.toggle("hidden", style !== "line");
  const select = $("#settings-seek-style");
  if (select) select.value = style;
}

/// Aplica el tamaño de fuente elegido para la letra.
function applyLyricsSize() {
  const size = state.config?.lyrics_font_size || 14;
  document.documentElement.style.setProperty("--lyrics-size", `${size}px`);
}

function changeLyricsSize(delta) {
  const current = state.config?.lyrics_font_size || 14;
  const size = Math.min(28, Math.max(10, current + delta));
  if (size === current) return;
  state.config = { ...(state.config || {}), lyrics_font_size: size };
  applyLyricsSize();
  savePreferences({ lyrics_font_size: size });
}

/// Aplica la alineación del texto de la letra (centro por defecto).
function applyLyricsAlign() {
  const align = state.config?.lyrics_align || "center";
  document.documentElement.style.setProperty("--lyrics-align", align);
  setIcon($("#lyrics-align"), `align-${align}`);
  const label =
    align === "left" ? "izquierda" : align === "right" ? "derecha" : "centro";
  $("#lyrics-align").title = `Alineación: ${label}`;
}

function cycleLyricsAlign() {
  const order = ["center", "left", "right"];
  const current = state.config?.lyrics_align || "center";
  const next = order[(order.indexOf(current) + 1) % order.length];
  state.config = { ...(state.config || {}), lyrics_align: next };
  applyLyricsAlign();
  savePreferences({ lyrics_align: next });
}

/// Resplandor/sombra para resaltar la letra sobre el fondo.
function applyLyricsGlow() {
  const glow = Boolean(state.config?.lyrics_glow);
  $("#lyrics").classList.toggle("glow", glow);
  $("#lyrics-glow").classList.toggle("active", glow);
  $("#lyrics-glow").title = glow ? "Quitar resaltado" : "Resaltar la letra";
}

function toggleLyricsGlow() {
  const glow = !state.config?.lyrics_glow;
  state.config = { ...(state.config || {}), lyrics_glow: glow };
  applyLyricsGlow();
  savePreferences({ lyrics_glow: glow });
}

/// Aplica el fondo elegido (o el del tema si es «del sistema»).
function applyBackground(config) {
  const value = config?.background_theme || "system";
  if (value === "system") {
    document.documentElement.removeAttribute("data-background");
  } else {
    document.documentElement.dataset.background = value;
  }
  const light =
    LIGHT_BACKGROUNDS.includes(value) ||
    (value === "system" && resolvedTheme(config) === "light");
  // Evita que los desplegables nativos queden oscuros sobre fondo claro.
  document.documentElement.style.colorScheme = light ? "light" : "dark";
  updateBackgroundSelect(config);
}

/// Rellena el selector de fondo con los de la gama del tema activo.
function updateBackgroundSelect(config) {
  const select = $("#settings-background");
  if (!select) return;
  const theme = config?.theme || "dark";
  const list =
    resolvedTheme(config) === "light" ? LIGHT_BACKGROUNDS : DARK_BACKGROUNDS;
  select.replaceChildren(new Option("Del sistema", "system"));
  for (const id of list) {
    select.append(new Option(BACKGROUND_LABELS[id] || id, id));
  }
  const value = config?.background_theme || "system";
  select.value = list.includes(value) ? value : "system";
  select.disabled = theme === "system";
  select.title =
    theme === "system" ? "Con «Sistema» se usa el fondo del sistema" : "";
}

/* ---------- Secciones visibles y paneles redimensionables ---------- */

const SECTION_SELECTORS = {
  genres: ".genres",
  artists: ".artists-panel",
  queue: ".queue-panel",
  lyrics: ".lyrics-panel",
  player: ".player",
};

const SECTION_LABELS = {
  genres: "Géneros",
  artists: "Artistas",
  queue: "Cola",
  lyrics: "Letras",
  player: "Reproductor",
};

const SECTION_ICONS = {
  genres: "sparkle",
  artists: "grid",
  queue: "list",
  lyrics: "note",
  player: "play",
};

function applySections() {
  const sections = state.config?.sections || {};
  for (const [key, selector] of Object.entries(SECTION_SELECTORS)) {
    const visible = sections[key] !== false;
    document.querySelector(selector)?.classList.toggle("hidden", !visible);
    const checkbox = document.querySelector(`[data-section="${key}"]`);
    if (checkbox) checkbox.checked = visible;
  }
  const artists = sections.artists !== false;
  const queue = sections.queue !== false;
  const lyrics = sections.lyrics !== false;
  document
    .querySelector('.resizer[data-target="artists"]')
    ?.classList.toggle("hidden", !(artists && queue));
  document
    .querySelector('.resizer[data-target="lyrics"]')
    ?.classList.toggle("hidden", !(lyrics && queue));
  document
    .querySelector('.h-resizer[data-resize="genres"]')
    ?.classList.toggle("hidden", sections.genres === false);
  document
    .querySelector('.h-resizer[data-resize="player"]')
    ?.classList.toggle("hidden", sections.player === false);

  if (sections.genres === false && state.activeGenre !== null) {
    state.activeGenre = null;
    loadBrowse().catch(showError);
  }
  // Sin cola, el panel de artistas ocupa el espacio liberado.
  $(".workspace")?.classList.toggle("no-queue", sections.queue === false);

  // Si no queda ningún panel de contenido, el espacio libre pasa al
  // reproductor y, si tampoco está, a la barra de géneros.
  const hasWorkspace = artists || queue || lyrics;
  $(".workspace")?.classList.toggle("hidden", !hasWorkspace);
  const playerVisible = sections.player !== false;
  const genresVisible = sections.genres !== false;
  document.body.classList.toggle("layout-workspace", hasWorkspace);
  document.body.classList.toggle(
    "layout-player",
    !hasWorkspace && playerVisible,
  );
  document.body.classList.toggle(
    "layout-genres",
    !hasWorkspace && !playerVisible && genresVisible,
  );
  renderHiddenChips();
}

/// Botones pequeños en la barra superior para restaurar secciones ocultas.
function renderHiddenChips() {
  const container = $("#hidden-sections");
  if (!container) return;
  container.replaceChildren();
  const sections = state.config?.sections || {};
  const hidden = Object.keys(SECTION_SELECTORS).filter(
    (key) => sections[key] === false,
  );
  for (const key of hidden) {
    const button = el("button", "section-chip");
    button.type = "button";
    button.title = `Mostrar ${SECTION_LABELS[key]}`;
    button.innerHTML = iconMarkup(SECTION_ICONS[key]);
    button.addEventListener("click", () => showSectionAnimated(key));
    container.append(button);
  }
  container.classList.toggle("hidden", hidden.length === 0);
}

/// Oculta la sección plegándola hacia la barra superior.
function hideSectionAnimated(key) {
  const node = document.querySelector(SECTION_SELECTORS[key]);
  if (!node || node.classList.contains("closing")) return;
  node.classList.add("closing");
  setTimeout(() => {
    node.classList.remove("closing");
    hideSection(key);
  }, 200);
}

/// Restaura la sección con la animación inversa.
function showSectionAnimated(key) {
  const sections = { ...(state.config?.sections || {}) };
  if (sections[key] !== false) return;
  sections[key] = true;
  state.config = { ...state.config, sections };
  applySections();
  const node = document.querySelector(SECTION_SELECTORS[key]);
  if (node) {
    node.classList.remove("opening");
    void node.offsetWidth;
    node.classList.add("opening");
    setTimeout(() => node.classList.remove("opening"), 260);
  }
  savePreferences({ sections });
}

function readPanelSizes() {
  return { ...(state.config?.layout || {}) };
}

function applyPanelSizes() {
  const sizes = readPanelSizes();
  for (const [key, value] of Object.entries(sizes)) {
    if (typeof value !== "number" || value <= 0) continue;
    if (key === "genres-h") {
      setGenreBarSize(value);
      continue;
    }
    if (key === "player-h") {
      document.documentElement.style.setProperty("--player-height", `${value}px`);
      continue;
    }
    document.documentElement.style.setProperty(`--${key}`, `${value}px`);
    if (key.endsWith("-rh")) {
      const panel = key.startsWith("artists")
        ? $(".artists-panel")
        : $(".lyrics-panel");
      panel?.classList.add("manual-height");
    }
  }
}

/// Ajusta la altura de la barra de géneros y escala los círculos para que
/// quepan cuando la barra se hace pequeña.
function setGenreBarSize(height) {
  document.documentElement.style.setProperty("--genres-h", `${height}px`);
  const circle = Math.min(58, Math.max(22, Math.round(height - 34)));
  document.documentElement.style.setProperty("--genre-size", `${circle}px`);
  const bar = $(".genres");
  bar?.classList.toggle("compact", height < 74);
  // Si el icono es muy pequeño, editar solo desde el menú contextual.
  bar?.classList.toggle("small", circle < 40);
}

function setupVerticalResizers() {
  for (const handle of document.querySelectorAll(".h-resizer")) {
    handle.addEventListener("pointerdown", (event) => {
      const kind = handle.dataset.resize;
      if (!kind) return;
      event.preventDefault();
      handle.classList.add("dragging");
      handle.setPointerCapture(event.pointerId);
      const startY = event.clientY;
      const section = kind === "genres" ? $(".genres") : $(".player");
      if (!section) return;
      const startHeight = section.getBoundingClientRect().height;
      const sizes = readPanelSizes();

      const onMove = (moveEvent) => {
        let delta = moveEvent.clientY - startY;
        // El reproductor está abajo: arrastrar hacia arriba lo agranda.
        if (kind === "player") delta = -delta;
        const min = kind === "genres" ? 38 : 84;
        const max = kind === "genres" ? 180 : 280;
        const height = Math.min(max, Math.max(min, startHeight + delta));
        if (kind === "genres") {
          setGenreBarSize(height);
          sizes["genres-h"] = Math.round(height);
        } else {
          document.documentElement.style.setProperty(
            "--player-height",
            `${height}px`,
          );
          sizes["player-h"] = Math.round(height);
        }
      };
      const onUp = () => {
        handle.classList.remove("dragging");
        handle.removeEventListener("pointermove", onMove);
        handle.removeEventListener("pointerup", onUp);
        handle.removeEventListener("pointercancel", onUp);
        writePanelSizes(sizes);
      };
      handle.addEventListener("pointermove", onMove);
      handle.addEventListener("pointerup", onUp);
      handle.addEventListener("pointercancel", onUp);
    });
  }
}

function writePanelSizes(sizes) {
  // Se guarda en config.json: localStorage depende del puerto y se perdería
  // en cada arranque (el puerto local cambia).
  state.config = { ...(state.config || {}), layout: sizes };
  savePreferences({ layout: sizes });
}

function setupResizers() {
  applyPanelSizes();

  for (const handle of document.querySelectorAll(".resizer")) {
    // Doble clic: restaurar la altura completa del panel.
    handle.addEventListener("dblclick", () => {
      const targetName = handle.dataset.target;
      const panel =
        targetName === "artists" ? $(".artists-panel") : $(".lyrics-panel");
      panel?.classList.remove("manual-height");
      document.documentElement.style.removeProperty(`--${targetName}-rh`);
      const sizes = readPanelSizes();
      delete sizes[`${targetName}-rh`];
      writePanelSizes(sizes);
    });

    handle.addEventListener("pointerdown", (event) => {
      const targetName = handle.dataset.target;
      const target =
        targetName === "artists" ? $(".artists-panel") : $(".lyrics-panel");
      if (!target) return;
      event.preventDefault();
      handle.classList.add("dragging");
      handle.setPointerCapture(event.pointerId);

      // En una fila el asa es 2D (ancho o alto); apilados, solo alto.
      const column =
        getComputedStyle($(".workspace")).flexDirection === "column";
      const startX = event.clientX;
      const startY = event.clientY;
      const rect = target.getBoundingClientRect();
      const sizes = readPanelSizes();
      let axis = column ? "y" : null;

      const onMove = (moveEvent) => {
        const dx = moveEvent.clientX - startX;
        const dy = moveEvent.clientY - startY;
        if (axis === null) {
          if (Math.abs(dx) < 2 && Math.abs(dy) < 2) return;
          axis = Math.abs(dy) > Math.abs(dx) ? "y" : "x";
        }
        if (axis === "x") {
          // El panel de letras está a la derecha: se invierte.
          const delta = targetName === "lyrics" ? -dx : dx;
          const size = Math.min(520, Math.max(170, rect.width + delta));
          document.documentElement.style.setProperty(
            `--${targetName}-w`,
            `${size}px`,
          );
          sizes[`${targetName}-w`] = Math.round(size);
        } else {
          // Apilados, el panel de letras está debajo: se invierte.
          const delta = column && targetName === "lyrics" ? -dy : dy;
          const size = Math.min(480, Math.max(120, rect.height + delta));
          const key = `${targetName}-${column ? "h" : "rh"}`;
          document.documentElement.style.setProperty(`--${key}`, `${size}px`);
          if (!column) target.classList.add("manual-height");
          sizes[key] = Math.round(size);
        }
      };
      const onUp = () => {
        handle.classList.remove("dragging");
        handle.removeEventListener("pointermove", onMove);
        handle.removeEventListener("pointerup", onUp);
        handle.removeEventListener("pointercancel", onUp);
        writePanelSizes(sizes);
      };
      handle.addEventListener("pointermove", onMove);
      handle.addEventListener("pointerup", onUp);
      handle.addEventListener("pointercancel", onUp);
    });
  }
}

/* ---------- Arranque ---------- */

async function init() {
  bindEvents();
  requestAnimationFrame(animationLoop);
  loadIntegrationStatus();
  try {
    const boot = await api("/bootstrap");
    state.config = boot.config;
    state.genres = boot.genres || [];
    state.artists = boot.artists || [];
    state.player = boot.player;
    state.version = boot.version || "";
    state.shortcuts = { ...SHORTCUT_DEFAULTS, ...(boot.config.shortcuts || {}) };
    state.artistView = boot.config.artist_view || "grid";
    state.browseMode = boot.config.browse_mode || "artists";
    state.timeRemaining = Boolean(boot.config.time_remaining);
    state.playerCompact = Boolean(boot.config.player_compact);
    applyAppearance(boot.config);
    applyBackground(boot.config);
    applySeekStyle();
    applyLyricsSize();
    applyLyricsAlign();
    applyLyricsGlow();
    applyGenreShape();
    setupEqualizer();
    applyCompact();
    applyArtistView();
    if (boot.config.volume_open) toggleVolumePanel(true);
    renderGenres();
    if (state.browseMode === "artists") renderBrowse();
    else loadBrowse();
    renderQueue();
    renderPlayer(boot.player);
    applySections();
    setupResizers();
    setupVerticalResizers();
    if (boot.scan?.scanning || boot.scan?.error) updateScanNotice(boot.scan);
    for (const warning of boot.warnings || []) toast(warning, true);
    if (!boot.config.first_run_completed || !boot.root_exists) {
      openWelcome();
    }
    startPolling();
  } catch (error) {
    showError(error);
  }
}

/* ---------- Géneros ---------- */

function renderGenres() {
  const track = $("#genres-track");
  track.replaceChildren();

  const all = genreButton(
    { id: "", name: "Todos", icon_url: null },
    state.activeGenre === null,
  );
  const allCircle = all.querySelector(".genre-circle");
  const appIcon = document.createElement("img");
  appIcon.src = "/icon.png";
  appIcon.alt = "";
  allCircle.replaceChildren(appIcon);
  // «Todos» no tiene menú contextual.
  all.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    event.stopPropagation();
  });
  all.addEventListener("click", () => selectGenre(null));
  track.append(all);

  for (const genre of state.genres) {
    const button = genreButton(genre, state.activeGenre === genre.id);
    button.addEventListener("click", () => selectGenre(genre.id));
    const edit = el("button", "genre-edit");
    edit.innerHTML = iconMarkup("pencil");
    edit.type = "button";
    edit.title = "Cambiar imagen del género";
    edit.addEventListener("click", (event) => {
      event.stopPropagation();
      openGenreIconDialog(genre);
    });
    button.append(edit);
    button.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      openContextMenu(event.clientX, event.clientY, [
        {
          label: "Mostrar artistas",
          icon: "search",
          action: () => selectGenre(genre.id),
        },
        {
          label: "Cambiar icono",
          icon: "pencil",
          action: () => openGenreIconDialog(genre),
        },
        {
          label: "Quitar icono",
          icon: "close",
          danger: true,
          action: () => removeGenreIcon(genre),
        },
        { separator: true },
        {
          label: "Copiar nombre",
          icon: "note",
          action: () => copyText(genre.name),
        },
      ]);
    });
    track.append(button);
  }
}

function genreButton(genre, active) {
  const button = el("button", `genre${active ? " active" : ""}`);
  button.type = "button";
  button.title = genre.name;
  const circle = el("span", "genre-circle");
  if (genre.icon_url) {
    const image = el("img");
    image.src = genre.icon_url;
    image.alt = "";
    circle.append(image);
  } else if (genre.icon_builtin) {
    circle.innerHTML = genreIconMarkup(genre.icon_builtin);
    if (genre.icon_background) circle.style.background = genre.icon_background;
    paintIcon(circle, genre.icon_color);
  } else {
    circle.textContent = initials(genre.name);
  }
  button.append(circle, el("span", "genre-name", genre.name));
  return button;
}

async function selectGenre(id) {
  state.activeGenre = id;
  state.explorerPath = null;
  renderGenres();
  await loadBrowse();
}

/// Carga la vista activa del panel (artistas, álbumes o pistas) según el
/// género seleccionado. Si ya se visitó antes, se pinta al instante desde la
/// caché y se refresca en segundo plano.
async function loadBrowse() {
  const mode = state.browseMode;
  const genre = state.activeGenre;
  const key = `${mode}:${genre || "all"}`;

  const cached = state.browseCache.get(key);
  if (cached) {
    applyBrowseData(mode, cached);
    renderBrowse();
  }

  try {
    const data = await fetchBrowseData(mode, genre);
    state.browseCache.set(key, data);
    if (state.browseMode === mode && state.activeGenre === genre) {
      applyBrowseData(mode, data);
      renderBrowse();
    }
  } catch (error) {
    showError(error);
  }
}

function fetchBrowseData(mode, genre) {
  const query = genre ? `?genre_id=${encodeURIComponent(genre)}` : "";
  if (mode === "artists") return api(`/library/artists${query}`);
  if (mode === "albums") return api(`/library/albums${query}`);
  if (mode === "recent") return api("/library/recent");
  return api(`/library/tracks${query}`);
}

function applyBrowseData(mode, data) {
  if (mode === "artists") state.artists = data;
  else if (mode === "albums") state.albums = data;
  else state.tracks = data;
}

function renderBrowse() {
  $("#browse-mode-label").textContent = BROWSE_LABELS[state.browseMode];
  $("#artist-search").placeholder = SEARCH_PLACEHOLDERS[state.browseMode];
  const sort = $("#browse-sort");
  if (sort) sort.value = state.sortMode;
  const detail = Boolean(state.artistDetail);
  $(".panel-search").classList.toggle("hidden", detail);
  $(".view-toggle").classList.toggle("hidden", detail);
  $("#browse-sort").classList.toggle(
    "hidden",
    detail || !["tracks", "recent"].includes(state.browseMode),
  );
  renderArtistLetters();
  if (state.browseMode === "artists") {
    if (detail) renderArtistDetail();
    else renderArtists();
  } else if (state.browseMode === "albums") renderAlbums();
  else renderTracks();
}

/// Barra A-Z del panel de artistas.
function renderArtistLetters() {
  const container = $("#artist-letters");
  if (!container) return;
  const visible = state.browseMode === "artists" && !state.artistDetail;
  container.classList.toggle("hidden", !visible);
  if (!visible) return;
  container.replaceChildren();
  for (const letter of ALPHABET) {
    const active = state.artistLetter === letter;
    const button = el("button", `letter-btn${active ? " active" : ""}`, letter);
    button.type = "button";
    button.addEventListener("click", () => {
      state.artistLetter = active ? null : letter;
      renderArtistLetters();
      renderArtists();
    });
    container.append(button);
  }
}

async function setBrowseMode(mode) {
  if (!BROWSE_LABELS[mode] || mode === state.browseMode) return;
  state.browseMode = mode;
  state.explorerPath = null;
  state.artistDetail = null;
  state.artistDetailTracks = [];
  state.artistSelection = new Set();
  state.artistFilter = "";
  $("#artist-search").value = "";
  await loadBrowse();
}

/* ---------- Icono de género ---------- */

function openGenreIconDialog(genre) {
  state.genreToEdit = genre;
  state.genreDraft = {
    icon: genre.icon_builtin || "note",
    color: genre.icon_color || "#ff8a3d",
    background: genre.icon_background || "",
  };
  $("#genre-icon-title").textContent = `Icono de «${genre.name}»`;
  renderGenreIconOptions();
  renderColorOptions();
  $("#genre-icon-dialog").showModal();
}

/// Marcado de un icono de género: del pack o una letra del alfabeto.
const genreSymbolCache = new Map();

function genreIconMarkup(key) {
  if (!key) return "";
  if (key.startsWith("letter:")) {
    const letter = key
      .slice("letter:".length, "letter:".length + 1)
      .toUpperCase()
      .replace(/[^A-Z0-9]/, "");
    return letter ? `<span class="genre-letter">${letter}</span>` : "";
  }
  const symbol = GENRE_ICONS[key];
  if (!symbol) return "";
  if (!genreSymbolCache.has(symbol)) {
    // Se copia el contenido del símbolo en línea: así el color y el trazo
    // llegan siempre (el shadow tree de <use> no los hereda en WebKit).
    const node = document.getElementById(`i-${symbol}`);
    const paths = node ? node.innerHTML : "";
    genreSymbolCache.set(
      symbol,
      `<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">${paths}</svg>`,
    );
  }
  return genreSymbolCache.get(symbol);
}

function renderGenreIconOptions() {
  const container = $("#genre-icon-options");
  container.replaceChildren();
  for (const key of Object.keys(GENRE_ICONS)) {
    container.append(iconOption(key, genreIconMarkup(key)));
  }
  for (const letter of ALPHABET) {
    const key = `letter:${letter.toLowerCase()}`;
    container.append(iconOption(key, genreIconMarkup(key), "letter"));
  }
  updateGenreIconPreview();
}

function iconOption(key, markup, extra = "") {
  const button = el(
    "button",
    `icon-option${extra ? ` ${extra}` : ""}${state.genreDraft?.icon === key ? " selected" : ""}`,
  );
  button.type = "button";
  button.title = key;
  button.innerHTML = markup;
  button.addEventListener("click", () => {
    state.genreDraft.icon = key;
    renderGenreIconOptions();
  });
  return button;
}

/// Paletas de color del icono y del fondo (sin diálogo nativo).
function renderColorOptions() {
  renderColorSwatches(
    $("#genre-color-options"),
    state.genreDraft?.color,
    (color) => {
      state.genreDraft.color = color;
    },
    false,
  );
  renderColorSwatches(
    $("#genre-background-options"),
    state.genreDraft?.background,
    (color) => {
      state.genreDraft.background = color;
    },
    true,
  );
}

function renderColorSwatches(container, current, onPick, allowNone) {
  if (!container) return;
  container.replaceChildren();
  const normalized = String(current || "").toLowerCase();

  if (allowNone) {
    const none = el("button", `color-swatch none${!normalized ? " selected" : ""}`);
    none.type = "button";
    none.title = "Sin fondo";
    none.addEventListener("click", () => {
      onPick("");
      renderColorOptions();
      updateGenreIconPreview();
    });
    container.append(none);
  }

  for (const color of GENRE_COLORS) {
    const swatch = el(
      "button",
      `color-swatch${normalized === color ? " selected" : ""}`,
    );
    swatch.type = "button";
    swatch.style.background = color;
    swatch.title = color;
    swatch.addEventListener("click", () => {
      onPick(color);
      renderColorOptions();
      updateGenreIconPreview();
    });
    container.append(swatch);
  }
}

/// Aplica el color también al SVG: `currentColor` no siempre cruza el
/// shadow tree de `<use>` en WebKit, así que se fija color y trazo.
function paintIcon(container, color) {
  if (!container || !color) return;
  container.style.color = color;
  const svg = container.querySelector("svg");
  if (svg) {
    svg.style.color = color;
    svg.style.stroke = color;
  }
}

function updateGenreIconPreview() {
  const preview = $("#genre-icon-preview");
  if (!preview || !state.genreDraft) return;
  preview.innerHTML = genreIconMarkup(state.genreDraft.icon);
  preview.style.background = state.genreDraft.background || "";
  paintIcon(preview, state.genreDraft.color);
}

async function refreshGenres() {
  state.genres = await api("/library/genres");
  renderGenres();
}

async function setGenreBuiltinIcon(genre, key, color, background) {
  try {
    await api(`/library/genres/${genre.id}/icon`, {
      method: "POST",
      body: JSON.stringify({ builtin: key, color, background }),
    });
    await refreshGenres();
    $("#genre-icon-dialog").close();
    toast(`Icono actualizado para «${genre.name}».`);
  } catch (error) {
    showError(error);
  }
}

async function pickGenreIcon() {
  const genre = state.genreToEdit;
  if (!genre) return;
  try {
    const result = await api(`/library/genres/${genre.id}/icon/pick`, {
      method: "POST",
    });
    if (result?.cancelled) return;
    await refreshGenres();
    $("#genre-icon-dialog").close();
    toast(`Imagen actualizada para «${genre.name}».`);
  } catch (error) {
    showError(error);
  }
}

async function removeGenreIcon(genre = state.genreToEdit) {
  if (!genre) return;
  try {
    await api(`/library/genres/${genre.id}/icon`, { method: "DELETE" });
    await refreshGenres();
    $("#genre-icon-dialog").close();
  } catch (error) {
    showError(error);
  }
}

/* ---------- Carátula de artista ---------- */

async function openArtistCoverDialog(artist) {
  state.artistToEdit = artist;
  $("#artist-cover-title").textContent = `Carátula de «${artist.name}»`;
  const container = $("#artist-cover-options");
  container.replaceChildren(el("p", "empty", "Buscando carátulas en los archivos…"));
  $("#artist-cover-dialog").showModal();
  try {
    const data = await api(`/library/artists/${artist.id}/covers`);
    if (state.artistToEdit?.id !== artist.id) return;
    container.replaceChildren();
    for (const cover of data.covers) {
      const option = el(
        "button",
        `cover-option${cover.id === data.selected ? " selected" : ""}`,
      );
      option.type = "button";
      const image = el("img");
      image.src = cover.url;
      image.alt = "";
      image.loading = "lazy";
      option.append(image);
      if (cover.id === data.selected) {
        const check = el("span", "check");
        check.innerHTML = iconMarkup("check");
        option.append(check);
      }
      option.addEventListener("click", () => chooseArtistCover(artist, cover.id));
      container.append(option);
    }
  } catch (error) {
    container.replaceChildren(el("p", "empty", error.message));
  }
}

async function chooseArtistCover(artist, coverId) {
  try {
    await api(`/library/artists/${artist.id}/cover`, {
      method: "PUT",
      body: JSON.stringify({ cover_id: coverId }),
    });
    setCoverStamp(artist.id);
    renderArtists();
    $("#artist-cover-dialog").close();
  } catch (error) {
    showError(error);
  }
}

/* ---------- Artistas ---------- */

/// Aplica el modo cuadrícula o lista del panel de artistas.
function applyArtistView() {
  const list = state.artistView === "list";
  $("#artists-grid").classList.toggle("list", list);
  $("#view-grid").classList.toggle("active", !list);
  $("#view-list").classList.toggle("active", list);
}

function renderArtists() {
  const grid = $("#artists-grid");
  // Restaura la vista elegida (el detalle de artista usa lista aparte).
  grid.classList.toggle("list", state.artistView === "list");
  grid.replaceChildren();
  const filter = normalizeText(state.artistFilter);
  const letter = state.artistLetter
    ? state.artistLetter.toLowerCase()
    : null;
  const artists = state.artists.filter((artist) => {
    const name = normalizeText(artist.name);
    return (
      (!filter || name.includes(filter)) && (!letter || name.startsWith(letter))
    );
  });
  $("#artists-count").textContent = artists.length || "";
  const empty = $("#artists-empty");
  empty.classList.toggle("hidden", artists.length > 0);
  empty.textContent = filter
    ? "Ningún artista coincide con la búsqueda."
    : "No hay artistas todavía. Elige tu carpeta Musica/ en Ajustes.";

  for (const artist of artists) {
    const card = el("button", "artist-card");
    card.type = "button";
    card.title = `${artist.name} · ${artist.track_count} canciones`;

    const avatar = el("span", "artist-avatar");
    avatar.style.background = avatarColor(artist.name);
    avatar.append(el("span", "artist-initials", initials(artist.name)));
    const stamp = coverStampFor(artist.id);
    const image = el("img", "artist-cover");
    image.alt = "";
    image.loading = "lazy";
    image.decoding = "async";
    image.src = `/api/library/artists/${artist.id}/cover${stamp ? `?t=${stamp}` : ""}`;
    image.addEventListener("error", () => image.remove());
    avatar.append(image);

    const edit = el("span", "artist-edit");
    edit.innerHTML = iconMarkup("pencil");
    edit.title = "Cambiar carátula del artista";
    edit.addEventListener("click", (event) => {
      event.stopPropagation();
      openArtistCoverDialog(artist);
    });

    card.append(
      avatar,
      el("span", "artist-name", artist.name),
      el(
        "span",
        "artist-meta",
        `${artist.track_count} ${artist.track_count === 1 ? "canción" : "canciones"}`,
      ),
      edit,
    );
    card.addEventListener("click", () => openArtistDetail(artist));
    card.draggable = true;
    card.addEventListener("dragstart", (event) => {
      event.dataTransfer.setData(
        "text/plain",
        JSON.stringify({ kind: "artist", id: artist.id }),
      );
      event.dataTransfer.effectAllowed = "copy";
    });
    card.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      openContextMenu(event.clientX, event.clientY, [
        {
          label: "Reproducir artista",
          icon: "play",
          action: () => openArtist(artist, { replace: true }),
        },
        {
          label: "Añadir a la cola",
          icon: "next",
          action: () => appendArtist(artist),
        },
        { separator: true },
        {
          label: "Cambiar carátula",
          icon: "pencil",
          action: () => openArtistCoverDialog(artist),
        },
        {
          label: "Abrir en el explorador",
          icon: "search",
          action: () => openFolderInSystem(artist.path),
        },
        {
          label: "Copiar nombre",
          icon: "note",
          action: () => copyText(artist.name),
        },
      ]);
    });
    grid.append(card);
  }
}

/* ---------- Álbumes, pistas y archivos ---------- */

function emptyMessage(message, visible) {
  const empty = $("#artists-empty");
  empty.classList.toggle("hidden", visible);
  empty.textContent = message;
}

function renderAlbums() {
  const grid = $("#artists-grid");
  grid.classList.toggle("list", state.artistView === "list");
  grid.replaceChildren();
  const filter = normalizeText(state.artistFilter);
  const albums = filter
    ? state.albums.filter((album) =>
        normalizeText(`${album.artist} ${album.name}`).includes(filter),
      )
    : state.albums;
  $("#artists-count").textContent = albums.length || "";
  emptyMessage(
    filter ? "Ningún álbum coincide con la búsqueda." : "No hay álbumes.",
    albums.length > 0,
  );

  for (const album of albums) {
    const card = el("button", "artist-card");
    card.type = "button";
    card.title = `${album.name} · ${album.artist}`;

    const avatar = el("span", "artist-avatar");
    avatar.style.background = avatarColor(album.artist);
    avatar.append(el("span", "artist-initials", initials(album.name)));
    const image = el("img", "artist-cover");
    image.alt = "";
    image.loading = "lazy";
    image.decoding = "async";
    image.src = `/api/library/artists/${album.artist_id}/cover`;
    image.addEventListener("error", () => image.remove());
    avatar.append(image);

    card.append(
      avatar,
      el("span", "artist-name", album.name),
      el(
        "span",
        "artist-meta",
        `${album.track_count} · ${formatLongTime(album.duration_ms)}`,
      ),
    );
    card.addEventListener("click", () => playAlbum(album));
    card.draggable = true;
    card.addEventListener("dragstart", (event) => {
      event.dataTransfer.setData(
        "text/plain",
        JSON.stringify({
          kind: "album",
          artistId: album.artist_id,
          path: album.path,
        }),
      );
      event.dataTransfer.effectAllowed = "copy";
    });
    card.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      openContextMenu(event.clientX, event.clientY, [
        {
          label: "Reproducir álbum",
          icon: "play",
          action: () => playAlbum(album),
        },
        {
          label: "Añadir álbum a la cola",
          icon: "next",
          action: () => addAlbum(album),
        },
        {
          label: "Abrir en el explorador",
          icon: "search",
          action: () => openFolderInSystem(album.path),
        },
        { separator: true },
        {
          label: "Copiar ruta",
          icon: "note",
          action: () => copyText(album.path),
        },
      ]);
    });
    grid.append(card);
  }
}

async function albumTracks(album) {
  const tracks = await api(`/library/artists/${album.artist_id}/tracks`);
  return tracks.filter((track) => parentFolder(track.path) === album.path);
}

async function playAlbum(album) {
  try {
    const list = await albumTracks(album);
    if (!list.length) return;
    await applyQueue(
      list.map((track) => track.path),
      "replace",
    );
  } catch (error) {
    showError(error);
  }
}

async function addAlbum(album) {
  try {
    const list = await albumTracks(album);
    if (!list.length) return;
    await applyQueue(
      list.map((track) => track.path),
      "append",
    );
    toast(`${list.length} pistas añadidas a la cola.`);
  } catch (error) {
    showError(error);
  }
}

function renderTracks() {
  const grid = $("#artists-grid");
  const files = state.browseMode === "files";
  grid.classList.toggle("list", files || state.artistView === "list");
  grid.replaceChildren();
  const filter = normalizeText(state.artistFilter);
  const tracks = filter
    ? state.tracks.filter((track) =>
        normalizeText(
          `${track.title} ${track.artist} ${track.album || ""} ${track.path}`,
        ).includes(filter),
      )
    : state.tracks;

  if (files) {
    renderExplorer(tracks);
    return;
  }

  const ordered = state.browseMode === "tracks" ? sortTracks(tracks) : tracks;
  $("#artists-count").textContent = ordered.length || "";
  emptyMessage(
    filter ? "Nada coincide con la búsqueda." : "No hay pistas.",
    ordered.length > 0,
  );

  const paths = ordered.map((track) => track.path);
  appendPaged(grid, ordered, (track, index) =>
    state.artistView === "grid"
      ? trackCard(track, paths, index)
      : trackRow(track, paths, index),
  );
}

/// Ordena las pistas según el selector del panel.
function sortTracks(tracks) {
  const list = [...tracks];
  const byPath = (a, b) => a.path.localeCompare(b.path);
  switch (state.sortMode) {
    case "artist":
      return list.sort(
        (a, b) => (a.artist || "").localeCompare(b.artist || "") || byPath(a, b),
      );
    case "album":
      return list.sort(
        (a, b) => (a.album || "").localeCompare(b.album || "") || byPath(a, b),
      );
    case "duration":
      return list.sort((a, b) => (b.duration_ms || 0) - (a.duration_ms || 0));
    case "path":
      return list.sort(byPath);
    default:
      return list.sort(
        (a, b) => a.title.localeCompare(b.title) || byPath(a, b),
      );
  }
}

/// Añade elementos por lotes y carga más al acercarse al final del scroll:
/// así una vista con miles de pistas no bloquea la interfaz.
function appendPaged(container, items, renderItem, batchSize = 120) {
  if (state.scrollHandler) {
    container.removeEventListener("scroll", state.scrollHandler);
    state.scrollHandler = null;
  }
  let index = 0;
  const append = () => {
    if (index >= items.length) return;
    const fragment = document.createDocumentFragment();
    const end = Math.min(items.length, index + batchSize);
    for (; index < end; index += 1) {
      fragment.append(renderItem(items[index], index));
    }
    container.append(fragment);
  };
  append();
  let scheduled = false;
  state.scrollHandler = () => {
    if (scheduled) return;
    if (
      container.scrollTop + container.clientHeight >=
      container.scrollHeight - 260
    ) {
      scheduled = true;
      requestAnimationFrame(() => {
        scheduled = false;
        append();
      });
    }
  };
  container.addEventListener("scroll", state.scrollHandler, { passive: true });
}

/// Una fila de pista (vista de lista).
function trackRow(track, paths, index) {
  const row = el("div", "media-row");
  row.append(el("span", "media-index", String(index + 1)));
  const text = el("span", "media-text");
  text.append(
    el("span", "media-title", track.title),
    el(
      "span",
      "media-sub",
      [track.artist, track.album || folderName(parentFolder(track.path))]
        .filter(Boolean)
        .join(" · "),
    ),
  );
  row.append(text, el("span", "media-time", formatTime(track.duration_ms)));
  makeDraggable(row, track);
  row.addEventListener("click", () => enqueueTrack(track));
  row.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    openContextMenu(event.clientX, event.clientY, [
      {
        label: "Reproducir",
        icon: "play",
        action: () => playTrackAt(paths, index),
      },
      {
        label: "Añadir a la cola",
        icon: "next",
        action: () => enqueueTrack(track),
      },
      {
        label: "Editar audio",
        icon: "eq",
        action: () => openEditor(track),
      },
      {
        label: "Eliminar del disco",
        icon: "close",
        danger: true,
        action: () => confirmDeleteTrack(track),
      },
      { separator: true },
      {
        label: "Abrir en el explorador",
        icon: "search",
        action: () => openFolderInSystem(track.path),
      },
      {
        label: "Copiar ruta",
        icon: "note",
        action: () => copyText(track.path),
      },
    ]);
  });
  return row;
}

/// Tarjeta de una pista (vista de cuadrícula).
function trackCard(track, paths, index) {
  const card = el("button", "artist-card");
  card.type = "button";
  card.title = track.title;
  const avatar = el("span", "artist-avatar");
  avatar.style.background = avatarColor(track.artist || track.title);
  const icon = el("span", "artist-initials");
  icon.innerHTML = iconMarkup("note");
  avatar.append(icon);
  card.append(
    avatar,
    el("span", "artist-name", track.title),
    el(
      "span",
      "artist-meta",
      `${track.artist || "Sin artista"} · ${formatTime(track.duration_ms)}`,
    ),
  );
  makeDraggable(card, track);
  card.addEventListener("click", () => enqueueTrack(track));
  card.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    openContextMenu(event.clientX, event.clientY, [
      {
        label: "Reproducir",
        icon: "play",
        action: () => playTrackAt(paths, index),
      },
      {
        label: "Añadir a la cola",
        icon: "next",
        action: () => enqueueTrack(track),
      },
      { separator: true },
      {
        label: "Abrir en el explorador",
        icon: "search",
        action: () => openFolderInSystem(track.path),
      },
      {
        label: "Copiar ruta",
        icon: "note",
        action: () => copyText(track.path),
      },
    ]);
  });
  return card;
}

/// Añade una sola pista al final de la cola.
async function enqueueTrack(track) {
  try {
    await applyQueue([track.path], "append");
    toast("Pista añadida a la cola.");
  } catch (error) {
    showError(error);
  }
}

/* ---------- Explorador de archivos ---------- */

function renderExplorer(tracks) {
  const grid = $("#artists-grid");
  const root = state.config?.root_folder || "";
  let current = state.explorerPath;
  if (!current || (root && !current.startsWith(root))) current = root;
  state.explorerPath = current;
  const prefix = current.endsWith("/") ? current : `${current}/`;

  const folders = new Set();
  const folderCounts = new Map();
  const files = [];
  for (const track of tracks) {
    if (!track.path.startsWith(prefix)) continue;
    const rest = track.path.slice(prefix.length);
    const slash = rest.indexOf("/");
    if (slash === -1) {
      files.push(track);
    } else {
      const folder = prefix + rest.slice(0, slash);
      folders.add(folder);
      folderCounts.set(folder, (folderCounts.get(folder) || 0) + 1);
    }
  }
  files.sort((a, b) => a.path.localeCompare(b.path));
  const folderList = [...folders].sort((a, b) => a.localeCompare(b));
  $("#artists-count").textContent = folderList.length + files.length || "";
  emptyMessage(
    "Esta carpeta está vacía.",
    folderList.length + files.length > 0,
  );

  // Migas de pan
  const crumbs = el("div", "explorer-crumbs");
  const rootButton = el("button", "crumb", folderName(root) || root || "Música");
  rootButton.type = "button";
  rootButton.addEventListener("click", () => enterFolder(root));
  crumbs.append(rootButton);
  let accumulated = root;
  for (const part of current.slice(root.length).split("/").filter(Boolean)) {
    accumulated = `${accumulated.replace(/\/$/, "")}/${part}`;
    const path = accumulated;
    crumbs.append(el("span", "crumb-sep", "/"));
    const button = el("button", "crumb", part);
    button.type = "button";
    button.addEventListener("click", () => enterFolder(path));
    crumbs.append(button);
  }
  grid.append(crumbs);

  if (current !== root) {
    const up = el("div", "media-row folder");
    const icon = el("span", "media-icon");
    icon.innerHTML = iconMarkup("folder");
    up.append(icon, el("span", "media-title", ".."));
    up.addEventListener("click", () => enterFolder(parentFolder(current)));
    grid.append(up);
  }

  for (const folder of folderList) {
    const row = el("div", "media-row folder");
    const icon = el("span", "media-icon");
    icon.innerHTML = iconMarkup("folder");
    const text = el("span", "media-text");
    text.append(
      el("span", "media-title", folderName(folder)),
      el("span", "media-sub", `${folderCounts.get(folder) || 0} pistas`),
    );
    row.append(icon, text);
    row.addEventListener("click", () => enterFolder(folder));
    row.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      openContextMenu(event.clientX, event.clientY, [
        {
          label: "Reproducir carpeta",
          icon: "play",
          action: () =>
            applyQueue(
              tracksInFolder(folder, tracks).map((item) => item.path),
              "replace",
              0,
            ).catch(showError),
        },
        {
          label: "Añadir carpeta a la cola",
          icon: "next",
          action: () =>
            applyQueue(
              tracksInFolder(folder, tracks).map((item) => item.path),
              "append",
            ).catch(showError),
        },
        { separator: true },
        {
          label: "Entrar en la carpeta",
          icon: "folder",
          action: () => enterFolder(folder),
        },
        {
          label: "Abrir en el explorador",
          icon: "search",
          action: () => openFolderInSystem(folder),
        },
        {
          label: "Copiar ruta",
          icon: "note",
          action: () => copyText(folder),
        },
      ]);
    });
    grid.append(row);
  }

  const paths = files.map((track) => track.path);
  appendPaged(grid, files, (track, index) => {
    const row = el("div", "media-row");
    row.append(el("span", "media-index", String(index + 1)));
    const text = el("span", "media-text");
    text.append(
      el("span", "media-title", track.path.slice(prefix.length)),
      el(
        "span",
        "media-sub",
        [track.artist, track.album].filter(Boolean).join(" · ") ||
          "Sin etiquetas",
      ),
    );
    row.append(text, el("span", "media-time", formatTime(track.duration_ms)));
    makeDraggable(row, track);
    row.addEventListener("click", () => playTrackAt(paths, index));
    row.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      openContextMenu(event.clientX, event.clientY, [
        {
          label: "Reproducir",
          icon: "play",
          action: () => playTrackAt(paths, index),
        },
        {
          label: "Añadir a la cola",
          icon: "next",
          action: () => enqueueTrack(track),
        },
        {
          label: "Editar audio",
          icon: "eq",
          action: () => openEditor(track),
        },
        {
          label: "Eliminar del disco",
          icon: "close",
          danger: true,
          action: () => confirmDeleteTrack(track),
        },
        {
          label: "Abrir en el explorador",
          icon: "search",
          action: () => openFolderInSystem(track.path),
        },
        { separator: true },
        {
          label: "Copiar ruta",
          icon: "note",
          action: () => copyText(track.path),
        },
      ]);
    });
    return row;
  });
}

function enterFolder(path) {
  state.explorerPath = path;
  renderTracks();
}

/// Pistas de la vista actual que están dentro de una carpeta (recursivo).
function tracksInFolder(folder, tracks) {
  const prefix = folder.endsWith("/") ? folder : `${folder}/`;
  return tracks.filter((track) => track.path.startsWith(prefix));
}

async function openFolderInSystem(path) {
  try {
    await api("/open-folder", {
      method: "POST",
      body: JSON.stringify({ path }),
    });
  } catch (error) {
    showError(error);
  }
}

async function playTrackAt(paths, index) {
  try {
    await applyQueue(paths, "replace", index);
  } catch (error) {
    showError(error);
  }
}

async function openArtist(artist, { replace = false } = {}) {
  try {
    const tracks = await api(`/library/artists/${artist.id}/tracks`);
    if (!tracks.length) {
      toast(`«${artist.name}» no tiene canciones.`);
      return;
    }
    if (replace || !state.player?.queue?.length) {
      await applyQueue(
        tracks.map((track) => track.path),
        "replace",
      );
      return;
    }
    state.pendingTracks = tracks.map((track) => track.path);
    state.pendingArtist = artist.name;
    $("#queue-dialog-text").textContent = `Se cargarán ${tracks.length} canciones de «${artist.name}».`;
    $("#queue-dialog").showModal();
  } catch (error) {
    showError(error);
  }
}

/* ---------- Detalle de artista: elegir pistas ---------- */

async function openArtistDetail(artist) {
  try {
    const tracks = await api(`/library/artists/${artist.id}/tracks`);
    state.artistDetail = artist;
    state.artistDetailTracks = tracks;
    state.artistSelection = new Set();
    renderBrowse();
  } catch (error) {
    showError(error);
  }
}

function closeArtistDetail() {
  state.artistDetail = null;
  state.artistDetailTracks = [];
  state.artistSelection = new Set();
  renderBrowse();
}

function toggleArtistSelection(index) {
  if (state.artistSelection.has(index)) state.artistSelection.delete(index);
  else state.artistSelection.add(index);
  renderArtistDetail();
}

function renderArtistDetail() {
  const artist = state.artistDetail;
  const tracks = state.artistDetailTracks;
  const grid = $("#artists-grid");
  grid.classList.add("list");
  grid.replaceChildren();
  $("#artists-count").textContent = tracks.length || "";
  emptyMessage("Este artista no tiene pistas.", tracks.length > 0);

  const bar = el("div", "artist-detail-bar");
  const back = el("button", "icon-btn detail-back");
  back.type = "button";
  back.title = "Volver a artistas";
  back.innerHTML = iconMarkup("chevron");
  back.addEventListener("click", closeArtistDetail);

  const title = el("span", "artist-detail-name", artist.name);

  const selectAll = el("label", "check-row detail-select-all");
  const selectAllInput = document.createElement("input");
  selectAllInput.type = "checkbox";
  selectAllInput.checked =
    tracks.length > 0 && state.artistSelection.size === tracks.length;
  selectAllInput.addEventListener("change", () => {
    if (selectAllInput.checked) {
      tracks.forEach((_, index) => state.artistSelection.add(index));
    } else {
      state.artistSelection.clear();
    }
    renderArtistDetail();
  });
  selectAll.append(selectAllInput, document.createTextNode("Todos"));
  bar.append(back, title, selectAll);
  grid.append(bar);

  let lastFolder = null;
  tracks.forEach((track, index) => {
    const folder = parentFolder(track.path);
    if (folder !== lastFolder) {
      lastFolder = folder;
      const header = el("div", "folder-row");
      header.innerHTML = iconMarkup("folder");
      header.append(document.createTextNode(folderName(folder) || folder));
      grid.append(header);
    }
    const selected = state.artistSelection.has(index);
    const row = el("div", `media-row selectable${selected ? " selected" : ""}`);
    const check = document.createElement("input");
    check.type = "checkbox";
    check.checked = selected;
    check.addEventListener("change", () => toggleArtistSelection(index));
    const text = el("span", "media-text");
    text.append(
      el("span", "media-title", track.title),
      el("span", "media-sub", track.album || folderName(folder) || ""),
    );
    row.append(
      check,
      text,
      el("span", "media-time", formatTime(track.duration_ms)),
    );
    row.addEventListener("click", (event) => {
      if (event.target !== check) toggleArtistSelection(index);
    });
    row.addEventListener("dblclick", () => playArtistSelection([index]));
    row.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      if (!state.artistSelection.has(index)) {
        state.artistSelection.add(index);
        renderArtistDetail();
      }
      const count = state.artistSelection.size;
      openContextMenu(event.clientX, event.clientY, [
        {
          label: "Reproducir seleccionado",
          icon: "play",
          action: () => playArtistSelection([index]),
        },
        {
          label: `Reproducir selección (${count})`,
          icon: "play",
          action: () => playArtistSelection([...state.artistSelection]),
        },
        {
          label: `Añadir selección a la cola (${count})`,
          icon: "next",
          action: () => addArtistSelection([...state.artistSelection]),
        },
        {
          label: "Editar audio",
          icon: "eq",
          action: () => openEditor(track),
        },
        {
          label: "Eliminar del disco",
          icon: "close",
          danger: true,
          action: () => confirmDeleteTrack(track),
        },
        { separator: true },
        {
          label: "Abrir en el explorador",
          icon: "search",
          action: () => openFolderInSystem(track.path),
        },
        {
          label: "Copiar ruta",
          icon: "note",
          action: () => copyText(track.path),
        },
        { separator: true },
        {
          label: "Quitar de la selección",
          icon: "close",
          danger: true,
          action: () => {
            state.artistSelection.delete(index);
            renderArtistDetail();
          },
        },
      ]);
    });
    grid.append(row);
  });

  const actions = el("div", "artist-detail-actions");
  const count = state.artistSelection.size;
  const play = el("button", "btn primary", `Reproducir (${count})`);
  play.type = "button";
  play.disabled = count === 0;
  play.addEventListener("click", () =>
    playArtistSelection([...state.artistSelection]),
  );
  const add = el("button", "btn secondary", `Añadir a la cola (${count})`);
  add.type = "button";
  add.disabled = count === 0;
  add.addEventListener("click", () =>
    addArtistSelection([...state.artistSelection]),
  );
  actions.append(play, add);
  grid.append(actions);
}

async function playArtistSelection(indices) {
  if (!indices.length) return;
  const sorted = [...indices].sort((a, b) => a - b);
  const paths = sorted.map((index) => state.artistDetailTracks[index].path);
  try {
    await applyQueue(paths, "replace", 0);
  } catch (error) {
    showError(error);
  }
}

async function addArtistSelection(indices) {
  if (!indices.length) return;
  const sorted = [...indices].sort((a, b) => a - b);
  const paths = sorted.map((index) => state.artistDetailTracks[index].path);
  try {
    await applyQueue(paths, "append");
    toast(`${paths.length} pistas añadidas a la cola.`);
  } catch (error) {
    showError(error);
  }
}

async function appendArtist(artist) {
  try {
    const tracks = await api(`/library/artists/${artist.id}/tracks`);
    if (!tracks.length) {
      toast(`«${artist.name}» no tiene canciones.`);
      return;
    }
    await applyQueue(
      tracks.map((track) => track.path),
      "append",
    );
  } catch (error) {
    showError(error);
  }
}

async function applyQueue(paths, mode, start = null) {
  const payload = { mode, tracks: paths };
  if (start !== null) payload.start = start;
  const player = await api("/player/queue", {
    method: "POST",
    body: JSON.stringify(payload),
  });
  const dialog = $("#queue-dialog");
  if (dialog.open) dialog.close();
  state.pendingTracks = null;
  renderPlayer(player);
  startPolling();
}

/* ---------- Cola ---------- */

function renderQueue() {
  const player = state.player || {};
  const queue = player.queue || [];
  updateQueueNow(queue[player.current] || null);
  const total = queue.reduce((sum, track) => sum + (track.duration_ms || 0), 0);
  $("#queue-count").textContent = queue.length || "";
  $("#queue-total").textContent = total ? formatLongTime(total) : "";
  $("#queue-empty").classList.toggle("hidden", queue.length > 0);

  const signature = queue
    .map(
      (track) =>
        `${track.path}|${track.title}|${track.artist}|${track.album || ""}|${track.genre}`,
    )
    .join("|");
  const list = $("#queue-list");
  const highlight = `${player.current}|${player.next}`;
  if (signature === state.queueSignature) {
    // Sin reconstruir la lista: solo se mueve el resaltado cuando cambia.
    if (state.queueHighlight !== highlight) {
      state.queueHighlight = highlight;
      state.queueItems.forEach((item, index) => {
        if (!item) return;
        item.classList.toggle("current", player.current === index);
        item.classList.toggle("next", player.next === index);
      });
    }
    return;
  }
  state.queueSignature = signature;
  state.queueHighlight = highlight;
  state.queueItems = [];
  list.replaceChildren();

  // Agrupa por carpeta para reflejar álbumes/CDs dentro de un mismo artista.
  const groups = [];
  queue.forEach((track, index) => {
    const folder = parentFolder(track.path);
    const last = groups[groups.length - 1];
    if (last && last.folder === folder) {
      last.indices.push(index);
      last.duration += track.duration_ms || 0;
    } else {
      groups.push({
        folder,
        indices: [index],
        duration: track.duration_ms || 0,
      });
    }
  });

  for (const group of groups) {
    if (groups.length > 1) {
      const header = el("li", "queue-group");
      header.append(
        el("span", "queue-group-name", folderName(group.folder)),
        el(
          "span",
          "queue-group-meta",
          `${group.indices.length} · ${formatLongTime(group.duration)}`,
        ),
      );
      list.append(header);
    }

    for (const index of group.indices) {
      const track = queue[index];
      const item = el(
        "li",
        `queue-item${player.current === index ? " current" : ""}${
          player.next === index ? " next" : ""
        }`,
      );
      item.dataset.index = String(index);

      const drag = el("span", "queue-drag");
      drag.title = "Arrastrar para reordenar";
      drag.append(iconNode("grip"));

      const text = el("span", "queue-text");
      text.append(
        el("span", "queue-title", track.title || track.path),
        el("span", "queue-artist", track.artist || track.genre || ""),
      );

      const actions = el("span", "queue-actions");
      const info = el("button", "queue-action");
      info.type = "button";
      info.dataset.action = "info";
      info.title = "Información del archivo";
      info.append(iconNode("info"));
      const remove = el("button", "queue-action");
      remove.type = "button";
      remove.dataset.action = "remove";
      remove.title = "Quitar de la cola";
      remove.append(iconNode("close"));
      actions.append(info, remove);

      item.append(
        drag,
        el("span", "queue-index", String(index + 1)),
        text,
        actions,
        el("span", "queue-duration", formatTime(track.duration_ms || 0)),
      );
      state.queueItems[index] = item;
      list.append(item);
    }
  }
}

function parentFolder(path) {
  const index = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return index > 0 ? path.slice(0, index) : "";
}

/// Cabecera de la cola: carátula circular del artista, su nombre y el álbum.
function updateQueueNow(track) {
  const key = track
    ? `${track.path}|${track.artist}|${track.album || ""}`
    : null;
  if (state.queueNowPath === key) return;
  state.queueNowPath = key;

  const image = $("#queue-now-cover");
  const fallback = $("#queue-now-fallback");
  $("#queue-now-artist").textContent = track?.artist || "Sin reproducción";
  $("#queue-now-album").textContent = track
    ? track.album || folderName(parentFolder(track.path))
    : "";

  if (track?.artist_id) {
    image.onload = () => {
      image.classList.remove("hidden");
      fallback?.classList.add("hidden");
    };
    image.onerror = () => {
      image.classList.add("hidden");
      fallback?.classList.remove("hidden");
    };
    image.src = `/api/library/artists/${track.artist_id}/cover`;
  } else {
    image.classList.add("hidden");
    fallback?.classList.remove("hidden");
  }
}

function clearDropMarks() {
  document.querySelectorAll(".queue-item").forEach((node) =>
    node.classList.remove("drop-before", "drop-after"),
  );
}

/* ---------- Arrastrar pistas a la cola o al reproductor ---------- */

function makeDraggable(node, track) {
  node.draggable = true;
  node.addEventListener("dragstart", (event) => {
    event.dataTransfer.setData(
      "text/plain",
      JSON.stringify({ kind: "track", path: track.path }),
    );
    event.dataTransfer.effectAllowed = "copy";
  });
}

/// Resuelve lo que se suelta: pista, álbum o artista completo.
async function resolveDrop(raw) {
  if (!raw) return [];
  try {
    const payload = JSON.parse(raw);
    if (payload.kind === "track") return payload.path ? [payload.path] : [];
    if (payload.kind === "artist") {
      const tracks = await api(`/library/artists/${payload.id}/tracks`);
      return tracks.map((track) => track.path);
    }
    if (payload.kind === "album") {
      const tracks = await api(`/library/artists/${payload.artistId}/tracks`);
      return tracks
        .filter((track) => parentFolder(track.path) === payload.path)
        .map((track) => track.path);
    }
  } catch {
    // Compatibilidad: una ruta suelta.
    return [raw];
  }
  return [];
}

function bindDropTargets() {
  // Un archivo soltado desde el explorador del sistema no debe hacer que el
  // WebView intente abrirlo (eso colgaba la interfaz).
  document.addEventListener("dragover", (event) => event.preventDefault());
  document.addEventListener("drop", (event) => {
    event.preventDefault();
    handleSystemDrop(event);
  });

  const targets = [
    [".queue-panel", "append"],
    // Soltar sobre el reproductor añade a la cola.
    [".player", "append"],
  ];
  for (const [selector, mode] of targets) {
    const node = document.querySelector(selector);
    if (!node) continue;
    node.addEventListener("dragover", (event) => {
      const types = event.dataTransfer.types;
      if (types.includes("Files") || types.includes("text/uri-list")) {
        event.preventDefault();
        node.classList.add("drop-target");
        return;
      }
      if (!types.includes("text/plain")) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "copy";
      node.classList.add("drop-target");
    });
    node.addEventListener("dragleave", () =>
      node.classList.remove("drop-target"),
    );
    node.addEventListener("drop", async (event) => {
      event.preventDefault();
      node.classList.remove("drop-target");
      const transfer = event.dataTransfer;
      if (!transfer) return;
      // Los archivos del sistema los gestiona el manejador global.
      if (
        transfer.files?.length ||
        transfer.types.includes("text/uri-list")
      ) {
        return;
      }
      const paths = await resolveDrop(transfer.getData("text/plain"));
      if (!paths.length) return;
      applyQueue(paths, mode).catch(showError);
    });
  }
}

/// Convierte una URI `file://` en ruta local.
function uriToPath(uri) {
  try {
    const url = new URL(uri);
    if (url.protocol !== "file:") return null;
    return decodeURIComponent(url.pathname);
  } catch {
    return null;
  }
}

/// Archivos soltados desde el explorador del sistema: los añade a la cola.
function handleSystemDrop(event) {
  if (event.target.closest?.("input, textarea")) return;
  const transfer = event.dataTransfer;
  if (!transfer) return;
  const uriList = transfer.getData("text/uri-list");
  const paths = uriList
    ? uriList
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter((line) => line && !line.startsWith("#"))
        .map(uriToPath)
        .filter(Boolean)
    : [];
  // Algunos gestores dejan la ruta en text/plain.
  const plain = transfer.getData("text/plain");
  if (!paths.length && plain?.startsWith("/")) {
    paths.push(plain);
  }
  if (!paths.length) {
    if (transfer.files?.length) {
      toast("No se pudo leer la ruta del archivo; usa el botón Abrir.", true);
    }
    return;
  }
  api("/player/open", {
    method: "POST",
    body: JSON.stringify({ paths }),
  })
    .then((player) => {
      renderPlayer(player);
      startPolling();
      toast(`${paths.length} archivo(s) añadidos a la cola.`);
    })
    .catch(() => {
      toast("No se pudo añadir el archivo; usa el botón Abrir.", true);
    });
}

/// Reemplaza la cola desde la interfaz (ordenar, deduplicar, aleatorio).
function replaceQueue(queue, current) {
  if (!queue.length) {
    control("clear_queue").catch(showError);
    return;
  }
  control("set_queue", { queue, index: Math.max(0, current) }).catch(
    showError,
  );
}

function sortQueueByAlbum() {
  const player = state.player;
  const queue = [...(player?.queue || [])];
  if (queue.length < 2) return;
  const currentTrack = queue[player.current];
  queue.sort(
    (a, b) =>
      parentFolder(a.path).localeCompare(parentFolder(b.path)) ||
      a.path.localeCompare(b.path),
  );
  const current = currentTrack
    ? queue.findIndex((track) => track.path === currentTrack.path)
    : 0;
  replaceQueue(queue, current);
}

function dedupeQueue() {
  const player = state.player;
  const original = player?.queue || [];
  if (original.length < 2) return;
  const seen = new Set();
  const queue = [];
  let current = 0;
  original.forEach((track, index) => {
    if (seen.has(track.path)) return;
    seen.add(track.path);
    if (index === player.current) current = queue.length;
    queue.push(track);
  });
  if (queue.length === original.length) {
    toast("No hay duplicados.");
    return;
  }
  replaceQueue(queue, current);
}

function shuffleQueue() {
  const player = state.player;
  const queue = [...(player?.queue || [])];
  if (queue.length < 2) return;
  const currentTrack = queue[player.current];
  for (let i = queue.length - 1; i > 0; i -= 1) {
    const j = Math.floor(Math.random() * (i + 1));
    [queue[i], queue[j]] = [queue[j], queue[i]];
  }
  const current = currentTrack
    ? queue.findIndex((track) => track.path === currentTrack.path)
    : 0;
  replaceQueue(queue, current);
}

/// Eventos de la cola delegados en el contenedor: un solo listener sirve
/// para todas las pistas y la lista se reconstruye mucho más rápido.
function bindQueueEvents() {
  const list = $("#queue-list");

  list.addEventListener("click", (event) => {
    if (event.target.closest(".queue-drag")) return;
    const item = event.target.closest(".queue-item");
    if (!item) return;
    const index = Number(item.dataset.index);
    if (!Number.isInteger(index)) return;
    const action = event.target.closest(".queue-action");
    if (action) {
      event.stopPropagation();
      action.classList.add("pulse");
      setTimeout(() => action.classList.remove("pulse"), 500);
      if (action.dataset.action === "info") {
        const track = state.player?.queue?.[index];
        if (track) showTrackInfo(track);
      } else {
        control("remove_index", { index }).catch(showError);
      }
      return;
    }
    control("play_index", { index }).catch(showError);
  });

  list.addEventListener("contextmenu", (event) => {
    const item = event.target.closest(".queue-item");
    if (!item) return;
    event.preventDefault();
    const index = Number(item.dataset.index);
    const track = state.player?.queue?.[index];
    if (!track) return;
    openContextMenu(event.clientX, event.clientY, [
      {
        label: "Reproducir ahora",
        icon: "play",
        action: () => control("play_index", { index }).catch(showError),
      },
      {
        label: "Información",
        icon: "info",
        action: () => showTrackInfo(track),
      },
      {
        label: "Editar audio",
        icon: "eq",
        action: () => openEditor(track),
      },
      {
        label: "Eliminar del disco",
        icon: "close",
        danger: true,
        action: () => confirmDeleteTrack(track),
      },
      {
        label: "Abrir en el explorador",
        icon: "search",
        action: () => openFolderInSystem(track.path),
      },
      {
        label: "Copiar ruta",
        icon: "note",
        action: () => copyText(track.path),
      },
      { separator: true },
      {
        label: "Quitar de la cola",
        icon: "close",
        danger: true,
        action: () => control("remove_index", { index }).catch(showError),
      },
      {
        label: "Vaciar la cola",
        icon: "close",
        danger: true,
        action: () => clearQueue(),
      },
    ]);
  });

  list.addEventListener("pointerdown", (event) => {
    const drag = event.target.closest(".queue-drag");
    const item = drag?.closest(".queue-item");
    if (!drag || !item) return;
    event.preventDefault();
    event.stopPropagation();
    drag.setPointerCapture(event.pointerId);
    item.classList.add("dragging");
    const from = Number(item.dataset.index);
    let to = from;
    let after = false;

    // Vista flotante que sigue al puntero: arrastre fluido y moderno.
    const ghost = item.cloneNode(true);
    ghost.classList.add("queue-drag-ghost");
    ghost.classList.remove("dragging");
    ghost.style.width = `${item.getBoundingClientRect().width}px`;
    document.body.append(ghost);
    const placeGhost = (x, y) => {
      ghost.style.transform = `translate(${x + 14}px, ${y - 18}px) scale(1.02)`;
    };
    placeGhost(event.clientX, event.clientY);

    const onMove = (moveEvent) => {
      placeGhost(moveEvent.clientX, moveEvent.clientY);
      const listRect = list.getBoundingClientRect();
      if (moveEvent.clientY < listRect.top + 42) list.scrollTop -= 14;
      else if (moveEvent.clientY > listRect.bottom - 42) list.scrollTop += 14;

      const node = document
        .elementFromPoint(moveEvent.clientX, moveEvent.clientY)
        ?.closest(".queue-item");
      clearDropMarks();
      if (!node || node === item) return;
      const target = Number(node.dataset.index);
      if (!Number.isInteger(target)) return;
      const rect = node.getBoundingClientRect();
      after = moveEvent.clientY > rect.top + rect.height / 2;
      node.classList.add(after ? "drop-after" : "drop-before");
      to = target;
    };
    const onUp = () => {
      item.classList.remove("dragging");
      clearDropMarks();
      ghost.classList.add("ghost-drop");
      setTimeout(() => ghost.remove(), 200);
      drag.removeEventListener("pointermove", onMove);
      drag.removeEventListener("pointerup", onUp);
      drag.removeEventListener("pointercancel", onUp);
      if (to === from) return;
      let target = after ? to + 1 : to;
      if (from < target) target -= 1;
      if (target !== from) {
        control("move_index", { from, to: target }).catch(showError);
      }
    };
    drag.addEventListener("pointermove", onMove);
    drag.addEventListener("pointerup", onUp);
    drag.addEventListener("pointercancel", onUp);
  });
}

function folderName(folder) {
  if (!folder) return "";
  const index = Math.max(folder.lastIndexOf("/"), folder.lastIndexOf("\\"));
  return index >= 0 ? folder.slice(index + 1) : folder;
}

/// Tiempo con precisión de centésimas para selecciones cortas.
function formatPreciseTime(ms) {
  const value = Math.max(0, ms || 0);
  return value < 10000 ? `${(value / 1000).toFixed(2)} s` : formatTime(value);
}

function formatLongTime(ms) {
  const total = Math.max(0, Math.round((ms || 0) / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  if (hours > 0) {
    return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  }
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

/* ---------- Reproductor ---------- */

function renderPlayer(player) {
  if (!player) return;
  state.player = player;
  const track = player.queue?.[player.current];
  const duration = effectiveDuration();

  $(".player").classList.toggle("playing", !!player.playing);
  setIcon($("#play-btn"), player.playing ? "pause" : "play");
  $("#np-title").textContent = track?.title || "Sin reproducción";
  $("#np-meta").textContent = track
    ? [track.artist, track.genre].filter(Boolean).join(" · ")
    : "";
  const nextTrack = player.next != null ? player.queue?.[player.next] : null;
  const nextUp = $("#next-up");
  nextUp.textContent = nextTrack
    ? `Siguiente: ${nextTrack.title} · ${nextTrack.artist}`
    : "";
  nextUp.classList.toggle("hidden", !nextTrack);
  $("#total-time").textContent = formatTime(duration);
  // Mientras el motor procesa un seek, se mantiene la posición elegida para
  // que la barra no salte hacia atrás (precisión percibida al arrastrar).
  const position = resolvePendingSeek(player.position_ms, track?.path);
  if (!state.seekDragging) {
    $("#current-time").textContent = formatPosition(position, duration);
    updateWaveformProgress(position, duration);
    updateLineProgress(position, duration);
  }
  state.lastPositionMs = position;
  state.lastRenderAt = performance.now();
  if (!state.volumeDragging) {
    $("#volume").value = Math.round((player.volume ?? 0.8) * 100);
    $("#settings-volume").value = $("#volume").value;
    updateVolumeUi($("#volume").value);
  }
  const muted = (player.volume ?? 0) === 0;
  setIcon($("#mute-btn"), muted ? "mute" : "volume");
  setIcon($("#volume-btn"), muted ? "mute" : "volume");

  const shuffleBtn = $("#shuffle-btn");
  shuffleBtn.classList.toggle("active", Boolean(player.shuffle));
  shuffleBtn.title = player.shuffle
    ? "Aleatorio: activado"
    : "Aleatorio: desactivado";
  const repeatBtn = $("#repeat-btn");
  const repeat = player.repeat || "off";
  setIcon(repeatBtn, repeat === "one" ? "repeat-one" : "repeat");
  repeatBtn.classList.toggle("active", repeat !== "off");
  repeatBtn.title =
    repeat === "one"
      ? "Repetir: una pista"
      : repeat === "all"
        ? "Repetir: toda la cola"
        : "Repetir: desactivado";

  renderQueue();
  updateCover(track);
  if (track?.path !== state.waveformPath) {
    loadWaveform(track?.path || null);
  }
  if (track?.path !== state.currentPath) {
    loadLyrics(track?.path || null);
    flashNowPlaying();
    closeCoverPreview();
  } else {
    updateActiveLyric(player.position_ms);
  }
}

/// Reinicia la animación de entrada del bloque «sonando ahora».
function flashNowPlaying() {
  const node = $(".now-playing");
  node.classList.remove("flash");
  void node.offsetWidth;
  node.classList.add("flash");
}

/* ---------- Carátula ampliada ---------- */

let coverPreviewTimer = null;

function openCoverPreview() {
  const image = $("#cover");
  if (!image.src || image.classList.contains("hidden")) return;
  const preview = $("#cover-preview");
  $("#cover-preview-img").src = image.src;
  preview.classList.remove("hidden", "closing");
  void preview.offsetWidth; // reinicia las animaciones
  clearTimeout(coverPreviewTimer);
  coverPreviewTimer = setTimeout(closeCoverPreview, 5000);
}

function closeCoverPreview() {
  clearTimeout(coverPreviewTimer);
  const preview = $("#cover-preview");
  if (!preview || preview.classList.contains("hidden")) return;
  preview.classList.add("closing");
  setTimeout(() => {
    preview.classList.add("hidden");
    preview.classList.remove("closing");
  }, 200);
}

function updateCover(track) {
  const path = track?.path || null;
  const image = $("#cover");
  const fallback = $("#cover-fallback");
  if (path === state.lastCoverPath) return;
  state.lastCoverPath = path;

  // Fondo del reproductor: la misma carátula, estirada y difuminada.
  // Se usa la miniatura para que el desenfoque no procese imágenes enormes.
  const background = $("#player-bg");
  const version = state.coverVersion ? `&t=${state.coverVersion}` : "";
  if (background) {
    background.style.backgroundImage = path
      ? `url("/api/track/cover?path=${encodeURIComponent(path)}${state.mini ? "" : "&thumb=1"}${version}")`
      : "none";
  }
  $(".player")?.style.setProperty("--cover-tint", "transparent");

  if (!path) {
    image.classList.add("hidden");
    fallback.classList.remove("hidden");
    return;
  }
  image.classList.add("hidden");
  fallback.classList.remove("hidden");
  image.classList.remove("loaded");
  image.onload = () => {
    image.classList.remove("hidden");
    fallback.classList.add("hidden");
    image.classList.add("loaded");
    const tint = coverTint(image);
    if (tint) $(".player")?.style.setProperty("--cover-tint", tint);
  };
  image.onerror = () => {
    image.classList.add("hidden");
    fallback.classList.remove("hidden");
  };
  image.src = `/api/track/cover?path=${encodeURIComponent(path)}${version}`;
}

/// Color medio de la carátula para teñir el fondo del reproductor.
function coverTint(image) {
  try {
    const canvas = document.createElement("canvas");
    canvas.width = 12;
    canvas.height = 12;
    const context = canvas.getContext("2d");
    context.drawImage(image, 0, 0, 12, 12);
    const { data } = context.getImageData(0, 0, 12, 12);
    let r = 0;
    let g = 0;
    let b = 0;
    let count = 0;
    for (let i = 0; i < data.length; i += 4) {
      if (data[i + 3] < 40) continue;
      r += data[i];
      g += data[i + 1];
      b += data[i + 2];
      count += 1;
    }
    if (!count) return null;
    return `rgb(${Math.round(r / count)}, ${Math.round(g / count)}, ${Math.round(b / count)})`;
  } catch {
    return null;
  }
}

/// Aplica el modo compacto o normal del reproductor.
function applyCompact() {
  $(".player").classList.toggle("compact", state.playerCompact);
  $("#compact-btn").title = state.playerCompact
    ? "Expandir reproductor"
    : "Modo compacto";
}

/// Mini reproductor cuadrado (solo el panel de reproducción).
function toggleMini(force) {
  const next = force ?? !state.mini;
  if (next === state.mini) return;
  state.mini = next;
  applyMini();
  // La ventana nativa se adapta: pequeña en mini y maximizada al volver.
  const size = next
    ? { width: 420, height: 420, maximize: false }
    : { width: 1280, height: 800, maximize: true };
  api("/window/size", {
    method: "POST",
    body: JSON.stringify(size),
  }).catch(() => {});
}

function applyMini() {
  document.body.classList.toggle("mini-mode", state.mini);
  $(".player").classList.toggle("mini", state.mini);
  $("#mini-btn").classList.toggle("active", state.mini);
  $("#mini-btn").title = state.mini
    ? "Volver a la vista completa"
    : "Mini reproductor";
  $("#mini-restore").classList.toggle("hidden", !state.mini);
  // En mini no hay desenfoque: se puede usar la carátula completa.
  state.lastCoverPath = null;
  updateCover(state.player?.queue?.[state.player?.current]);
}

/// Mueve el foco visual por las listas con J/K y lo activa con Enter.
function navigateList(direction) {
  const items = Array.from(
    document.querySelectorAll(
      "#artists-grid .artist-card, #artists-grid .media-row, #queue-list .queue-item",
    ),
  ).filter((node) => node.offsetParent !== null);
  if (!items.length) return;
  let index = items.findIndex((node) => node.classList.contains("list-focus"));
  index =
    index === -1
      ? direction > 0
        ? 0
        : items.length - 1
      : (index + direction + items.length) % items.length;
  items.forEach((node) => node.classList.remove("list-focus"));
  items[index].classList.add("list-focus");
  items[index].scrollIntoView({ block: "nearest" });
}

function startPolling() {
  if (state.pollTimer) return;
  poll();
}

async function poll() {
  try {
    const position = await api("/player/position");
    const known = state.player;
    if (!known || position.current !== known.current || !known.queue.length) {
      // Cambió la pista (o no hay estado local): se pide el estado completo.
      const player = await api("/player/state");
      renderPlayer(player);
    } else {
      renderPosition(position);
    }
  } catch {
    /* el servidor puede estar cerrándose */
  }
  if (state.scanning) {
    await checkScanStatus();
    // Mientras se carga música, revisa la biblioteca en cada vuelta.
    state.revisionCheckAt = 0;
  }
  maybeCheckRevision();
  const delay = state.player?.playing ? 400 : 1200;
  state.pollTimer = setTimeout(poll, delay);
}

/// Actualiza solo la parte que cambia con la reproducción.
function renderPosition(data) {
  const player = state.player;
  if (!player) return;
  player.position_ms = data.position_ms;
  player.duration_ms = data.duration_ms;
  player.playing = data.playing;
  player.current = data.current;
  const track = player.queue?.[data.current];
  const duration = effectiveDuration();
  const position = resolvePendingSeek(data.position_ms, track?.path);

  $(".player").classList.toggle("playing", Boolean(data.playing));
  setIcon($("#play-btn"), data.playing ? "pause" : "play");
  if (!state.seekDragging) {
    $("#current-time").textContent = formatPosition(position, duration);
    updateWaveformProgress(position, duration);
    updateLineProgress(position, duration);
  }
  state.lastPositionMs = position;
  state.lastRenderAt = performance.now();
}

/// Mantiene la posición pedida en un seek hasta que el motor la confirma.
function resolvePendingSeek(position, trackPath) {
  if (!state.pendingSeek) return position;
  const sameTrack = state.pendingSeek.trackPath === trackPath;
  const close = Math.abs(position - state.pendingSeek.position) < 1200;
  if (!sameTrack || close || Date.now() - state.pendingSeek.at > 1500) {
    state.pendingSeek = null;
    return position;
  }
  return state.pendingSeek.position;
}

/// Interpola entre sondeos para que la barra avance de forma continua.
function animationLoop() {
  const player = state.player;
  if (
    player?.playing &&
    !state.seekDragging &&
    player.current !== null &&
    player.current !== undefined
  ) {
    const duration = effectiveDuration();
    if (duration > 0) {
      const position = Math.min(
        duration,
        state.lastPositionMs + (performance.now() - state.lastRenderAt),
      );
      setWaveformRatio(position / duration);
      const now = performance.now();
      if (now - state.lastTimeText > 200) {
        state.lastTimeText = now;
        $("#current-time").textContent = formatPosition(position, duration);
      }
    }
  }
  requestAnimationFrame(animationLoop);
}

/* ---------- Carga de música (progreso + aviso) ---------- */

async function checkScanStatus() {
  try {
    const status = await api("/library/scan-status");
    updateScanNotice(status);
  } catch {
    /* sin conexión momentánea */
  }
}

function updateScanNotice(status) {
  if (!status) return;
  const notice = $("#scan-notice");
  const title = $("#scan-title");
  const detail = $("#scan-detail");
  const close = $("#scan-close");

  if (status.scanning) {
    state.scanning = true;
    clearTimeout(state.scanHideTimer);
    notice.classList.remove("hidden", "success", "error");
    close.classList.add("hidden");
    title.textContent = "Cargando música…";
    detail.textContent = `${status.tracks || 0} canciones · ${status.artists || 0} artistas · ${status.genres || 0} géneros`;
    return;
  }

  if (!status.finished) return;
  state.scanning = false;
  clearTimeout(state.scanHideTimer);
  notice.classList.remove("hidden");
  close.classList.remove("hidden");

  if (status.error) {
    notice.classList.remove("success");
    notice.classList.add("error");
    title.textContent = "No se pudo cargar la música";
    detail.textContent = status.error;
    return;
  }

  notice.classList.remove("error");
  notice.classList.add("success");
  if (status.tracks === 0) {
    notice.classList.remove("success");
    notice.classList.add("error");
    title.textContent = "No se encontraron canciones";
    detail.textContent =
      "Comprueba que la carpeta siga la estructura Musica/Género/Artista.";
    return;
  }
  title.textContent = "Música cargada";
  detail.textContent = `${status.tracks} canciones · ${status.artists} artistas · ${status.genres} géneros`;
  state.scanHideTimer = setTimeout(() => notice.classList.add("hidden"), 6000);
}

/* ---------- Biblioteca en vivo (inotify) ---------- */

function maybeCheckRevision() {
  const now = Date.now();
  if (state.revisionBusy || now - state.revisionCheckAt < 4000) return;
  state.revisionCheckAt = now;
  checkRevision();
}

async function checkRevision() {
  state.revisionBusy = true;
  try {
    const { revision } = await api("/library/revision");
    if (state.lastRevision !== null && revision !== state.lastRevision) {
      await refreshLibrary();
    }
    state.lastRevision = revision;
  } catch {
    /* sin conexión momentánea */
  } finally {
    state.revisionBusy = false;
  }
}

async function refreshLibrary() {
  state.genres = await api("/library/genres");
  renderGenres();
  state.browseCache.clear();
  state.paletteData = null;
  await loadBrowse();
}

async function control(action, extra = {}) {  const player = await api("/player/control", {
    method: "POST",
    body: JSON.stringify({ action, ...extra }),
  });
  renderPlayer(player);
  startPolling();
}

/// Vacía la cola y detiene la reproducción.
async function clearQueue() {
  try {
    const player = await api("/player/control", {
      method: "POST",
      body: JSON.stringify({ action: "clear_queue" }),
    });
    renderPlayer(player);
  } catch (error) {
    showError(error);
  }
}

/// Abre archivos sueltos (fuera de la biblioteca): se añaden a la cola y
/// se reproducen.
async function openFiles() {
  try {
    const picked = await api("/open-files/pick", { method: "POST" });
    if (picked?.cancelled) return;
    const player = await api("/player/open", {
      method: "POST",
      body: JSON.stringify({ paths: picked.paths }),
    });
    renderPlayer(player);
    startPolling();
  } catch (error) {
    showError(error);
  }
}

/* ---------- Forma de onda (barra de progreso) ---------- */

/// Duración más fiable: la de la onda decodificada si es de la pista actual
/// (los metadatos pueden estimarla mal, sobre todo en MP3 VBR).
function effectiveDuration() {
  const track = state.player?.queue?.[state.player?.current];
  if (state.waveform?.duration_ms && state.waveformPath === track?.path) {
    return state.waveform.duration_ms;
  }
  return state.player?.duration_ms || track?.duration_ms || 0;
}

function seekRatio(event) {
  const rect = $("#seek").getBoundingClientRect();
  return Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
}

/// Seek inmediato durante el arrastre, sin esperar la respuesta.
function scrubSeek(position) {
  state.pendingSeek = {
    position,
    trackPath: state.player?.queue?.[state.player?.current]?.path || null,
    at: Date.now(),
  };
  api("/player/seek", {
    method: "POST",
    body: JSON.stringify({ position_ms: position }),
  }).catch(() => {});
}

let seekNudgeTimer = null;

/// Mueve la posición con la rueda o ↑/↓ acumulando el desplazamiento y
/// enviando un único seek al dejar de mover.
function nudgeSeek(deltaMs) {
  const duration = effectiveDuration();
  const base = state.pendingSeek?.position ?? state.player?.position_ms ?? 0;
  const target = Math.max(
    0,
    Math.min(duration || Number.MAX_SAFE_INTEGER, base + deltaMs),
  );
  state.pendingSeek = {
    position: target,
    trackPath: state.player?.queue?.[state.player?.current]?.path || null,
    at: Date.now(),
  };
  setWaveformRatio(duration ? target / duration : 0);
  updateLineProgress(target, duration);
  $("#current-time").textContent = formatPosition(target, duration);
  clearTimeout(seekNudgeTimer);
  seekNudgeTimer = setTimeout(() => scrubSeek(Math.round(target)), 120);
}

async function seekTo(position) {
  state.pendingSeek = {
    position,
    trackPath: state.player?.queue?.[state.player?.current]?.path || null,
    at: Date.now(),
  };
  const duration = effectiveDuration();
  $("#current-time").textContent = formatPosition(position, duration);
  updateWaveformProgress(position, duration);
  updateLineProgress(position, duration);
  try {
    const player = await api("/player/seek", {
      method: "POST",
      body: JSON.stringify({ position_ms: position }),
    });
    renderPlayer(player);
  } catch (error) {
    showError(error);
  }
}

function updateLineProgress(positionMs, durationMs) {
  const line = $("#seek-line");
  if (!line) return;
  const percent = durationMs
    ? Math.min(100, (positionMs / durationMs) * 100)
    : 0;
  line.value = percent * 10;
  line.style.setProperty("--progress", `${percent}%`);
}

async function loadWaveform(path) {
  state.waveformPath = path;
  state.waveform = null;
  state.waveformBars = [];
  state.playedIndex = -1;
  const container = $("#seek");
  container.replaceChildren();
  container.classList.toggle("loading", Boolean(path));
  if (!path) return;
  try {
    const data = await api(`/track/waveform?path=${encodeURIComponent(path)}`);
    if (state.waveformPath !== path) return;
    state.waveform = data;
    renderWaveform(data.peaks || []);
  } catch {
    if (state.waveformPath === path) renderWaveform([]);
  } finally {
    if (state.waveformPath === path) container.classList.remove("loading");
  }
}

function renderWaveform(peaks) {
  const container = $("#seek");
  container.replaceChildren();
  state.waveformBars = [];
  state.playedIndex = -1;
  // Número de barras según el ancho real: ~3 px por barra para que quepan
  // siempre (con 480 barras y huecos, la onda se desbordaba del contenedor).
  const width = container.getBoundingClientRect().width || 600;
  const source = peaks.length ? peaks : new Array(120).fill(40);
  const count = Math.max(60, Math.min(source.length, Math.round(width / 3)));
  const fragment = document.createDocumentFragment();
  for (let index = 0; index < count; index += 1) {
    const start = Math.floor((index * source.length) / count);
    const end = Math.max(
      start + 1,
      Math.floor(((index + 1) * source.length) / count),
    );
    let peak = 0;
    for (let i = start; i < end; i += 1) peak = Math.max(peak, source[i]);
    const bar = document.createElement("i");
    bar.style.height = `${Math.max(6, Math.round((peak / 255) * 100))}%`;
    fragment.append(bar);
    state.waveformBars.push(bar);
  }
  container.append(fragment);
}

/// Colorea solo el tramo que cambia desde el último progreso pintado.
function setWaveformRatio(ratio) {
  const bars = state.waveformBars;
  if (!bars.length) return;
  const index = Math.round(Math.min(1, Math.max(0, ratio)) * bars.length);
  const previous = state.playedIndex;
  if (index === previous) return;
  if (index > previous) {
    for (let i = Math.max(0, previous); i < index; i += 1) {
      bars[i]?.classList.add("played");
    }
  } else {
    for (let i = index; i < previous; i += 1) {
      bars[i]?.classList.remove("played");
    }
  }
  state.playedIndex = index;
}

function updateWaveformProgress(positionMs, durationMs) {
  if (state.seekDragging) return;
  setWaveformRatio(durationMs ? positionMs / durationMs : 0);
  const percent = durationMs
    ? Math.min(100, (positionMs / durationMs) * 100)
    : 0;
  $("#seek").setAttribute("aria-valuenow", String(Math.round(percent)));
}

/* ---------- Letras ---------- */

async function loadLyrics(path) {
  state.currentPath = path;
  state.activeLyric = -1;
  if (!path) {
    renderLyrics({ source: "none", synced: false, lines: [] });
    return;
  }
  try {
    const lyrics = await api(`/track/lyrics?path=${encodeURIComponent(path)}`);
    if (state.currentPath !== path) return;
    renderLyrics(lyrics);
  } catch (error) {
    if (state.currentPath === path) {
      renderLyrics({ source: "none", synced: false, lines: [] });
    }
    showError(error);
  }
}

function renderLyrics(lyrics) {
  state.lyrics = lyrics;
  state.lyricLines = [];
  state.activeLyric = -1;
  const container = $("#lyrics");
  container.replaceChildren();
  $("#lyrics-source").textContent = SOURCE_LABELS[lyrics.source] || "";

  if (!lyrics.lines?.length) {
    container.append(el("p", "empty", "Este archivo no contiene letra incrustada."));
    return;
  }

  lyrics.lines.forEach((line, index) => {
    const node = el("div", `lyric-line${lyrics.synced ? " synced" : ""}`);
    if (line.timestamp_ms !== null && line.timestamp_ms !== undefined) {
      node.append(el("span", "lyric-time", formatTime(line.timestamp_ms)));
    }
    node.append(document.createTextNode(line.text || "♪"));
    if (lyrics.synced && line.timestamp_ms != null) {
      node.addEventListener("click", () =>
        api("/player/seek", {
          method: "POST",
          body: JSON.stringify({ position_ms: line.timestamp_ms }),
        }).then((player) => renderPlayer(player)),
      );
    }
    container.append(node);
    state.lyricLines.push(node);
  });
}

function updateActiveLyric(positionMs) {
  if (!state.lyrics?.synced || !state.lyricLines.length) return;
  let active = -1;
  state.lyrics.lines.forEach((line, index) => {
    if (line.timestamp_ms != null && line.timestamp_ms <= positionMs) active = index;
  });
  if (active === state.activeLyric) return;
  state.lyricLines.forEach((node, index) =>
    node.classList.toggle("active", index === active),
  );
  state.activeLyric = active;
  if (active >= 0) {
    state.lyricLines[active].scrollIntoView({ block: "nearest", behavior: "smooth" });
  }
}

/* ---------- Ajustes / bienvenida ---------- */

function openWelcome() {
  const dialog = $("#welcome-dialog");
  $("#welcome-path").value = state.config?.root_folder || "";
  $("#welcome-error").classList.add("hidden");
  if (!dialog.open) dialog.showModal();
}

async function pickRoot() {
  const button = $("#welcome-pick");
  setBusy(button, true, "Abriendo…");
  try {
    const result = await api("/config/root/pick", { method: "POST" });
    if (result?.cancelled) return;
    applyRoot(result);
  } catch (error) {
    showRootError(error);
  } finally {
    setBusy(button, false);
  }
}

async function setRoot(path) {
  if (!path || !path.trim()) {
    showRootError(new Error("Escribe o elige una carpeta."));
    return;
  }
  const button = $("#welcome-save");
  setBusy(button, true, "Cargando…");
  $("#welcome-error").classList.add("hidden");
  try {
    const result = await api("/config/root", {
      method: "PUT",
      body: JSON.stringify({ path: path.trim() }),
    });
    applyRoot(result);
  } catch (error) {
    showRootError(error);
  } finally {
    setBusy(button, false);
  }
}

function setBusy(button, busy, label) {
  if (!button) return;
  if (busy) {
    button.dataset.label = button.textContent;
    button.textContent = label;
    button.disabled = true;
  } else {
    button.textContent = button.dataset.label || button.textContent;
    button.disabled = false;
    delete button.dataset.label;
  }
}

function showRootError(error) {
  const formError = $("#welcome-error");
  formError.textContent = error instanceof Error ? error.message : String(error);
  formError.classList.remove("hidden");
}

function applyRoot(result) {
  const dialog = $("#welcome-dialog");
  if (dialog.open) dialog.close();
  $("#welcome-error").classList.add("hidden");
  state.activeGenre = null;
  state.config = {
    ...(state.config || {}),
    root_folder: result.path || $("#welcome-path").value.trim(),
    first_run_completed: true,
  };
  state.browseCache.clear();
  renderSettingsRoots();
  if (result.scanning) {
    state.scanning = true;
    state.revisionCheckAt = 0;
    updateScanNotice({ scanning: true, tracks: 0, artists: 0, genres: 0 });
  } else {
    toast("Biblioteca actualizada.");
  }
}

async function rescan() {
  if (!state.config?.root_folder) {
    openWelcome();
    return;
  }
  try {
    const result = await api("/config/root", {
      method: "PUT",
      body: JSON.stringify({ path: state.config.root_folder }),
    });
    applyRoot(result);
  } catch (error) {
    showError(error);
  }
}

/* ---------- Bibliotecas de música ---------- */

/// Pinta la lista de bibliotecas de Ajustes con la activa marcada.
function renderSettingsRoots() {
  const container = $("#settings-roots");
  if (!container) return;
  container.replaceChildren();
  const folders = state.config?.root_folders?.length
    ? state.config.root_folders
    : state.config?.root_folder
      ? [state.config.root_folder]
      : [];
  if (!folders.length) {
    container.append(el("p", "muted", "No hay carpetas añadidas."));
    return;
  }
  for (const folder of folders) {
    const row = el("label", "root-row");
    const radio = document.createElement("input");
    radio.type = "radio";
    radio.name = "library-root";
    radio.value = folder;
    radio.checked = folder === state.config?.root_folder;
    radio.addEventListener("change", () => switchRoot(folder));
    const path = el("span", "root-path mono", folder);
    const remove = el("button", "root-remove");
    remove.type = "button";
    remove.title = "Quitar carpeta";
    remove.innerHTML = iconMarkup("close");
    remove.addEventListener("click", (event) => {
      event.preventDefault();
      removeRoot(folder);
    });
    row.append(radio, path, remove);
    container.append(row);
  }
}

async function switchRoot(folder) {
  try {
    const result = await api("/config/root", {
      method: "PUT",
      body: JSON.stringify({ path: folder }),
    });
    applyRoot(result);
  } catch (error) {
    showError(error);
  }
}

async function addRoot() {
  try {
    const result = await api("/config/roots/pick", { method: "POST" });
    if (result?.cancelled) return;
    state.config = result;
    renderSettingsRoots();
    toast("Carpeta añadida.");
  } catch (error) {
    showError(error);
  }
}

async function removeRoot(folder) {
  try {
    state.config = await api("/config/roots", {
      method: "DELETE",
      body: JSON.stringify({ path: folder }),
    });
    renderSettingsRoots();
    toast("Carpeta quitada.");
  } catch (error) {
    showError(error);
  }
}

/// Consulta si la entrada de escritorio está instalada.
async function loadIntegrationStatus() {
  try {
    const status = await api("/system/integration");
    state.integrated = Boolean(status.integrated);
  } catch {
    state.integrated = false;
  }
  const checkbox = $("#settings-integration");
  if (checkbox) checkbox.checked = state.integrated;
}

function openSettings() {
  renderSettingsRoots();
  $("#settings-integration").checked = Boolean(state.integrated);
  $("#settings-theme").value = state.config?.theme || "dark";
  updateBackgroundSelect(state.config);
  $("#settings-accent").value = state.config?.accent || "#ff8a3d";
  $("#settings-background").value =
    state.config?.background_theme || "system";
  $("#settings-seek-style").value = state.config?.seek_style || "waveform";
  $("#settings-browse-mode").value = state.config?.browse_mode || "artists";
  $("#settings-genre-shape").value = state.config?.genre_shape || "circle";
  $("#settings-remember").checked = state.config?.remember_session !== false;
  $("#settings-volume").value = Math.round((state.player?.volume ?? 0.8) * 100);
  $("#settings-crossfade").value = String(state.config?.crossfade_ms || 0);
  $("#settings-artist-view").value = state.artistView || "grid";
  $("#settings-compact").checked = Boolean(state.playerCompact);
  $("#settings-time-remaining").checked = Boolean(state.timeRemaining);
  $("#settings-lyrics-size").value = state.config?.lyrics_font_size || 14;
  $("#settings-lyrics-align").value = state.config?.lyrics_align || "center";
  $("#settings-lyrics-glow").checked = Boolean(state.config?.lyrics_glow);
  $("#about-version").textContent = state.version
    ? `Versión ${state.version}`
    : "";
  switchSettingsTab(state.settingsTab || "appearance");
  const dialog = $("#settings-dialog");
  applyDialogSize(dialog, "settings");
  dialog.showModal();
  observeDialogSize(dialog, "settings");
}

/// Restaura el tamaño elegido para un diálogo (se guarda en `layout`).
function applyDialogSize(dialog, key) {
  const layout = state.config?.layout || {};
  if (layout[`${key}-w`]) dialog.style.width = `${layout[`${key}-w`]}px`;
  if (layout[`${key}-h`]) dialog.style.height = `${layout[`${key}-h`]}px`;
}

const dialogObservers = new Map();

/// Guarda el tamaño cuando el usuario redimensiona el diálogo.
function observeDialogSize(dialog, key) {
  if (dialogObservers.has(key)) return;
  let timer = null;
  const observer = new ResizeObserver(() => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      if (!dialog.open) return;
      const rect = dialog.getBoundingClientRect();
      const layout = { ...(state.config?.layout || {}) };
      layout[`${key}-w`] = Math.round(rect.width);
      layout[`${key}-h`] = Math.round(rect.height);
      state.config = { ...(state.config || {}), layout };
      savePreferences({ layout });
    }, 300);
  });
  observer.observe(dialog);
  dialogObservers.set(key, observer);
}

function openShortcuts() {
  renderShortcuts();
  const dialog = $("#shortcuts-dialog");
  applyDialogSize(dialog, "shortcuts");
  if (!dialog.open) dialog.showModal();
  observeDialogSize(dialog, "shortcuts");
}

function renderShortcuts() {
  const list = $("#shortcuts-list");
  if (!list) return;
  list.replaceChildren();

  for (const [action, label] of Object.entries(SHORTCUT_LABELS)) {
    const row = el("div", "shortcut-row");
    row.append(el("span", "shortcut-desc", label));
    const right = el("span", "shortcut-keys");
    const recording = state.recordingShortcut === action;
    right.append(
      el(
        "kbd",
        recording ? "recording" : "",
        recording ? "Pulsa una tecla…" : keyLabel(state.shortcuts[action]),
      ),
    );
    const edit = el("button", "shortcut-edit");
    edit.type = "button";
    edit.title = "Cambiar atajo";
    edit.innerHTML = iconMarkup("pencil");
    edit.addEventListener("click", () => startShortcutRecording(action));
    right.append(edit);
    row.append(right);
    list.append(row);
  }

  for (const [keys, description] of FIXED_SHORTCUTS) {
    const row = el("div", "shortcut-row fixed");
    row.append(el("span", "shortcut-desc", description));
    const right = el("span", "shortcut-keys");
    right.append(el("kbd", "", keys));
    row.append(right);
    list.append(row);
  }

  const reset = el("button", "btn ghost shortcut-reset", "Restablecer atajos");
  reset.type = "button";
  reset.addEventListener("click", resetShortcuts);
  list.append(reset);

  const editorList = $("#shortcuts-editor-list");
  if (editorList) {
    editorList.replaceChildren();
    for (const [keys, description] of EDITOR_SHORTCUTS) {
      const row = el("div", "shortcut-row fixed");
      row.append(el("span", "shortcut-desc", description));
      const right = el("span", "shortcut-keys");
      right.append(el("kbd", "", keys));
      row.append(right);
      editorList.append(row);
    }
  }
}

function switchShortcutsTab(name) {
  document.querySelectorAll("[data-shortcuts-tab]").forEach((tab) => {
    tab.classList.toggle("active", tab.dataset.shortcutsTab === name);
  });
  $("#shortcuts-list").classList.toggle("hidden", name !== "player");
  $("#shortcuts-editor-list").classList.toggle("hidden", name !== "editor");
}

/// Nombre legible de un código de tecla (`KeyN` → `N`).
function keyLabel(code) {
  if (!code) return "Sin atajo";
  const labels = {
    Space: "Espacio",
    ArrowRight: "→",
    ArrowLeft: "←",
    ArrowUp: "↑",
    ArrowDown: "↓",
    Equal: "+",
    Minus: "−",
    NumpadAdd: "+",
    NumpadSubtract: "−",
  };
  if (labels[code]) return labels[code];
  if (code.startsWith("Key")) return code.slice(3);
  if (code.startsWith("Digit")) return code.slice(5);
  if (code.startsWith("Numpad")) return code.slice(6);
  return code;
}

function startShortcutRecording(action) {
  state.recordingShortcut = action;
  renderShortcuts();
  const listener = (event) => {
    event.preventDefault();
    event.stopPropagation();
    document.removeEventListener("keydown", listener, true);
    if (event.key !== "Escape") assignShortcut(action, event.code);
    state.recordingShortcut = null;
    renderShortcuts();
  };
  document.addEventListener("keydown", listener, true);
}

function assignShortcut(action, code) {
  // Una tecla solo puede pertenecer a una acción.
  for (const name of Object.keys(state.shortcuts)) {
    if (name !== action && state.shortcuts[name] === code) {
      state.shortcuts[name] = "";
    }
  }
  state.shortcuts[action] = code;
  savePreferences({ shortcuts: state.shortcuts });
}

function resetShortcuts() {
  state.shortcuts = { ...SHORTCUT_DEFAULTS };
  savePreferences({ shortcuts: state.shortcuts });
  renderShortcuts();
}

/* ---------- Paleta de comandos (Ctrl+K) ---------- */

const PALETTE_ACTIONS = [
  {
    label: "Reproducir / pausar",
    icon: "play",
    run: () => control("toggle").catch(showError),
  },
  { label: "Mini reproductor", icon: "mini", run: () => toggleMini() },
  { label: "Ecualizador", icon: "eq", run: () => toggleEqPanel() },
  {
    label: "Aleatorio",
    icon: "shuffle",
    run: () => control("shuffle").catch(showError),
  },
  {
    label: "Repetir",
    icon: "repeat",
    run: () => control("repeat").catch(showError),
  },
  {
    label: "Atajos de teclado",
    icon: "keyboard",
    run: () => openShortcuts(),
  },
  { label: "Ajustes", icon: "settings", run: () => openSettings() },
];

function openPalette() {
  const dialog = $("#palette-dialog");
  if (dialog.open) {
    dialog.close();
    return;
  }
  $("#palette-input").value = "";
  dialog.showModal();
  $("#palette-input").focus();
  renderPalette("").catch(showError);
}

function closePalette() {
  $("#palette-dialog").close();
}

async function loadPaletteData() {
  if (state.paletteData) return state.paletteData;
  const [artists, albums, tracks, genres] = await Promise.all([
    api("/library/artists"),
    api("/library/albums"),
    api("/library/tracks"),
    api("/library/genres"),
  ]);
  state.paletteData = { artists, albums, tracks, genres };
  return state.paletteData;
}

async function renderPalette(query) {
  const data = await loadPaletteData();
  const filter = normalizeText(query);
  const matches = (text) => !filter || normalizeText(text).includes(filter);
  const container = $("#palette-results");
  if (!container) return;
  container.replaceChildren();
  const results = [];

  const addGroup = (title, entries) => {
    if (!entries.length) return;
    container.append(el("div", "palette-group", title));
    for (const entry of entries) {
      const row = el("button", "palette-item");
      row.type = "button";
      const icon = el("span", "palette-icon");
      icon.innerHTML = iconMarkup(entry.icon || "note");
      row.append(icon, el("span", "palette-label", entry.label));
      if (entry.sub) row.append(el("span", "palette-sub", entry.sub));
      row.addEventListener("click", () => {
        closePalette();
        entry.run();
      });
      container.append(row);
      results.push({ element: row, run: entry.run });
    }
  };

  addGroup(
    "Acciones",
    PALETTE_ACTIONS.filter((action) => matches(action.label)).slice(0, 4),
  );
  addGroup(
    "Artistas",
    data.artists
      .filter((artist) => matches(artist.name))
      .slice(0, 5)
      .map((artist) => ({
        label: artist.name,
        sub: `${artist.track_count} pistas`,
        icon: "grid",
        run: () => openArtistDetail(artist),
      })),
  );
  addGroup(
    "Álbumes",
    data.albums
      .filter((album) => matches(`${album.name} ${album.artist}`))
      .slice(0, 5)
      .map((album) => ({
        label: album.name,
        sub: album.artist,
        icon: "g-vinyl",
        run: () => playAlbum(album),
      })),
  );
  addGroup(
    "Pistas",
    data.tracks
      .filter((track) => matches(`${track.title} ${track.artist}`))
      .slice(0, 6)
      .map((track) => ({
        label: track.title,
        sub: track.artist,
        icon: "note",
        run: () => applyQueue([track.path], "replace").catch(showError),
      })),
  );
  addGroup(
    "Géneros",
    data.genres
      .filter((genre) => matches(genre.name))
      .slice(0, 5)
      .map((genre) => ({
        label: genre.name,
        sub: `${genre.track_count} pistas`,
        icon: "sparkle",
        run: () => selectGenre(genre.id),
      })),
  );

  state.paletteResults = results;
  state.paletteActive = 0;
  results[0]?.element.classList.add("active");
}

/// Cambia entre reproductor normal y mini reproductor.
function toggleCompact() {
  state.playerCompact = !state.playerCompact;
  applyCompact();
  savePreferences({ player_compact: state.playerCompact });
}

/// Cambia la pestaña visible de Ajustes.
function switchSettingsTab(name) {
  state.settingsTab = name;
  document.querySelectorAll("#settings-dialog .settings-tab").forEach((tab) => {
    tab.classList.toggle("active", tab.dataset.tab === name);
  });
  document.querySelectorAll("[data-panel]").forEach((panel) => {
    panel.classList.toggle("hidden", panel.dataset.panel !== name);
  });
}

let preferencesTimer = null;
let preferencesPatch = {};

/// Guarda preferencias agrupando cambios seguidos: evita escribir
/// `config.json` decenas de veces al mover un control.
function savePreferences(patch) {
  preferencesPatch = { ...preferencesPatch, ...patch };
  clearTimeout(preferencesTimer);
  preferencesTimer = setTimeout(flushPreferences, 250);
}

async function flushPreferences() {
  const patch = preferencesPatch;
  preferencesPatch = {};
  if (!Object.keys(patch).length) return;
  try {
    state.config = await api("/config/preferences", {
      method: "PUT",
      body: JSON.stringify(patch),
    });
    applyAppearance(state.config);
    applyBackground(state.config);
    applySections();
    applySeekStyle();
  } catch (error) {
    applySections();
    showError(error);
  }
}

/* ---------- Volumen ---------- */

let volumeTimer = null;
function pushVolume(value) {
  clearTimeout(volumeTimer);
  volumeTimer = setTimeout(async () => {
    try {
      const player = await api("/player/volume", {
        method: "POST",
        body: JSON.stringify({ volume: value }),
      });
      renderPlayer(player);
    } catch (error) {
      showError(error);
    }
  }, 120);
}

function toggleMute() {
  const current = state.player?.volume ?? 0.8;
  if (current > 0) {
    state.muteMemory = current;
    $("#volume").value = 0;
    updateVolumeUi(0);
    pushVolume(0);
  } else {
    const restored = state.muteMemory || 0.8;
    $("#volume").value = Math.round(restored * 100);
    updateVolumeUi($("#volume").value);
    pushVolume(restored);
  }
}

/// Sincroniza el relleno de acento y la etiqueta del volumen vertical.
function updateVolumeUi(value) {
  const percent = Math.max(0, Math.min(100, Number(value) || 0));
  $("#volume").style.setProperty("--progress", `${percent}%`);
  $("#volume-label").textContent = `${Math.round(percent)}%`;
}

let volumeClassTimer = null;

/// Sube o baja el volumen animando el deslizador.
function animateVolume(target) {
  const volume = $("#volume");
  if (!volume) return;
  const from = Number(volume.value);
  const to = Math.min(100, Math.max(0, target));
  if (Math.abs(to - from) < 0.01) return;
  const started = performance.now();
  const box = $(".volume-vertical");
  const tick = (now) => {
    const t = Math.min(1, (now - started) / 120);
    const eased = 1 - (1 - t) * (1 - t);
    volume.value = from + (to - from) * eased;
    updateVolumeUi(volume.value);
    box.classList.add("changing");
    clearTimeout(volumeClassTimer);
    if (t < 1) {
      requestAnimationFrame(tick);
    } else {
      volumeClassTimer = setTimeout(() => box.classList.remove("changing"), 450);
      pushVolume(to / 100);
    }
  };
  requestAnimationFrame(tick);
}

/* ---------- Ecualizador ---------- */

let eqSaveTimer = null;

function setupEqualizer() {
  state.equalizer = state.config?.equalizer || {
    enabled: false,
    gains: [0, 0, 0, 0, 0],
  };
  const bands = $("#eq-bands");
  bands.replaceChildren();
  state.equalizer.gains.forEach((gain, index) => {
    const band = el("div", "eq-band");
    const value = el("span", "eq-value", `${Math.round(gain)} dB`);
    const wrap = el("div", "eq-slider-wrap");
    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = "-12";
    slider.max = "12";
    slider.step = "1";
    slider.value = gain;
    slider.setAttribute("aria-label", `Ganancia ${EQ_BANDS[index]}`);
    slider.addEventListener("input", () => {
      state.equalizer.gains[index] = Number(slider.value);
      value.textContent = `${slider.value} dB`;
      updateEqCurve();
      markEqPreset();
      scheduleEqSave();
    });
    wrap.append(slider);
    band.append(value, wrap, el("span", "eq-freq", EQ_BANDS[index]));
    bands.append(band);
  });

  const presets = $("#eq-presets");
  state.eqPresets = state.config?.eq_presets || [];
  renderEqPresets();

  $("#eq-enabled").checked = Boolean(state.equalizer.enabled);
  bands.classList.toggle("disabled", !state.equalizer.enabled);
  updateEqCurve();
  if (state.equalizer.panel_open) toggleEqPanel(true);
}

/// Dibuja la curva de respuesta del ecualizador.
function updateEqCurve() {
  const line = $("#eq-curve-line");
  if (!line || !state.equalizer) return;
  const points = state.equalizer.gains.map((gain, index) => {
    const value = Math.max(-12, Math.min(12, gain));
    const x = 20 + index * 40;
    const y = 25 - (value / 12) * 20;
    return `${x},${y.toFixed(1)}`;
  });
  line.setAttribute("points", points.join(" "));
}

/// Presets predefinidos en un desplegable y hasta 2 propios como botones.
function renderEqPresets() {
  const select = $("#eq-preset-select");
  if (select) {
    select.replaceChildren(new Option("Preset…", ""));
    for (const name of Object.keys(EQ_PRESETS)) {
      select.append(new Option(name, name));
    }
  }
  const container = $("#eq-presets");
  if (container) {
    container.replaceChildren();
    for (const preset of state.eqPresets.slice(0, 2)) {
      container.append(customPresetButton(preset));
    }
  }
  markEqPreset();
}

function customPresetButton(preset) {
  const button = el("button", "eq-preset custom", preset.name);
  button.type = "button";
  button.title = preset.name;
  button.dataset.gains = preset.gains.join(",");
  button.addEventListener("click", () => applyEqPreset(preset.gains));
  const remove = el("span", "eq-preset-remove", "×");
  remove.title = "Eliminar preset";
  remove.addEventListener("click", (event) => {
    event.stopPropagation();
    removeEqPreset(preset.name);
  });
  button.append(remove);
  return button;
}

function applyEqPreset(gains) {
  if (!Array.isArray(gains) || gains.length !== 5) return;
  state.equalizer.gains = gains.map(Number);
  if (!state.equalizer.enabled) {
    state.equalizer.enabled = true;
    $("#eq-enabled").checked = true;
    $("#eq-bands").classList.remove("disabled");
  }
  document.querySelectorAll(".eq-band").forEach((band, index) => {
    band.querySelector("input").value = gains[index];
    band.querySelector(".eq-value").textContent = `${gains[index]} dB`;
  });
  updateEqCurve();
  markEqPreset();
  scheduleEqSave();
}

function markEqPreset() {
  const gains = state.equalizer.gains.map((gain) => Math.round(gain));
  const match = Object.entries(EQ_PRESETS).find(([, preset]) =>
    preset.every((value, index) => value === gains[index]),
  );
  const select = $("#eq-preset-select");
  if (select) select.value = match ? match[0] : "";
  document.querySelectorAll("#eq-presets .eq-preset").forEach((button) => {
    const preset = (button.dataset.gains || "").split(",").map(Number);
    button.classList.toggle(
      "active",
      preset.length === 5 &&
        preset.every((value, index) => value === gains[index]),
    );
  });
}

/// Guarda la curva actual con un nombre (reemplaza si ya existe).
function saveEqPreset() {
  const input = $("#eq-preset-name");
  const name = input.value.trim() || `Preset ${state.eqPresets.length + 1}`;
  const gains = state.equalizer.gains.map((gain) => Math.round(gain));
  const existing = state.eqPresets.findIndex(
    (preset) => preset.name.toLowerCase() === name.toLowerCase(),
  );
  if (existing === -1 && state.eqPresets.length >= 2) {
    toast("Solo caben 2 presets propios: elimina uno para guardar otro.", true);
    return;
  }
  if (existing >= 0) state.eqPresets.splice(existing, 1);
  state.eqPresets.push({ name, gains });
  input.value = "";
  savePreferences({ eq_presets: state.eqPresets });
  renderEqPresets();
}

function removeEqPreset(name) {
  state.eqPresets = state.eqPresets.filter((preset) => preset.name !== name);
  savePreferences({ eq_presets: state.eqPresets });
  renderEqPresets();
}

function scheduleEqSave() {
  clearTimeout(eqSaveTimer);
  eqSaveTimer = setTimeout(() => {
    savePreferences({ equalizer: state.equalizer });
  }, 250);
}

function toggleEqPanel(force) {
  const panel = $("#eq-panel");
  const open = force ?? !panel.classList.contains("open");
  panel.classList.toggle("open", open);
  panel.setAttribute("aria-hidden", String(!open));
  $("#eq-btn").setAttribute("aria-expanded", String(open));
  $("#eq-btn").classList.toggle("active", open);
  // Se recuerda si el panel quedó abierto o cerrado.
  if (state.equalizer && state.equalizer.panel_open !== open) {
    state.equalizer.panel_open = open;
    scheduleEqSave();
  }
}

/// Mismo comportamiento para el panel de volumen; su estado se guarda en
/// `config.json` (`volume_open`).
function toggleVolumePanel(force) {
  const panel = $("#volume-panel");
  const open = force ?? !panel.classList.contains("open");
  panel.classList.toggle("open", open);
  panel.setAttribute("aria-hidden", String(!open));
  $("#volume-btn").setAttribute("aria-expanded", String(open));
  if (state.config && state.config.volume_open !== open) {
    state.config = { ...state.config, volume_open: open };
    savePreferences({ volume_open: open });
  }
}

/* ---------- Editor de audio ---------- */

const editorState = {
  info: null,
  peaks: [],
  zoom: 1,
  offset: 0,
  selection: null,
  dragging: null,
  playheadMs: 0,
  playing: false,
  resumeAfter: false,
  preview: null,
  previewFrame: null,
};

async function openEditor(track) {
  try {
    const info = await api("/editor/open", {
      method: "POST",
      body: JSON.stringify({ path: track.path }),
    });
    editorState.info = info;
    editorState.zoom = 1;
    editorState.offset = 0;
    editorState.selection = null;
    editorState.playheadMs = 0;
    editorState.playing = false;
    document.body.classList.add("editor-mode");
    $("#editor").classList.remove("hidden");
    hideEditorProgress();
    $("#editor-title").textContent = info.title;
    $("#editor-subtitle").textContent = info.path;
    await loadEditorPeaks();
    renderEditor();
    // Pausa la cola para no mezclar con la previsualización del editor.
    editorState.resumeAfter = Boolean(state.player?.playing);
    api("/player/control", {
      method: "POST",
      body: JSON.stringify({ action: "pause" }),
    }).catch(() => {});
  } catch (error) {
    showError(error);
  }
}

async function closeEditor() {
  stopEditorPreview(true);
  const info = editorState.info;
  if (info) {
    await api(`/editor/${info.id}/cancel`, { method: "POST" }).catch(() => {});
  }
  editorState.info = null;
  editorState.peaks = [];
  editorState.selection = null;
  document.body.classList.remove("editor-mode");
  $("#editor").classList.add("hidden");
  // La cola puede haber cambiado (duración editada): se refresca.
  api("/player/state")
    .then((player) => renderPlayer(player))
    .catch(() => {});
  if (editorState.resumeAfter) {
    editorState.resumeAfter = false;
    control("play").catch(() => {});
  }
}

async function loadEditorPeaks() {
  const info = editorState.info;
  if (!info) return;
  const data = await api(`/editor/${info.id}/peaks?length=4000`);
  editorState.peaks = data.peaks || [];
}

/// Tramo visible del editor en fracción 0..1 de la pista.
function editorViewRange() {
  const visible = 1 / editorState.zoom;
  const start = editorState.offset * (1 - visible);
  return { start, end: start + visible };
}

function editorRatioToMs(ratio) {
  const { start, end } = editorViewRange();
  return (start + ratio * (end - start)) * (editorState.info?.duration_ms || 0);
}

function editorMsToViewRatio(ms) {
  const { start, end } = editorViewRange();
  const duration = editorState.info?.duration_ms || 0;
  if (!duration || end <= start) return 0;
  return (ms / duration - start) / (end - start);
}

function editorVisiblePeaks() {
  const total = editorState.peaks.length;
  if (!total) return [];
  const count = Math.max(16, Math.round(total / editorState.zoom));
  const start = Math.round(editorState.offset * (total - count));
  return editorState.peaks.slice(start, start + count);
}

function renderEditor() {
  drawEditorWaveform();
  drawEditorRuler();
  updateEditorSelection();
  updateEditorPlayhead();
  const info = editorState.info;
  $("#editor-undo").disabled = !info?.can_undo;
  $("#editor-redo").disabled = !info?.can_redo;
  $("#editor-zoom-label").textContent = `${Math.round(editorState.zoom * 100)}%`;
  const selection = editorState.selection;
  $("#editor-selection-label").textContent = selection
    ? `${formatPreciseTime(Math.min(selection.startMs, selection.endMs))} – ${formatPreciseTime(
        Math.max(selection.startMs, selection.endMs),
      )} (${formatPreciseTime(Math.abs(selection.endMs - selection.startMs))})`
    : "Sin selección";
  $("#editor-time").textContent = formatTime(editorState.playheadMs);
  setIcon($("#editor-play"), editorState.playing ? "pause" : "play");
  const scrollbar = $("#editor-scroll");
  if (scrollbar) {
    scrollbar.classList.toggle("hidden", editorState.zoom <= 1);
    scrollbar.value = Math.round(editorState.offset * 1000);
  }
}

function updateEditorPlayhead() {
  const node = $("#editor-playhead");
  if (!node) return;
  const ratio = editorMsToViewRatio(editorState.playheadMs);
  node.style.left = `${Math.max(0, Math.min(1, ratio)) * 100}%`;
  node.classList.toggle("hidden", !editorState.info);
}

/// Zoom de la onda con desplazamiento estable.
function zoomEditor(factor) {
  editorState.zoom = Math.min(40, Math.max(1, editorState.zoom * factor));
  if (editorState.zoom === 1) editorState.offset = 0;
  renderEditor();
}

function drawEditorWaveform() {
  const canvas = $("#editor-canvas");
  if (!canvas) return;
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  if (!width || !height) return;
  const ratio = window.devicePixelRatio || 1;
  canvas.width = Math.round(width * ratio);
  canvas.height = Math.round(height * ratio);
  const context = canvas.getContext("2d");
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.clearRect(0, 0, width, height);

  const peaks = editorVisiblePeaks();
  if (!peaks.length) return;
  const accent =
    getComputedStyle(document.documentElement)
      .getPropertyValue("--accent")
      .trim() || "#ff8a3d";
  const bars = Math.min(peaks.length, Math.max(20, Math.floor(width / 2)));
  const step = width / bars;
  const middle = height / 2;
  context.fillStyle = accent;
  for (let index = 0; index < bars; index += 1) {
    const peak = peaks[Math.floor((index * peaks.length) / bars)] / 255;
    const barHeight = Math.max(1, peak * (height - 8));
    context.fillRect(
      index * step,
      middle - barHeight / 2,
      Math.max(1, step - 1),
      barHeight,
    );
  }
}

function drawEditorRuler() {
  const ruler = $("#editor-ruler");
  if (!ruler || !editorState.info) return;
  const { start, end } = editorViewRange();
  const duration = editorState.info.duration_ms;
  ruler.replaceChildren();
  for (let index = 0; index <= 4; index += 1) {
    const ratio = index / 4;
    ruler.append(
      el("span", "", formatTime((start + ratio * (end - start)) * duration)),
    );
  }
}

function updateEditorSelection() {
  const node = $("#editor-selection");
  if (!node) return;
  const selection = editorState.selection;
  if (!selection) {
    node.classList.add("hidden");
    return;
  }
  const start = editorMsToViewRatio(
    Math.min(selection.startMs, selection.endMs),
  );
  const end = editorMsToViewRatio(Math.max(selection.startMs, selection.endMs));
  node.style.left = `${Math.max(0, start) * 100}%`;
  node.style.width = `${Math.max(
    0,
    Math.min(1, end) - Math.max(0, start),
  ) * 100}%`;
  node.classList.remove("hidden");
}

function bindEditorWave() {
  const wrap = $("#editor-wave-wrap");
  if (!wrap) return;
  const ratioOf = (event) => {
    const rect = wrap.getBoundingClientRect();
    return Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
  };
  wrap.addEventListener("pointerdown", (event) => {
    event.preventDefault();
    wrap.setPointerCapture(event.pointerId);
    const ms = editorRatioToMs(ratioOf(event));
    editorState.dragging = { anchor: ms, startX: event.clientX, moved: false };
    editorState.selection = { startMs: ms, endMs: ms };
    renderEditor();
  });
  wrap.addEventListener("pointermove", (event) => {
    const dragging = editorState.dragging;
    if (!dragging) return;
    if (Math.abs(event.clientX - dragging.startX) > 4) dragging.moved = true;
    const ms = editorRatioToMs(ratioOf(event));
    editorState.selection = { startMs: dragging.anchor, endMs: ms };
    renderEditor();
  });
  const finish = (event) => {
    const dragging = editorState.dragging;
    if (!dragging) return;
    editorState.dragging = null;
    const selection = editorState.selection;
    const length = selection
      ? Math.abs(selection.endMs - selection.startMs)
      : 0;
    // Si el arrastre fue apreciable queda selección; si no, es un clic.
    if (length < 50) {
      const ms = editorRatioToMs(ratioOf(event));
      editorState.selection = null;
      editorState.playheadMs = ms;
      if (editorState.playing) {
        startEditorPreview(ms, editorState.info?.duration_ms || 0);
      }
    }
    renderEditor();
  };
  wrap.addEventListener("pointerup", finish);
  wrap.addEventListener("pointercancel", finish);
  wrap.addEventListener(
    "wheel",
    (event) => {
      if (event.ctrlKey) {
        // Ctrl + rueda: zoom de la onda.
        event.preventDefault();
        zoomEditor(event.deltaY < 0 ? 1.2 : 1 / 1.2);
        return;
      }
      if (editorState.zoom <= 1) return;
      event.preventDefault();
      editorState.offset = Math.min(
        1,
        Math.max(0, editorState.offset + event.deltaY / 600),
      );
      renderEditor();
    },
    { passive: false },
  );
}

/// Barra de desplazamiento horizontal de la onda ampliada.
function bindEditorScroll() {
  $("#editor-scroll").addEventListener("input", (event) => {
    editorState.offset = Number(event.target.value) / 1000;
    renderEditor();
  });
}

/// Rango sobre el que actúan las herramientas: selección o pista entera.
function editorRange() {
  const selection = editorState.selection;
  if (selection) {
    return {
      start: Math.round(Math.min(selection.startMs, selection.endMs)),
      end: Math.round(Math.max(selection.startMs, selection.endMs)),
    };
  }
  return { start: 0, end: editorState.info?.duration_ms || 0 };
}

async function applyEditorOperation(name) {
  const info = editorState.info;
  if (!info) return;
  if (name === "crop" && !editorState.selection) {
    toast("Selecciona un tramo para recortar.", true);
    return;
  }
  stopEditorPreview();
  const range = editorRange();
  // El backend espera nombres con guion bajo (`fade_out`).
  const op = name.replace("-", "_");
  const operation = { op, start_ms: range.start, end_ms: range.end };
  if (op === "gain") operation.db = 3;
  try {
    editorState.info = await api(`/editor/${info.id}/apply`, {
      method: "POST",
      body: JSON.stringify({ operation }),
    });
    editorState.selection = null;
    editorState.playheadMs = Math.min(
      editorState.playheadMs,
      editorState.info.duration_ms,
    );
    $("#editor-subtitle").textContent = `${editorState.info.path} · ${formatTime(
      editorState.info.duration_ms,
    )}`;
    await loadEditorPeaks();
    renderEditor();
  } catch (error) {
    showError(error);
  }
}

async function editorUndoOrRedo(action) {
  const info = editorState.info;
  if (!info) return;
  try {
    editorState.info = await api(`/editor/${info.id}/${action}`, {
      method: "POST",
    });
    await loadEditorPeaks();
    renderEditor();
  } catch (error) {
    showError(error);
  }
}

function startEditorPreview(startMs, endMs) {
  const info = editorState.info;
  if (!info || endMs <= startMs) return;
  if (editorState.previewFrame) cancelAnimationFrame(editorState.previewFrame);
  editorState.preview = null;
  editorState.previewFrame = null;

  api(`/editor/${info.id}/preview`, {
    method: "POST",
    body: JSON.stringify({
      start_ms: Math.round(startMs),
      end_ms: Math.round(endMs),
    }),
  }).catch(showError);

  editorState.playing = true;
  editorState.playheadMs = startMs;
  editorState.preview = { startedAt: performance.now(), startMs, endMs };
  setIcon($("#editor-play"), "pause");
  const tick = () => {
    const preview = editorState.preview;
    if (!preview) return;
    const elapsed = performance.now() - preview.startedAt;
    const length = Math.max(1, preview.endMs - preview.startMs);
    const ratio = Math.min(1, elapsed / length);
    editorState.playheadMs = preview.startMs + ratio * length;
    updateEditorPlayhead();
    $("#editor-time").textContent = formatTime(editorState.playheadMs);
    if (ratio >= 1) {
      stopEditorPreview();
      return;
    }
    editorState.previewFrame = requestAnimationFrame(tick);
  };
  editorState.previewFrame = requestAnimationFrame(tick);
}

function stopEditorPreview(hidePlayhead = false) {
  const info = editorState.info;
  if (info) {
    api(`/editor/${info.id}/stop`, { method: "POST" }).catch(() => {});
  }
  if (editorState.previewFrame) cancelAnimationFrame(editorState.previewFrame);
  editorState.preview = null;
  editorState.previewFrame = null;
  editorState.playing = false;
  setIcon($("#editor-play"), "play");
  if (hidePlayhead) $("#editor-playhead")?.classList.add("hidden");
}

function toggleEditorPreview() {
  if (editorState.playing) {
    stopEditorPreview();
    return;
  }
  const range = editorState.selection
    ? editorRange()
    : {
        start: Math.round(editorState.playheadMs),
        end: editorState.info?.duration_ms || 0,
      };
  startEditorPreview(range.start, range.end);
}

/// Lleva el cabezal a una posición; si está reproduciendo, sigue desde ahí.
function seekEditorPlayhead(ms) {
  const duration = editorState.info?.duration_ms || 0;
  editorState.playheadMs = Math.max(0, Math.min(ms, duration));
  if (editorState.playing) {
    startEditorPreview(editorState.playheadMs, duration);
  } else {
    renderEditor();
  }
}

/// Herramientas con tecla propia dentro del editor.
const EDITOR_TOOL_KEYS = {
  KeyC: "crop",
  KeyD: "delete",
  KeyS: "silence",
  KeyI: "fade-in",
  KeyO: "fade-out",
  KeyG: "gain",
  KeyN: "normalize",
  KeyV: "reverse",
};

/// Atajos del editor (sustituyen a los del reproductor mientras está abierto).
function handleEditorKey(event) {
  if (event.ctrlKey || event.metaKey) {
    const key = event.key.toLowerCase();
    if (key === "z") {
      event.preventDefault();
      editorUndoOrRedo(event.shiftKey ? "redo" : "undo");
      return true;
    }
    if (key === "y") {
      event.preventDefault();
      editorUndoOrRedo("redo");
      return true;
    }
    if (key === "s") {
      event.preventDefault();
      saveEditor(true);
      return true;
    }
    return false;
  }
  if (event.code === "Space") {
    event.preventDefault();
    toggleEditorPreview();
    return true;
  }
  if (event.code === "Equal" || event.code === "NumpadAdd") {
    event.preventDefault();
    zoomEditor(1.25);
    return true;
  }
  if (event.code === "Minus" || event.code === "NumpadSubtract") {
    event.preventDefault();
    zoomEditor(1 / 1.25);
    return true;
  }
  if (editorState.zoom > 1) {
    if (event.code === "Home") {
      event.preventDefault();
      editorState.offset = 0;
      renderEditor();
      return true;
    }
    if (event.code === "End") {
      event.preventDefault();
      editorState.offset = 1;
      renderEditor();
      return true;
    }
    if (event.code === "PageUp") {
      event.preventDefault();
      editorState.offset = Math.max(0, editorState.offset - 0.25);
      renderEditor();
      return true;
    }
    if (event.code === "PageDown") {
      event.preventDefault();
      editorState.offset = Math.min(1, editorState.offset + 0.25);
      renderEditor();
      return true;
    }
  }
  if (EDITOR_TOOL_KEYS[event.code]) {
    event.preventDefault();
    applyEditorOperation(EDITOR_TOOL_KEYS[event.code]);
    return true;
  }
  return false;
}

async function saveEditor(replace) {
  const info = editorState.info;
  if (!info) return;
  try {
    let destination = null;
    if (!replace) {
      destination = await api(`/editor/${info.id}/save-as/pick`, {
        method: "POST",
      });
      if (destination?.cancelled) return;
    }
    showEditorProgress("Guardando…", false);
    if (replace) {
      await api(`/editor/${info.id}/save`, {
        method: "POST",
        body: JSON.stringify({ mode: "replace" }),
      });
    } else {
      await api(`/editor/${info.id}/save`, {
        method: "POST",
        body: JSON.stringify({
          mode: "save_as",
          path: destination.path,
          format: destination.format,
        }),
      });
    }
    showEditorProgress("Guardado exitoso", true);
    setTimeout(() => {
      closeEditor();
    }, 900);
  } catch (error) {
    hideEditorProgress();
    showError(error);
  }
}

function showEditorProgress(text, done) {
  const progress = $("#editor-progress");
  progress.classList.remove("hidden");
  progress.classList.toggle("done", done);
  $("#editor-progress-text").textContent = text;
  $("#editor-save").disabled = !done;
  $("#editor-save-as").disabled = !done;
}

function hideEditorProgress() {
  const progress = $("#editor-progress");
  if (!progress) return;
  progress.classList.add("hidden");
  progress.classList.remove("done");
  $("#editor-save").disabled = false;
  $("#editor-save-as").disabled = false;
}

/* ---------- Eventos ---------- */

function bindEvents() {
  $("#settings-btn").addEventListener("click", openSettings);
  $("#refresh-btn").addEventListener("click", rescan);
  $("#welcome-pick").addEventListener("click", pickRoot);
  $("#welcome-save").addEventListener("click", () =>
    setRoot($("#welcome-path").value),
  );
  $("#welcome-path").addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      setRoot($("#welcome-path").value);
    }
  });
  $("#settings-add-root").addEventListener("click", addRoot);
  $("#settings-rescan").addEventListener("click", rescan);
  $("#settings-x").addEventListener("click", () =>
    $("#settings-dialog").close(),
  );
  $("#shortcuts-btn").addEventListener("click", openShortcuts);
  document.querySelectorAll("[data-shortcuts-tab]").forEach((tab) => {
    tab.addEventListener("click", () => switchShortcutsTab(tab.dataset.shortcutsTab));
  });
  $("#palette-btn").addEventListener("click", openPalette);
  $("#shortcuts-x").addEventListener("click", () =>
    $("#shortcuts-dialog").close(),
  );
  $("#settings-theme").addEventListener("change", (event) => {
    const theme = event.target.value;
    state.config = { ...(state.config || {}), theme };
    applyAppearance(state.config);
    const background = state.config.background_theme || "system";
    const group =
      resolvedTheme(state.config) === "light"
        ? LIGHT_BACKGROUNDS
        : DARK_BACKGROUNDS;
    const valid = background === "system" || group.includes(background);
    if (!valid) {
      // El fondo anterior no existe en la otra gama: se usa el del sistema.
      state.config = { ...state.config, background_theme: "system" };
      applyBackground(state.config);
      savePreferences({ theme, background_theme: "system" });
    } else {
      applyBackground(state.config);
      savePreferences({ theme });
    }
  });
  $("#settings-accent").addEventListener("change", (event) =>
    savePreferences({ accent: event.target.value }),
  );
  $("#settings-background").addEventListener("change", (event) => {
    state.config = {
      ...(state.config || {}),
      background_theme: event.target.value,
    };
    applyBackground(state.config);
    savePreferences({ background_theme: event.target.value });
  });
  $("#settings-seek-style").addEventListener("change", (event) =>
    savePreferences({ seek_style: event.target.value }),
  );
  $("#settings-browse-mode").addEventListener("change", (event) => {
    savePreferences({ browse_mode: event.target.value });
    setBrowseMode(event.target.value);
  });
  $("#settings-genre-shape").addEventListener("change", (event) => {
    state.config = { ...(state.config || {}), genre_shape: event.target.value };
    applyGenreShape();
    savePreferences({ genre_shape: event.target.value });
  });
  $("#settings-artist-view").addEventListener("change", (event) => {
    state.artistView = event.target.value;
    applyArtistView();
    savePreferences({ artist_view: event.target.value });
  });
  $("#settings-compact").addEventListener("change", (event) => {
    state.playerCompact = event.target.checked;
    applyCompact();
    savePreferences({ player_compact: state.playerCompact });
  });
  $("#settings-time-remaining").addEventListener("change", (event) => {
    state.timeRemaining = event.target.checked;
    savePreferences({ time_remaining: state.timeRemaining });
    $("#current-time").textContent = formatPosition(
      state.player?.position_ms || 0,
      effectiveDuration(),
    );
  });
  $("#settings-lyrics-size").addEventListener("input", (event) => {
    state.config = {
      ...(state.config || {}),
      lyrics_font_size: Number(event.target.value),
    };
    applyLyricsSize();
  });
  $("#settings-lyrics-size").addEventListener("change", (event) =>
    savePreferences({ lyrics_font_size: Number(event.target.value) }),
  );
  $("#settings-lyrics-align").addEventListener("change", (event) => {
    state.config = { ...(state.config || {}), lyrics_align: event.target.value };
    applyLyricsAlign();
    savePreferences({ lyrics_align: event.target.value });
  });
  $("#settings-lyrics-glow").addEventListener("change", (event) => {
    state.config = { ...(state.config || {}), lyrics_glow: event.target.checked };
    applyLyricsGlow();
    savePreferences({ lyrics_glow: event.target.checked });
  });
  $("#settings-remember").addEventListener("change", (event) =>
    savePreferences({ remember_session: event.target.checked }),
  );
  $("#settings-integration").addEventListener("change", async (event) => {
    const enabled = event.target.checked;
    try {
      const status = await api("/system/integration", {
        method: enabled ? "POST" : "DELETE",
      });
      state.integrated = Boolean(status.integrated);
      toast(
        enabled ? "Integración añadida al sistema." : "Integración eliminada.",
      );
    } catch (error) {
      event.target.checked = !enabled;
      showError(error);
    }
  });
  $("#settings-crossfade").addEventListener("change", (event) =>
    savePreferences({ crossfade_ms: Number(event.target.value) }),
  );

  $("#lyrics-smaller").addEventListener("click", () => changeLyricsSize(-1));
  $("#lyrics-bigger").addEventListener("click", () => changeLyricsSize(1));
  $("#lyrics-align").addEventListener("click", cycleLyricsAlign);
  $("#lyrics-glow").addEventListener("click", toggleLyricsGlow);

  $("#compact-btn").addEventListener("click", toggleCompact);
  $("#mini-btn").addEventListener("click", () => toggleMini());
  $("#mini-restore").addEventListener("click", () => toggleMini(false));

  $("#current-time").addEventListener("click", () => {
    state.timeRemaining = !state.timeRemaining;
    $("#current-time").title = state.timeRemaining
      ? "Mostrar tiempo transcurrido"
      : "Mostrar tiempo restante";
    const position = state.player?.position_ms || 0;
    $("#current-time").textContent = formatPosition(
      position,
      effectiveDuration(),
    );
    savePreferences({ time_remaining: state.timeRemaining });
  });

  $("#artist-search").addEventListener("input", (event) => {
    state.artistFilter = event.target.value;
    renderBrowse();
  });

  $("#browse-mode-btn").addEventListener("click", (event) => {
    event.stopPropagation();
    const rect = $("#browse-mode-btn").getBoundingClientRect();
    openContextMenu(
      rect.left,
      rect.bottom + 4,
      Object.keys(BROWSE_LABELS).map((key) => ({
        label: BROWSE_LABELS[key],
        icon: BROWSE_ICONS[key],
        checked: state.browseMode === key,
        action: () => {
          setBrowseMode(key);
          savePreferences({ browse_mode: key });
        },
      })),
    );
    $("#browse-mode-btn").setAttribute("aria-expanded", "true");
  });

  for (const [id, view] of [
    ["#view-grid", "grid"],
    ["#view-list", "list"],
  ]) {
    $(id).addEventListener("click", () => {
      state.artistView = view;
      applyArtistView();
      savePreferences({ artist_view: view });
    });
  }
  $("#settings-volume").addEventListener("input", (event) => {
    $("#volume").value = event.target.value;
    updateVolumeUi(event.target.value);
    pushVolume(Number(event.target.value) / 100);
  });

  document.querySelectorAll("[data-section]").forEach((checkbox) => {
    checkbox.addEventListener("change", () => {
      const sections = { ...(state.config?.sections || {}) };
      sections[checkbox.dataset.section] = checkbox.checked;
      savePreferences({ sections });
    });
  });

  document.querySelectorAll("[data-close-section]").forEach((button) => {
    button.addEventListener("click", () =>
      hideSectionAnimated(button.dataset.closeSection),
    );
  });

  document.querySelectorAll("#settings-dialog .settings-tab").forEach((tab) => {
    tab.addEventListener("click", () => switchSettingsTab(tab.dataset.tab));
  });

  $("#scan-close").addEventListener("click", () =>
    $("#scan-notice").classList.add("hidden"),
  );

  $("#eq-btn").addEventListener("click", () => toggleEqPanel());
  $("#eq-close").addEventListener("click", () => toggleEqPanel(false));
  $("#eq-enabled").addEventListener("change", (event) => {
    state.equalizer.enabled = event.target.checked;
    $("#eq-bands").classList.toggle("disabled", !state.equalizer.enabled);
    scheduleEqSave();
  });
  $("#eq-preset-save").addEventListener("click", saveEqPreset);
  $("#eq-preset-select").addEventListener("change", (event) => {
    const preset = EQ_PRESETS[event.target.value];
    if (preset) applyEqPreset(preset);
  });
  $("#eq-preset-name").addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      saveEqPreset();
    }
  });

  $("#genre-icon-pick").addEventListener("click", pickGenreIcon);
  $("#genre-icon-remove").addEventListener("click", removeGenreIcon);
  $("#track-info-cover-pick").addEventListener("click", pickTrackCover);
  $("#track-info-cover-remove").addEventListener("click", removeTrackCover);
  $("#genre-icon-apply").addEventListener("click", () => {
    if (!state.genreToEdit || !state.genreDraft) return;
    setGenreBuiltinIcon(
      state.genreToEdit,
      state.genreDraft.icon,
      state.genreDraft.color,
      state.genreDraft.background || "",
    );
  });
  document.querySelectorAll("[data-close]").forEach((button) => {
    button.addEventListener("click", () => button.closest("dialog")?.close());
  });

  $("#track-info-edit").addEventListener("click", () => {
    state.infoEditing = true;
    renderInfoTags();
    renderInfoLyrics();
  });
  $("#track-info-save").addEventListener("click", saveTrackInfo);
  $("#track-info-cancel").addEventListener("click", () => {
    state.infoEditing = false;
    renderInfoTags();
    renderInfoLyrics();
  });
  $("#track-info-close").addEventListener("click", () =>
    $("#track-info-dialog").close(),
  );

  // Editor de audio
  $("#editor-close").addEventListener("click", () => closeEditor());
  $("#editor-undo").addEventListener("click", () => editorUndoOrRedo("undo"));
  $("#editor-redo").addEventListener("click", () => editorUndoOrRedo("redo"));
  document.querySelectorAll("[data-edit]").forEach((button) => {
    button.addEventListener("click", () =>
      applyEditorOperation(button.dataset.edit),
    );
  });
  $("#editor-zoom-in").addEventListener("click", () => zoomEditor(1.25));
  $("#editor-zoom-out").addEventListener("click", () => zoomEditor(1 / 1.25));
  $("#editor-select-all").addEventListener("click", () => {
    if (!editorState.info) return;
    editorState.selection = { startMs: 0, endMs: editorState.info.duration_ms };
    renderEditor();
  });
  $("#editor-play").addEventListener("click", toggleEditorPreview);
  $("#editor-play-selection").addEventListener("click", () => {
    const range = editorRange();
    startEditorPreview(range.start, range.end);
  });
  $("#editor-stop").addEventListener("click", stopEditorPreview);
  $("#editor-to-start").addEventListener("click", () => seekEditorPlayhead(0));
  $("#editor-to-end").addEventListener("click", () =>
    seekEditorPlayhead(editorState.info?.duration_ms || 0),
  );
  $("#editor-save").addEventListener("click", () => saveEditor(true));
  $("#editor-save-as").addEventListener("click", () => saveEditor(false));
  bindEditorWave();
  bindEditorScroll();

  $("#play-btn").addEventListener("click", () => control("toggle").catch(showError));
  $("#open-btn").addEventListener("click", openFiles);
  $("#prev-btn").addEventListener("click", () => control("prev").catch(showError));
  $("#next-btn").addEventListener("click", () => control("next").catch(showError));
  $("#shuffle-btn").addEventListener("click", () => control("shuffle").catch(showError));
  $("#repeat-btn").addEventListener("click", () => control("repeat").catch(showError));
  $("#mute-btn").addEventListener("click", toggleMute);
  $("#cover-wrap").addEventListener("click", openCoverPreview);
  $("#cover-wrap").addEventListener("contextmenu", (event) => {
    event.preventDefault();
    const track = state.player?.queue?.[state.player?.current];
    openContextMenu(event.clientX, event.clientY, [
      { label: "Ampliar carátula", icon: "search", action: openCoverPreview },
      {
        label: "Abrir en el explorador",
        icon: "folder",
        action: () => track && openFolderInSystem(track.path),
      },
      {
        label: "Copiar ruta de la canción",
        icon: "note",
        action: () => track && copyText(track.path),
      },
    ]);
  });
  $("#cover-preview-close").addEventListener("click", closeCoverPreview);
  $("#cover-preview").addEventListener("click", (event) => {
    if (event.target === $("#cover-preview")) closeCoverPreview();
  });

  const seek = $("#seek");
  seek.addEventListener("pointerdown", (event) => {
    if (!state.player?.queue?.length) return;
    event.preventDefault();
    seek.focus();
    seek.setPointerCapture(event.pointerId);
    state.seekDragging = true;
    const duration = effectiveDuration();
    const preview = (ratio) => {
      setWaveformRatio(ratio);
      $("#current-time").textContent = formatPosition(ratio * duration, duration);
    };
    preview(seekRatio(event));

    let lastSent = 0;
    const onMove = (moveEvent) => {
      const ratio = seekRatio(moveEvent);
      preview(ratio);
      // Arrastre en vivo: el audio sigue el dedo, con límite de frecuencia.
      const now = performance.now();
      if (now - lastSent > 150) {
        lastSent = now;
        scrubSeek(Math.round(ratio * duration));
      }
    };
    const onUp = (upEvent) => {
      seek.removeEventListener("pointermove", onMove);
      seek.removeEventListener("pointerup", onUp);
      seek.removeEventListener("pointercancel", onUp);
      state.seekDragging = false;
      seekTo(Math.round(seekRatio(upEvent) * effectiveDuration()));
    };
    seek.addEventListener("pointermove", onMove);
    seek.addEventListener("pointerup", onUp);
    seek.addEventListener("pointercancel", onUp);
  });
  seek.addEventListener("keydown", (event) => {
    if (event.key === "ArrowLeft" || event.key === "ArrowDown") {
      event.preventDefault();
      event.stopPropagation();
      seekRelative(-5000);
    } else if (event.key === "ArrowRight" || event.key === "ArrowUp") {
      event.preventDefault();
      event.stopPropagation();
      seekRelative(5000);
    }
  });

  // Tiempo bajo el cursor sobre la forma de onda.
  seek.addEventListener("pointermove", (event) => {
    const tooltip = $("#seek-tooltip");
    if (!tooltip) return;
    const row = $(".progress-row").getBoundingClientRect();
    tooltip.textContent = formatTime(seekRatio(event) * effectiveDuration());
    tooltip.style.left = `${event.clientX - row.left}px`;
    tooltip.classList.remove("hidden");
  });
  seek.addEventListener("pointerleave", () =>
    $("#seek-tooltip")?.classList.add("hidden"),
  );

  // Rueda sobre la barra de progreso: adelanta o retrocede 5 s.
  $(".progress-row").addEventListener(
    "wheel",
    (event) => {
      event.preventDefault();
      nudgeSeek(event.deltaY < 0 ? 5000 : -5000);
    },
    { passive: false },
  );

  const line = $("#seek-line");
  line.addEventListener("input", () => {
    state.seekDragging = true;
    const duration = effectiveDuration();
    $("#current-time").textContent = formatPosition(
      (line.value / 1000) * duration,
      duration,
    );
    line.style.setProperty("--progress", `${line.value / 10}%`);
  });
  line.addEventListener("change", () => {
    state.seekDragging = false;
    seekTo(Math.round((line.value / 1000) * effectiveDuration()));
  });

  const volume = $("#volume");
  volume.addEventListener("input", () => {
    state.volumeDragging = true;
    $("#settings-volume").value = volume.value;
    updateVolumeUi(volume.value);
    const wrap = $(".volume-vertical");
    wrap.classList.add("changing");
    clearTimeout(volumeClassTimer);
    volumeClassTimer = setTimeout(() => wrap.classList.remove("changing"), 700);
  });
  volume.addEventListener("change", () => {
    state.volumeDragging = false;
    pushVolume(Number(volume.value) / 100);
  });

  // Rueda del ratón y foco en el rectángulo de volumen: sube/baja con la
  // rueda, y al hacer clic queda enfocado para usar ↑/↓.
  const volumeBox = $(".volume-vertical");
  volumeBox.addEventListener(
    "wheel",
    (event) => {
      event.preventDefault();
      animateVolume(Number(volume.value) + (event.deltaY < 0 ? 5 : -5));
    },
    { passive: false },
  );
  volumeBox.addEventListener("click", (event) => {
    const open = $("#volume-panel").classList.contains("open");
    if (open && event.target !== volume && !event.target.closest("button")) {
      volume.focus();
    }
  });

  $("#volume-btn").addEventListener("click", () => toggleVolumePanel());
  $("#volume-close").addEventListener("click", () => toggleVolumePanel(false));

  $("#queue-append").addEventListener("click", () => {
    if (state.pendingTracks) applyQueue(state.pendingTracks, "append").catch(showError);
  });
  $("#queue-replace").addEventListener("click", () => {
    if (state.pendingTracks) applyQueue(state.pendingTracks, "replace").catch(showError);
  });
  $("#queue-cancel").addEventListener("click", () => {
    state.pendingTracks = null;
    $("#queue-dialog").close();
  });

  // La bienvenida no se puede cerrar hasta elegir carpeta.
  $("#welcome-dialog").addEventListener("cancel", (event) => event.preventDefault());

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      if (state.mini) {
        toggleMini(false);
        return;
      }
      if (document.body.classList.contains("editor-mode")) {
        closeEditor();
        return;
      }
      closeCoverPreview();
      closeContextMenu();
      toggleEqPanel(false);
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
      event.preventDefault();
      $("#artist-search").focus();
      $("#artist-search").select();
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      openPalette();
      return;
    }
    if (
      event.key === "F1" ||
      (event.key === "?" &&
        !["INPUT", "TEXTAREA"].includes(event.target.tagName))
    ) {
      event.preventDefault();
      openShortcuts();
      return;
    }
    const tag = event.target.tagName;
    if (["INPUT", "SELECT", "TEXTAREA"].includes(tag)) return;
    if (document.querySelector("dialog[open]")) return;
    if (document.body.classList.contains("editor-mode")) {
      // Los atajos del editor sustituyen a los del reproductor.
      handleEditorKey(event);
      return;
    }
    if (event.code === "KeyJ") {
      navigateList(1);
      return;
    }
    if (event.code === "KeyK") {
      navigateList(-1);
      return;
    }
    if (event.code === "Enter") {
      const focused = document.querySelector(".list-focus");
      if (focused) {
        event.preventDefault();
        focused.click();
        return;
      }
    }
    const action = Object.keys(state.shortcuts).find(
      (name) => state.shortcuts[name] && state.shortcuts[name] === event.code,
    );
    if (action) {
      if (event.code === "Space" || event.code.startsWith("Arrow")) {
        event.preventDefault();
      }
      SHORTCUT_ACTIONS[action]?.();
    }
  });

  document.addEventListener("click", closeContextMenu);
  document.addEventListener("contextmenu", closeContextMenu, true);
  bindPanelMenus();
  bindQueueEvents();
  bindDropTargets();

  $("#palette-input").addEventListener("input", (event) => {
    renderPalette(event.target.value).catch(showError);
  });
  $("#palette-x").addEventListener("click", closePalette);
  $("#palette-input").addEventListener("keydown", (event) => {
    const results = state.paletteResults || [];
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!results.length) return;
      const delta = event.key === "ArrowDown" ? 1 : -1;
      state.paletteActive =
        (state.paletteActive + delta + results.length) % results.length;
      results.forEach((result, index) =>
        result.element.classList.toggle("active", index === state.paletteActive),
      );
      results[state.paletteActive].element.scrollIntoView({ block: "nearest" });
    } else if (event.key === "Enter") {
      event.preventDefault();
      const result = results[state.paletteActive];
      if (result) {
        closePalette();
        result.run();
      }
    }
  });

  $("#browse-sort").addEventListener("change", (event) => {
    state.sortMode = event.target.value;
    renderTracks();
  });

  // Doble clic en el mini reproductor para volver.
  $(".player").addEventListener("dblclick", (event) => {
    if (!state.mini) return;
    if (event.target.closest("button, input, .waveform, .time")) return;
    toggleMini(false);
  });

  // Al cambiar el tamaño de la ventana se recalcula el número de barras.
  let resizeTimer = null;
  window.addEventListener("resize", () => {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => {
      if (state.waveformBars.length) {
        renderWaveform(state.waveform?.peaks || []);
      }
    }, 200);
  });
}

function seekRelative(deltaMs) {
  const player = state.player;
  if (!player || player.current === null || player.current === undefined) return;
  nudgeSeek(deltaMs);
}

document.addEventListener("DOMContentLoaded", init);
