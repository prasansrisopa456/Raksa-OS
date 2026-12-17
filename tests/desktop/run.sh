#!/bin/sh
# สร้างภาพเดสก์ท็อป ติดตั้งลงดิสก์ แล้วบูตทดสอบใน QEMU · ต้องมี Docker (--privileged) และดิสก์ว่างราว 30 GB
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$ROOT/.cache/desktop"
docker build --platform linux/amd64 -t raksa-desktop -f "$ROOT/image/desktop/Containerfile" "$ROOT"
docker build --platform linux/amd64 -t raksa-desktop-test -f "$ROOT/tests/desktop/Containerfile" "$ROOT/tests/desktop"
docker save raksa-desktop-test -o "$ROOT/.cache/desktop/image.tar"
docker volume create raksa-desktop-disk >/dev/null
docker run --rm --privileged --pid=host --platform linux/amd64 --security-opt label=disable -v /dev:/dev -v /var/lib/containers:/var/lib/containers \
    -v raksa-desktop-disk:/out -v "$ROOT/.cache/desktop:/in:ro" raksa-desktop-test sh -ceu '
    rm -f /out/disk.raw && truncate -s 30G /out/disk.raw
    bootc install to-disk --via-loopback --generic-image --filesystem btrfs --wipe \
        --source-imgref oci-archive:/in/image.tar /out/disk.raw'
docker build -q -t raksa-boot -f "$ROOT/tests/boot/Containerfile" "$ROOT/tests/boot" >/dev/null
KVM=""
[ -e /dev/kvm ] && KVM="--device /dev/kvm"
# shellcheck disable=SC2086
docker run --rm $KVM -e BOOT_TIMEOUT -v raksa-desktop-disk:/out -v "$ROOT:/src:ro" -v "$ROOT/.cache/desktop:/cache" \
    raksa-boot /src/tests/desktop/boot.sh
