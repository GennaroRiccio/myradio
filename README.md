# 📻 MyRadio

A terminal UI (TUI) for listening to internet radio and local audio files.
Searches stations via [Radio Browser](https://radio-browser.info), plays them
with rodio (MP3, AAC, OGG/Vorbis, FLAC, WAV, Opus), and displays a real-time
signal meter and [five audio visualizers](#audio-visualizer). Also plays local
files (MP3, FLAC, OGG, WAV, M4A, AAC, Opus) with full metadata support.

It is fully usable with the keyboard **and the mouse** (click to focus/search or
to select and play a station, scroll wheel to navigate), ships with an animated
splash screen (ASCII-art logo + FM tuner) and renders station artwork with
half-blocks so it works in any terminal.

## Download

Pre-built binaries for Linux, Windows and macOS are available on the
[Releases](https://github.com/GennaroRiccio/myradio/releases) page. Download
the archive for your platform, extract it, and run the binary directly — no
Rust toolchain required.

## Build

- **Linux**: `pkg-config` + ALSA development headers (rodio's ALSA backend)
  ```sh
  # Debian/Ubuntu
  sudo apt install -y pkg-config libasound2-dev
  # Arch Linux (and derivatives)
  sudo pacman -S --needed pkgconf alsa-lib
  # Fedora
  sudo dnf install -y pkgconf-pkg-config alsa-lib-devel
  ```
- **Windows**: no system dependencies (WASAPI); TLS via rustls
- **macOS**: native build only (no system dependencies)

```sh
cargo build --release
```

On startup the app shows a splash screen with an ASCII-art `myradio` logo, the
version, and an animated FM tuner scanning stations. The splash is dismissed by
any key or after 10 seconds.

## Demo

<video src="demo/myradio_demo.mp4" controls width="640" height="480"></video>

### Screenshots

![Demo 1](images/demo1.png)
![Demo 2](images/demo2.png)
![Demo 3](images/demo3.png)

## Release builds for Linux, Windows and macOS

`scripts/build-release.sh` builds and copies the final binary into `dist/`:

```sh
scripts/build-release.sh          # native build for the current OS
scripts/build-release.sh --all    # native + cross-compiled Windows (from Linux)
scripts/build-release.sh --windows
```

- Linux: requires `pkg-config` + ALSA development headers (see the
  distribution-specific commands in the Build section above).
- Windows: from Linux needs `mingw-w64` (`sudo apt install -y mingw-w64`);
  on Windows a native build is enough.
- macOS: native build only; cross-compilation from other hosts is unsupported.

## Usage

```sh
cargo run --release
```

| Key | Action |
|---|---|
| `/` or `i` | focus the name search box |
| `t` | focus the tag filter |
| `o` | focus the advanced filters |
| `Tab` | next field |
| `Enter` | run search / play the selected station |
| `↑`/`↓` or `j`/`k` | move selection |
| `p` or `Space` | pause/resume (or start selection) |
| `s` | stop |
| `+` / `-` | volume |
| `f` | add/remove the selected station as favorite |
| `F` | show the favorites list |
| `h` | show the listen history |
| `L` | open a local audio file (MP3, FLAC, OGG, WAV, M4A, AAC, Opus) |
| `l` | open a folder and browse all audio files in it recursively |
| `n` | sort results by name (press again to reverse) |
| `c` | sort results by country (press again to reverse) |
| `S` | save favorites to disk |
| `PgUp`/`PgDn` or `<`/`>` | previous/next page (200 results per page) |
| `w` | world map (small panel + `w`/`Esc` for enlarged popup) |
| `r` | repeat the last search |
| `m` | open/close the command menu |
| `v` | hide or restore the current visualizer |
| `V` (`Shift` + `v`) | switch to the next [visualizer style](#audio-visualizer) and show the panel |
| `q` or `Ctrl-C` | quit |

Mouse support is enabled automatically:

| Mouse | Action |
|---|---|
| left-click on a search box | focus that field |
| left-click on a result row | select and play that station |
| scroll wheel over the results | move selection up/down |

## Favorites

Press `f` on a station to add or remove it from your favorites (a `★` marks
favorites in the list, and the station info panel shows "★ Favorite"). `F`
shows the favorites list. On startup the app shows your favorites in the list;
if you have no favorites yet the results panel stays empty.

**Favorites are saved manually**: press `S` to save your favorites to disk. A
`● unsaved` indicator appears in the status bar when there are unsaved changes.
If the favorites list is empty, saving is refused to prevent overwriting an
existing file with an empty list. This avoids accidental data loss when
updating the app.

## Audio visualizer

Select a station and press `Enter` to start playback. **Neon Spectrum** opens
automatically on first play. With the station list focused, press **`V`**
(`Shift` + `v`) to cycle through these styles in order:

| Style | What you'll see |
|---|---|
| **Neon Spectrum** | Blue-to-red bars with white peak markers and a faint reflection below the baseline |
| **Mirror Spectrum** | Blue and magenta bars mirrored across a line that pulses with the bass |
| **Reactor Core** | A rotating ring of 64 rays around a bass-responsive core |
| **Aurora Waves** | Three overlapping waves driven by bass (cyan), mids (pink) and treble (gold) |
| **Retro LED Analyzer** | Segmented green, amber and red bars with a decibel scale |

After Retro LED Analyzer, `V` returns to Neon Spectrum. Press **`v`** to hide
or restore the panel without changing styles. Starting another station reopens
the panel with your chosen style. Restarting MyRadio resets it to Neon Spectrum.

**Reading the display.** The bars run from bass on the left to treble on the
right. They rise quickly and fall gradually. White markers hold each peak
for 500 ms. MyRadio uses a 4,096-sample FFT to analyze the decoded audio
across 64 logarithmic bands from 20 Hz to 20 kHz, limited by the stream's
sample rate.

**Terminal tips.** Use a true-color terminal and a font with Unicode block
and Braille characters. Enlarge the window to see more bars, frequency
labels, reflections and the signal meter. If `V` appears in a search field,
press `Esc` to return to the station list first.

## History

`h` shows the listen history — the last 20 stations you played, with the most
recent at the top. History is recorded automatically every time you start
playing a station. Press `Enter` to replay a station from history. History
is persisted in `history.json` in the same data directory as favorites.

## Local Files

Press `L` to open a native file dialog and select an audio file from your
filesystem. Press `l` to open a folder: MyRadio scans it recursively and
lists all audio files it finds. Supported formats: **MP3, FLAC, OGG/Vorbis,
WAV, M4A, AAC, Opus**.

The file or folder is played using the same audio engine and visualizer as
internet radio streams.

The selected file appears in the **Local Files** tab (shown automatically when
you open a file or folder). You can also press `l`/`L` again to switch back
to the results list.
Local files and folders are integrated with:

- **History** — recorded automatically like internet stations
- **Favorites** — press `f` to add/remove from favorites
- **Visualizer** — all five visualizer styles work with local playback
- **Recent files** — up to 50 recent local files are remembered in `local.json`
  in the same data directory as favorites and history

Metadata (title, artist, album, duration, bitrate) is read from the file's tags
using [lofty](https://crates.io/crates/lofty). If tags are missing, the filename
is used as the title.

## Advanced Filters

Press `o` to focus the advanced filter fields in the search panel:

| Filter | Description |
|---|---|
| **Paese** (Country) | Country name or ISO code (e.g. `Italy`, `Italia`, `IT`, `US`, `DE`) |
| **Lingua** (Language) | Station language (e.g. `Italian`, `italiano`, `English`, `inglese`) |
| **Codec** | Stream codec (e.g. `MP3`, `AAC`, `OGG`) |
| **Bitrate** | Minimum bitrate in kbps (e.g. `128`) |

Filters are sent directly to the Radio Browser API, so results are filtered
server-side for maximum efficiency. A `●` indicator appears next to the filter
fields when any filter is active. Clear a filter by deleting its text and
pressing `Enter` to re-search.

Results can be sorted by name (`n`) or country (`c`). Press the same key
again to reverse the sort order. A `▲` or `▼` indicator appears in the
column header.

Search results are paginated (200 per page). Use `PgUp`/`PgDn` or `<`/`>` to
navigate pages. The title bar shows the current range and page number
(e.g. `Results 1-200 [Page 1]`).

The right panel shows a **spherical globe** (`World`, 60% of the right column)
with orthographic projection, graticule and `●` marker on the selected
station's country (via `countrycode` centroid or `geo_lat`/`geo_long` when
available). The globe rotates slowly (full rotation in ~28s) and follows the
selection automatically. Press `w` to enlarge to a `90×28` popup, `w`/`Esc`
to close.

Favorites are stored as JSON in the user data directory:

- **Linux**: `$XDG_DATA_HOME/myradio/` (`~/.local/share/myradio/` by default)
- **macOS**: `~/Library/Application Support/myradio/`
- **Windows**: `%APPDATA%\myradio\`

| File | Contents |
|---|---|
| `favorites.json` | Saved favorite stations |
| `history.json` | Last 20 played stations |
| `local.json` | Last 50 local files played |
| `folders.json` | Saved music folder paths |

A missing or corrupted file is ignored and treated as an empty list.

## Logs

Logs are written to `logs/` (never to the TUI): one file per day
(`myradio.<date>.log`), at most 7 files are kept, and only `WARN`/errors are
recorded.

## Architecture

- `src/radio.rs` — Radio Browser provider, `Station` model and `SearchFilters`
- `src/audio.rs` — rodio engine on a dedicated thread, interruptible/rewindable
  network reader, `LevelSource` for real-time level sampling
- `src/levels.rs` — shared dBFS↔percentage levels
- `src/spectrum.rs` — FFT analysis, smoothing and peak tracking
- `src/visualizer.rs` — five terminal spectrum displays
- `src/artwork.rs` — async favicon download, disk + memory cache, and
  half-block rendering of station artwork (works in any terminal)
- `src/world.rs` — country centroid table and `station_coords` for the map
- `src/globe.rs` — spherical orthographic projection, graticule and animated rotation
- `src/app.rs` — state machine and input handling (keyboard + mouse)
- `src/error.rs` — domain error types (`AppError`) used across the codebase
- `src/favorites.rs` — favorites persistence (JSON in the user data directory)
- `src/history.rs` — listen history persistence (last 20 stations played)
- `src/local_store.rs` — recent local files persistence (`local.json`, last 50 entries)
- `src/folder_store.rs` — saved music folders persistence (`folders.json` in the user data directory)
- `src/ui.rs` — ratatui rendering (header, search + filters, results, station info, spherical
  globe via `Canvas`/`Circle`/`Points`, audio meter and spectrum, status bar, help, animated
  startup splash)
- `src/main.rs` — entry point and logging setup

## Verification

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```
