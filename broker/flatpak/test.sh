#!/bin/sh
# ทดสอบ broker กับ Flatpak จริง · ต้องมี Docker และใช้ container แบบ --privileged
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$ROOT/.cache/cargo"
docker run --rm -v "$ROOT/broker:/src:ro" -v "$ROOT/.cache:/cache" -w /src \
    -e CARGO_HOME=/cache/cargo -e CARGO_TARGET_DIR=/cache/target rust:1 cargo build --locked --bins
docker build -q -t raksa-flatpak -f "$ROOT/broker/flatpak/Containerfile" "$ROOT/broker/flatpak"
docker run --rm --privileged -v "$ROOT/broker/flatpak:/test:ro" -v "$ROOT/.cache:/cache:ro" raksa-flatpak bash /test/inside.sh
