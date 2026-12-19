#!/bin/sh
# ตรวจตัวควบคุมสิทธิ์ในภาพเดสก์ท็อปบนเครื่องพัฒนา (สถาปัตยกรรมของเครื่องเอง) · ต้องสร้างภาพก่อน:
#   docker build -f image/desktop/Containerfile -t raksa-desktop-local .
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
# dbus-daemon ติดตั้งชั่วคราวในคอนเทนเนอร์ (ภาพจริงไม่มี · ชั้นทดสอบของ VM ติดตั้งเอง) เพื่อให้ตรวจเส้นทาง portal ได้
docker run --rm -v "$ROOT/tests/desktop/broker-check.sh:/check.sh:ro" raksa-desktop-local sh -c 'dnf -y -q install dbus-daemon >/dev/null 2>&1; bash /check.sh'
