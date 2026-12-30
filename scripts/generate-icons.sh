#!/usr/bin/env bash
# Rebuild original pictogram and native icon files on macOS.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p assets "$tmp/iconset" "$tmp/module-cache"
swiftc -module-cache-path "$tmp/module-cache" scripts/generate-icon.swift -o "$tmp/generate-icon"
"$tmp/generate-icon" assets/app-icon.png
sips -z 256 256 assets/app-icon.png --out assets/window-icon.png >/dev/null
for px in 16 32 128 256 512; do
  sips -z "$px" "$px" assets/app-icon.png --out "$tmp/iconset/icon_${px}x${px}.png" >/dev/null
  twice=$((px*2))
  sips -z "$twice" "$twice" assets/app-icon.png --out "$tmp/iconset/icon_${px}x${px}@2x.png" >/dev/null
done
python3 - "$tmp/iconset" <<'PY'
from pathlib import Path
from struct import pack
import sys
root = Path(sys.argv[1])
sizes = {"icp4":"icon_16x16.png", "icp5":"icon_32x32.png", "icp6":"icon_32x32@2x.png",
         "ic07":"icon_128x128.png", "ic08":"icon_256x256.png", "ic09":"icon_512x512.png",
         "ic10":"icon_512x512@2x.png", "ic11":"icon_16x16@2x.png", "ic12":"icon_32x32@2x.png",
         "ic13":"icon_128x128@2x.png", "ic14":"icon_256x256@2x.png"}
chunks = []
for kind, filename in sizes.items():
    data = (root / filename).read_bytes()
    chunks.append(kind.encode() + pack(">I", len(data) + 8) + data)
body = b"".join(chunks)
Path("assets/AppIcon.icns").write_bytes(b"icns" + pack(">I", len(body) + 8) + body)
PY
