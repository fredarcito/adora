# Adora

Adora is a desktop app for projecting songs, Bible passages, images and videos in church services. It is written in Rust, with [GPUI](https://www.gpui.rs/) for the interface and [wgpu](https://wgpu.rs/) for the projected output, and is designed to stay responsive on modest computers and to work without an internet connection.

![Songs page](docs/images/songs.png)

The interface is currently in Spanish.

## Features

- **Songs:** library with folders, tags, favorites and search; slide editor; import from text files or SongSelect downloads.
- **Bible:** search by reference (`Juan 3:16`, `1 co 13:4-7`) or by words. Reina-Valera 1909 is included, and other versions can be downloaded or [imported](docs/formato-biblias.md).
- **Media:** images, videos, playlists, moving backgrounds, and trim, cover and framing settings for each video.
- **Outputs:** independent windows for the congregation, the stage display and OBS (full screen or transparent lower thirds).
- **Services:** ordered plans that combine songs, passages and media.
- **Optional AI:** splits lyrics into sections, finds songs by description and suggests songs from your library for a sermon topic. It works with Ollama on your computer or with a cloud provider and your own API key.

![Bible page](docs/images/bible.png)

## Platform status

| Platform | Status |
|---|---|
| macOS, Apple silicon | Main development platform |
| Windows 10/11, 64-bit | Built from macOS. An earlier build ran on a cloud PC; the current version and its installer still need testing on Windows |
| macOS on Intel, Linux | Not tested |

## Download

Installers are on the [releases page](https://github.com/fredarcito/adora/releases). They include FFmpeg, so nothing else is needed.

- **macOS, Apple silicon:** open `Adora.dmg` and drag Adora to Applications. The first time, macOS blocks it because it is not notarized; allow it in **System Settings > Privacy & Security > Open Anyway**.
- **Windows 10/11, 64-bit:** run `Adora-Setup.exe`. It does not need administrator rights. Windows may show a SmartScreen warning because the file is not signed; choose **More info > Run anyway**.

Only download Adora from that page.

## Getting started

### Requirements

- A recent stable [Rust toolchain](https://rustup.rs/). The project uses the 2024 edition and is developed with Rust 1.99.
- **macOS:** Xcode Command Line Tools (`xcode-select --install`).
- **Windows:** Visual Studio Build Tools with the "Desktop development with C++" workload.
- **Python 3** for the helper scripts.
- **FFmpeg** for video. The command below downloads a verified copy into `target/`.

### Run from source

```sh
git clone https://github.com/fredarcito/adora.git
cd adora
python3 scripts/ffmpeg.py
cargo run --locked
```

The first build compiles every dependency and takes much longer than later ones. The FFmpeg script supports Apple silicon and 64-bit Windows; on Windows, use `python` if `python3` is not available. On other systems, install FFmpeg and make sure it is on your `PATH`.

### Install with an AI agent

Paste this prompt into a coding agent that can run commands on your computer:

```text
Set up the Adora desktop app from source on this computer and open it.

Repository: https://github.com/fredarcito/adora

1. Detect my operating system and processor. Adora is developed on macOS with
   Apple silicon and also targets 64-bit Windows 10/11. If I have something
   else, tell me it is untested before you continue.
2. If the current folder is not already the repository, clone it into a new
   "adora" folder. Do not overwrite an existing folder.
3. Read README.md and AGENTS.md, and follow the rules in AGENTS.md.
4. Check the requirements: Git, a recent stable Rust toolchain, Python 3, and
   Xcode Command Line Tools on macOS or Visual Studio Build Tools with the C++
   workload on Windows. Tell me what is missing and ask before installing it.
5. Run "python3 scripts/ffmpeg.py" ("python" on Windows if needed) to download
   FFmpeg. On an untested system, use an FFmpeg from the PATH instead.
6. Run "cargo build --locked". The first build can take several minutes.
7. Run "cargo test --locked", then "cargo run --locked -- --smoke-test". The
   second one opens windows for a moment; leave them visible.
8. Open the app with LUMINA_DATA set to the absolute path of target/dev-data
   inside the repository, so that it uses a disposable library. Leave it open.

Do not open or change any existing Adora or Lumina library, do not ask me for
API keys, and do not change the source code to work around an error. If a step
fails, show me the exact error, explain the cause and suggest a fix.

When you finish, tell me which steps passed, which failed or were skipped, and
the exact command to open Adora again, both with the disposable library and
with my own.
```

### Try it with a disposable library

Use a separate data folder so that your real library is never touched:

```sh
LUMINA_DATA="$PWD/target/dev-data" cargo run --locked
```

In PowerShell:

```powershell
$env:LUMINA_DATA = "$PWD\target\dev-data"
cargo run --locked
```

### First steps

1. Click **Nuevo canto** to search for a song, paste your own lyrics or import a file.
2. Select the song and click **Proyectar**. Without a second monitor, the output opens in a window.
3. Click another slide, or press the right arrow or Space, to change what is projected.
4. Open **Pantallas** to assign monitors to the congregation and the stage display.

`F1`, `F2` and `F3` open Songs, Media and Bible.

## Testing

```sh
cargo fmt -p lumina --check        # formatting
cargo test --locked                # unit tests
python3 scripts/check-storage.py   # database migrations
```

The next checks open real windows and need a graphical desktop. Run them **one at a time** and leave their windows visible, because macOS does not draw covered windows. The smoke tests use a temporary library.

```sh
cargo run --locked -- --smoke-test    # main workflow and saved data
cargo run --locked -- --smoke-keys    # keyboard control
cargo run --locked -- --smoke-video   # video playback (needs FFmpeg)
python3 scripts/video-check.py        # video output process
python3 scripts/preview-check.py      # live preview frames and rate
cargo run --locked -- --bench-output  # output latency
```

`--smoke-video` has a known intermittent failure in the first frame after seeking while paused. If it fails, run it again on its own.

## Building installers

Both scripts run on an Apple silicon Mac and write to `releases/`, which is not committed. Run `cargo fetch --locked` first, because they build offline.

| Output | Commands | Also needs |
|---|---|---|
| `Adora.dmg` | `python3 scripts/ffmpeg.py mac`<br>`./scripts/macos-app.sh` | |
| `Adora-Setup.exe` | `python3 scripts/ffmpeg.py windows`<br>`./scripts/windows-setup.sh` | `rustup target add x86_64-pc-windows-msvc`, [cargo-xwin](https://github.com/rust-cross/cargo-xwin) and NSIS (`makensis`) |

The installers are not signed with a developer certificate or notarized, so macOS and Windows show a warning the first time.

## Configuration

| Variable | Purpose |
|---|---|
| `LUMINA_DATA` | Folder for the library, instead of the default one |
| `LUMINA_FFMPEG` | Full path to the FFmpeg executable |
| `LUMINA_LOCAL_MODEL` | Ollama model |
| `LUMINA_CLOUD_URL`, `LUMINA_CLOUD_MODEL`, `LUMINA_CLOUD_KEY` | Cloud AI provider, used when none is saved in the app |

Adora was first called Lumina. The package name, these variables and the database file keep the old name so that existing libraries continue to work.

## Data and privacy

- If the projection does not open, `salida.log` in the library folder says why. It is emptied every time Adora starts. On computers with two graphics cards, **Pantallas > Tarjeta gráfica** chooses the one that draws the projection.
- The library is stored in `~/Library/Application Support/Adora` on macOS and `%LOCALAPPDATA%\Adora` on Windows. If a library from the Lumina version exists, Adora keeps using that folder.
- API keys saved in the app go to the system credential store, not to the library.
- Online searches send your query to the service being used. Cloud AI features send the text they need, such as lyrics or a sermon topic, to the provider you chose and may cost money.
- Projection, the library and the installed Bible versions work offline.

## Project layout

| Path | Contents |
|---|---|
| `src/` | Application code |
| `src/bin/` | Bible search benchmark |
| `scripts/` | Checks, FFmpeg download and installers |
| `assets/` | Bible text, icons and backgrounds |
| `tests/bibles/` | Bible files used by the tests |
| `design/v5/` | Approved interface designs |
| `vendor/gpui/` | GPUI 0.2.2, patched to embed its Windows shaders |

[AGENTS.md](AGENTS.md) has the module map and the working rules for coding agents, and is also useful for new contributors. The working notes in [CONTINUAR.md](CONTINUAR.md), [ESTADO.md](ESTADO.md) and [LUMINA.md](LUMINA.md) are in Spanish.

## Licensing

No license has been chosen for Adora's own code yet, so no permission to reuse it is granted. Third-party components keep their own licenses:

- GPUI: Apache 2.0, in [`vendor/gpui/LICENSE-APACHE`](vendor/gpui/LICENSE-APACHE).
- Bible texts: sources and terms in [`assets/README.md`](assets/README.md). Two of the downloadable versions forbid commercial use.
- FFmpeg: a separate program included in the installers, under its own license.

You are responsible for having the rights to the songs, Bible versions and media you import or project.
