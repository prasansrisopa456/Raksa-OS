#!/bin/sh
# ทดสอบ backend กับ xdg-desktop-portal + Flatpak จริง · ต้องมี Docker และใช้ container แบบ --privileged
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$ROOT/.cache/portal-bin"
# สร้างใน container (target อยู่ในตัว container) แล้วคัดลอกเฉพาะตัวโปรแกรมออกมา
docker run --rm -v "$ROOT/portal:/src:ro" -v "$ROOT/.cache/portal-bin:/out" -w /src \
    -e CARGO_HOME=/tmp/c -e CARGO_TARGET_DIR=/tmp/target rust:1 \
    sh -c 'cargo build --locked --example record && cp /tmp/target/debug/examples/record /out/record'
docker build -q -t raksa-portal-flatpak -f "$ROOT/portal/flatpak/Containerfile" "$ROOT/portal/flatpak"
docker run --rm --privileged -v "$ROOT/portal:/test:ro" -v "$ROOT/.cache/portal-bin:/bin-out:ro" \
    raksa-portal-flatpak bash /test/flatpak/inside.sh
