#!/bin/sh
# สร้างชั้นไดรเวอร์ NVIDIA (V100) ด้วยกุญแจเซ็นโมดูลชั่วคราว แล้วตรวจผลด้วย check.sh
# กุญแจชั่วคราวทำให้ทดสอบ "เซ็นด้วยกุญแจที่ส่งเข้ามา" ได้ โดยไม่ต้องมีกุญแจจริงบนเครื่องนี้
# ต้องมีภาพ raksa-desktop อยู่ก่อน (tests/desktop/run.sh สร้างให้) และดิสก์ว่างราว 20 GB
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
KEYS=$(mktemp -d)
trap 'rm -rf "$KEYS"' EXIT
openssl req -new -x509 -newkey rsa:2048 -nodes -days 2 -subj "/CN=raksa-test-modsign/" \
    -keyout "$KEYS/key.pem" -outform DER -out "$KEYS/cert.der" 2>/dev/null
docker build --platform linux/amd64 -t raksa-nvidia -f "$ROOT/image/nvidia/Containerfile" \
    --secret id=modkey,src="$KEYS/key.pem" --secret id=modcert,src="$KEYS/cert.der" "$ROOT"
docker run --rm --platform linux/amd64 -v "$KEYS/cert.der:/cert.der:ro" -v "$ROOT/tests/gpu:/t:ro" raksa-nvidia bash /t/check.sh
