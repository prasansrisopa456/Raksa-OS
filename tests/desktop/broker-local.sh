#!/bin/sh
# ตรวจตัวควบคุมสิทธิ์ในภาพเดสก์ท็อปบนเครื่องพัฒนา (สถาปัตยกรรมของเครื่องเอง) · ต้องสร้างภาพก่อน:
#   docker build -f image/desktop/Containerfile -t raksa-desktop-local .
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
docker run --rm -v "$ROOT/tests/desktop/broker-check.sh:/check.sh:ro" raksa-desktop-local bash /check.sh
