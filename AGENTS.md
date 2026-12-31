# Instructions for coding agents

Adora is a desktop app that projects songs, Bible passages and media in church services. Read [README.md](README.md) for setup and [CONTINUAR.md](CONTINUAR.md) (Spanish) for current status, past decisions and pending work.

## Quick start

Run everything from the repository root.

```sh
python3 scripts/ffmpeg.py                                  # once, for video
cargo build --locked
LUMINA_DATA="$PWD/target/dev-data" target/debug/adora      # disposable library
```

Add `--offline` to Cargo commands once the dependencies are downloaded.

## Rules

**Data and privacy**

- Never open, change or delete a real library: `~/Library/Application Support/Adora` or `Lumina` on macOS, `%LOCALAPPDATA%\Adora` or `Lumina` on Windows. Always set `LUMINA_DATA` to a disposable folder.
- Never read, print or ask for API keys or the contents of the system credential store.
- Do not send lyrics or library data to an online service without permission.
- Do not commit libraries, keys, installers or copyrighted lyrics, media or Bible texts.

**Product**

- Performance comes first. Do no disk, network or decoding work on the interface thread, and draw only the visible rows of long lists (`src/thumbs.rs`).
- Every AI feature is optional. The manual, offline way must keep working.
- AI output never becomes lyrics. A model may only choose boundaries or pick among songs.
- Selecting something must not change what is being projected. Projecting is always deliberate.
- Interface text is in Spanish. Follow `design/v5/` and the shared controls in `src/interface.rs`.
- Do not claim performance figures or platform support that were not measured or tested.

**Code**

- Keep the stack: Rust, GPUI and wgpu.
- macOS and Windows must both work. Anything specific to one system needs an equivalent on the other.
- Do not rename the `lumina` package, the `LUMINA_*` variables or `lumina.sqlite3`. Existing libraries depend on them.
- Do not raise the compiler recursion limit. Put unit tests in modules that do not import `gpui::*`.
- Do not set `.hover()` twice on the same GPUI element. It panics.
- Edit `vendor/gpui/` only when there is no other way, and record why.
- Do not build installers or release versions unless asked.
- Do not commit or push unless asked, and do not add AI attribution to commits or pull requests.

## Architecture

Adora runs as two kinds of process. The main one shows the operator interface. Each output window is the same program started with `--output`, which receives scenes as JSON lines through standard input and confirms the frames it draws. FFmpeg runs as a separate program to decode video.

| Area | Files |
|---|---|
| Startup, state and `Action` dispatch | `main.rs` |
| Shared interface, icons and live panel | `interface.rs`, `controls.rs` |
| Songs page, editor and new-song window | `studio.rs`, `editor.rs`, `layers.rs` |
| Song storage and file import | `songs.rs`, `songselect.rs` |
| Bible | `bible.rs`, `reader.rs`, `versions.rs`, `ebible.rs`, `look.rs` |
| Media, playlists and video settings | `media.rs`, `gallery.rs`, `queue.rs`, `trim.rs`, `clips.rs` |
| Services | `service.rs` |
| Deleting from the library | `remove.rs` |
| Monitors and output settings | `screens.rs`, `displays.rs`, `cover.rs` |
| Output process and drawing | `projector.rs`, `engine.rs`, `output.rs`, `picture.rs`, `playback.rs`, `video.rs`, `fade.rs`, `*.wgsl` |
| Live preview | `monitor.rs` |
| AI and online search | `analysis.rs`, `cloud.rs`, `provider.rs`, `catalog.rs`, `lrclib.rs`, `theme.rs`, `topic.rs` |

Modules listed in `src/lib.rs` have no interface code. Put logic that can be tested without a window there.

Songs are referenced by database ID and media files by SHA-256 hash. SQLite can reuse the ID of a deleted song, so whatever deletes an item must also remove every reference to it.

## Verifying a change

Always run:

```sh
cargo fmt -p lumina --check
cargo test --locked
python3 scripts/check-storage.py
```

For changes to the interface, projection or video, also run these one at a time with their windows visible:

```sh
target/debug/adora --smoke-test
target/debug/adora --smoke-keys
target/debug/adora --smoke-video
```

`--smoke-video` sometimes fails on the first frame after seeking while paused. Repeat it on its own and report both results.

If `cargo-xwin` is installed, check that the code still compiles for Windows. This does not show that it works there.

```sh
cargo xwin check --locked --bin adora --target x86_64-pc-windows-msvc
```

### Driving the app

Debug builds can be controlled from a text file. Each line appended to it runs one action in the real window.

```sh
touch target/commands.txt
LUMINA_REVIEW="$PWD/target/commands.txt" LUMINA_DATA="$PWD/target/dev-data" target/debug/adora &
echo "bible" >> target/commands.txt
echo "type verse Juan 3:16" >> target/commands.txt
```

`src/review.rs` lists every command. Look at a screenshot of the result, because a successful build does not prove that the interface is right. These commands skip the mouse, so test clicks separately when they matter. Stop only the processes you started.

## Before finishing

- Report what you tested, what failed and what you could not test.
- Update `CONTINUAR.md` when behavior, decisions or pending work change.
- Update `README.md` when setup, commands or requirements change.
