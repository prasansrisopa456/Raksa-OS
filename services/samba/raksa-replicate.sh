#!/bin/bash
# ส่ง snapshot ไปดิสก์ที่สอง (btrfs send) เฉพาะส่วนต่างเมื่อมีตัวร่วมกัน
# กันดิสก์แรกเสีย · ไม่กันเครื่องหายหรือถูกยึดสิทธิ์ root ต้องมีสำเนานอกเครื่องเพิ่ม
set -euo pipefail
SRC=/var/srv/timemachine/.snapshots
DST=/var/srv/backup
KEEP=${KEEP:-48}
mountpoint -q "$DST" || { echo "ดิสก์สำรองไม่ได้ mount" >&2; exit 1; }

names() { find "$1" -mindepth 1 -maxdepth 1 -name '2*' -printf '%f\n' | sort; }

sync_dir() { # ต้นทาง ปลายทาง
    local src=$1 dst=$2 parent= n
    mkdir -p "$dst"
    # การรับที่ค้างครึ่งทางจะยังเขียนได้อยู่ ลบทิ้งเพื่อรับใหม่
    for n in $(names "$dst"); do
        [ "$(btrfs property get -ts "$dst/$n" ro)" = ro=true ] || btrfs subvolume delete "$dst/$n"
    done
    for n in $(names "$src"); do
        if [ -d "$dst/$n" ]; then
            parent=$n
            continue
        fi
        btrfs send ${parent:+-p "$src/$parent"} "$src/$n" | btrfs receive "$dst"
        parent=$n
    done
    names "$dst" | head -n -"$KEEP" | while read -r old; do btrfs subvolume delete "$dst/$old"; done
}

sync_dir "$SRC" "$DST"
if [ -d "${SRC}-dav" ]; then
    sync_dir "${SRC}-dav" "$DST/dav"
fi
