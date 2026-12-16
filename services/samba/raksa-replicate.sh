#!/bin/bash
# ส่ง snapshot ไปดิสก์ที่สอง (btrfs send) เฉพาะส่วนต่างเมื่อมีตัวร่วมกัน
# กันดิสก์แรกเสีย · ไม่กันเครื่องหายหรือถูกยึดสิทธิ์ root ต้องมีสำเนานอกเครื่องเพิ่ม
set -euo pipefail
SRC=/var/srv/timemachine/.snapshots
DST=/var/srv/backup
KEEP=${KEEP:-48}
mountpoint -q "$DST" || { echo "ดิสก์สำรองไม่ได้ mount" >&2; exit 1; }

names() { find "$1" -mindepth 1 -maxdepth 1 -name '2*' -printf '%f\n' | sort; }

# การรับที่ค้างครึ่งทางจะยังเขียนได้อยู่ ลบทิ้งเพื่อรับใหม่
for n in $(names "$DST"); do
    [ "$(btrfs property get -ts "$DST/$n" ro)" = ro=true ] || btrfs subvolume delete "$DST/$n"
done

parent=
for n in $(names "$SRC"); do
    if [ -d "$DST/$n" ]; then
        parent=$n
        continue
    fi
    btrfs send ${parent:+-p "$SRC/$parent"} "$SRC/$n" | btrfs receive "$DST"
    parent=$n
done

names "$DST" | head -n -"$KEEP" | while read -r old; do btrfs subvolume delete "$DST/$old"; done
