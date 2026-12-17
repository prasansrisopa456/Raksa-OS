#!/bin/bash
# snapshot แบบอ่านอย่างเดียวของข้อมูลแชร์ อยู่นอกโฟลเดอร์แชร์ ผู้ใช้ SMB จึงลบไม่ได้
set -euo pipefail
ROOT=/var/srv/timemachine
KEEP=${KEEP:-48}
snap() { # subvolume โฟลเดอร์เก็บ snapshot
    btrfs subvolume snapshot -r "$ROOT/$1" "$ROOT/$2/$(date -u +%Y%m%dT%H%M%S.%N)"
    # ชื่อเรียงตามเวลา: ลบตัวเก่าสุดที่เกินจำนวน
    find "$ROOT/$2" -mindepth 1 -maxdepth 1 | sort | head -n -"$KEEP" | while read -r old; do
        btrfs subvolume delete "$old"
    done
}
snap share .snapshots
# ข้อมูลปฏิทินและรายชื่อ (มีเมื่อติดตั้ง Radicale)
if [ -d "$ROOT/dav" ]; then
    mkdir -p -m 0700 "$ROOT/.snapshots-dav"
    snap dav .snapshots-dav
fi
