#!/bin/bash
# snapshot แบบอ่านอย่างเดียวของข้อมูลแชร์ อยู่นอกโฟลเดอร์แชร์ ผู้ใช้ SMB จึงลบไม่ได้
set -euo pipefail
ROOT=/var/srv/timemachine
KEEP=${KEEP:-48}
btrfs subvolume snapshot -r "$ROOT/share" "$ROOT/.snapshots/$(date -u +%Y%m%dT%H%M%S.%N)"
# ชื่อเรียงตามเวลา: ลบตัวเก่าสุดที่เกินจำนวน
find "$ROOT/.snapshots" -mindepth 1 -maxdepth 1 | sort | head -n -"$KEEP" | while read -r old; do
    btrfs subvolume delete "$old"
done
