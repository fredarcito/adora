#!/usr/bin/env python3
"""Fetch the FFmpeg that Adora uses into target/, verified, without running it.

Usage: python3 scripts/ffmpeg.py [windows|mac]   (default: this computer)
"""
import hashlib, io, pathlib, sys, urllib.request, zipfile

WHEELS = {
    "windows": ("win_amd64", "02fa47c83703c37df6bfe4896aab339013f62bf02c5ebf2dce6da56af04ffc0a"),
    "mac": ("macosx_11_0_arm64", "b1ae3173414b5fc5f538a726c4e48ea97edc0d2cdc11f103afee655c463fa742"),
}
kind = sys.argv[1] if len(sys.argv) > 1 else ("windows" if sys.platform == "win32" else "mac")
tag, digest = WHEELS[kind]
name = f"imageio_ffmpeg-0.6.0-py3-none-{tag}.whl"
with urllib.request.urlopen("https://pypi.org/pypi/imageio-ffmpeg/0.6.0/json", timeout=30) as r:
    import json
    url = next(f["url"] for f in json.load(r)["urls"] if f["filename"] == name)
with urllib.request.urlopen(url, timeout=60) as r:
    data = r.read()
if hashlib.sha256(data).hexdigest() != digest:
    sys.exit("La descarga no coincide con la versión esperada. No se guardó nada.")
folder = pathlib.Path(__file__).resolve().parent.parent / "target/lumina-tools/imageio_ffmpeg/binaries"
folder.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(io.BytesIO(data)) as z:
    for item in z.namelist():
        if "/binaries/ffmpeg-" in item:
            out = folder / pathlib.PurePosixPath(item).name
            out.write_bytes(z.read(item))
            out.chmod(0o755)
            print(out)
