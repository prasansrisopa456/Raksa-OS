#!/bin/bash
# สร้างกุญแจกู้คืนของดิสก์ข้อมูลและดิสก์สำรอง · รันครั้งเดียว จดเก็บนอกเครื่อง
# จำเป็นเมื่อ TPM เสีย ย้ายดิสก์ไปเครื่องอื่น หรือค่า Secure Boot เปลี่ยน
set -euo pipefail
devs=()
for d in /dev/disk/by-partlabel/raksadata /dev/disk/by-partlabel/raksabackup; do
    [ -e "$d" ] || continue
    # มีช่องกุญแจเกินช่องของ TPM = เคยสร้างแล้ว ไม่สร้างซ้อน
    n=$(cryptsetup luksDump --dump-json-metadata "$d" | jq '.keyslots | length')
    [ "$n" = 1 ] || { echo "$d มีกุญแจ $n ช่องแล้ว ไม่สร้างเพิ่ม" >&2; exit 1; }
    devs+=("$d")
done
[ "${#devs[@]}" -gt 0 ] || { echo "ไม่พบดิสก์ข้อมูล" >&2; exit 1; }
key=$(head -c 30 /dev/urandom | base32 | fold -w 8 | paste -sd -)
for d in "${devs[@]}"; do
    slot=$(clevis luks list -d "$d" | awk -F: '/tpm2/ {print $1; exit}')
    cryptsetup luksAddKey --batch-mode --key-file <(clevis luks pass -d "$d" -s "$slot" | tr -d '\n') \
        "$d" <(printf %s "$key")
done
echo "กุญแจกู้คืน (แสดงครั้งเดียว): $key"
