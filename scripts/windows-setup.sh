#!/bin/bash
# Builds releases/Adora-Setup.exe from this Mac. Needs cargo-xwin and makensis,
# and FFmpeg for Windows: python3 scripts/ffmpeg.py windows (or ADORA_FFMPEG=file).
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
target=${CARGO_TARGET_DIR:-target}
ffmpeg=${ADORA_FFMPEG:-$(ls target/lumina-tools/imageio_ffmpeg/binaries/ffmpeg-win*.exe | head -1)}
echo "2ce797a0f88d7f067180338fb227f7b1928ea727bd9a4d7a1d022f7c52af71a3  $ffmpeg" | shasum -a 256 -c -
cargo xwin build --release --offline --locked --bin adora --target x86_64-pc-windows-msvc
mkdir -p releases
makensis -V2 -DVERSION="$version" -DICON="$PWD/assets/windows/adora.ico" \
  -DEXE="$(cd "$target" && pwd)/x86_64-pc-windows-msvc/release/adora.exe" \
  -DFFMPEG="$(cd "$(dirname "$ffmpeg")" && pwd)/$(basename "$ffmpeg")" \
  -DNOTICE="$PWD/assets/windows/LICENCIAS.txt" \
  -DOUT="$PWD/releases/Adora-Setup.exe" scripts/windows-setup.nsi
shasum -a 256 releases/Adora-Setup.exe
