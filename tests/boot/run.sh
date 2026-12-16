#!/bin/sh
# บูตทดสอบภาพระบบ ต้องมี Docker · ผลและ serial log อยู่ใน .cache/boot/
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$ROOT/.cache/boot"
docker build -q -t raksa-boot -f "$ROOT/tests/boot/Containerfile" "$ROOT/tests/boot"
KVM=""
[ -e /dev/kvm ] && KVM="--device /dev/kvm"
# shellcheck disable=SC2086
docker run --rm $KVM -e BOOT_TIMEOUT -e OVMF_CODE -e OVMF_VARS \
    -v "$ROOT:/src:ro" -v "$ROOT/.cache/boot:/cache" raksa-boot /src/tests/boot/boot.sh "${1:-boot}"
