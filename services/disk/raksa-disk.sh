#!/bin/bash
# เตรียมและปลดล็อกดิสก์ข้อมูลทุกบูต · $1 = raksadata หรือ raksabackup
# ไม่ใช้ storage.luks ของ Ignition: มันใช้ดิสก์ที่ผูก TPM ไว้ซ้ำตอนติดตั้ง OS ใหม่ไม่ได้
set -euo pipefail
name=$1
disk=/dev/disk/by-id/virtio-$name
part=/dev/disk/by-partlabel/$name
die() { echo "$*" >&2; exit 1; }
[ ! -e "/dev/mapper/$name" ] || exit 0
for _ in $(seq 1 60); do [ -e "$disk" ] && break; sleep 1; done
[ -e "$disk" ] || die "ไม่พบดิสก์ $disk"
# บนเครื่องเร็ว (KVM) ไฟล์อุปกรณ์ของ TPM และพาร์ติชันยังไม่ทันถูกสร้าง: รอ ไม่ใช่ล้ม
wait_for() { for _ in $(seq 1 60); do [ -e "$1" ] && return 0; sleep 1; done; die "รอ $1 หมดเวลา"; }
# udev ยังสแกนดิสก์อยู่ตอนบูต เปิดดิสก์ตอนนั้นอาจล้มชั่วคราว (เห็นใน VM ที่บูตเร็ว): ลองซ้ำ
retry() { for _ in $(seq 1 20); do "$@" && return 0; sleep 2; done; return 1; }
udevadm settle
wait_for /dev/tpmrm0

# เขียนทับได้เฉพาะดิสก์ที่เปล่าจริง
if [ ! -e "$part" ]; then
    [ -z "$(wipefs --noheadings "$disk")" ] && [ "$(lsblk -nro NAME "$disk" | wc -l)" = 1 ] ||
        die "$disk มีข้อมูลอยู่ ไม่แตะ"
    echo "name=$name" | sfdisk -q --label gpt "$disk"
    udevadm settle
    partprobe "$disk" || true
    wait_for "$part"
fi

# ป้าย -setup = เตรียมค้างไว้ (ไฟดับ): ยังไม่เคย mount จึงไม่มีข้อมูลผู้ใช้ ทำใหม่ได้
if cryptsetup isLuks "$part" && [ "$(blkid -p -s LABEL -o value "$part")" != "$name-setup" ]; then
    retry clevis luks unlock -d "$part" -n "$name" ||
        die "TPM ปลดล็อก $name ไม่ได้: ใช้กุญแจกู้คืน (cryptsetup open $part $name)"
else
    cryptsetup isLuks "$part" || [ -z "$(wipefs --noheadings "$part")" ] || die "$part มีข้อมูลที่ไม่ได้เข้ารหัส ไม่แตะ"
    key=$(mktemp -p /run)
    trap 'rm -f "$key"' EXIT
    head -c 64 /dev/urandom > "$key"
    retry cryptsetup luksFormat --batch-mode --label "$name-setup" --key-file "$key" "$part"
    clevis luks bind -y -k "$key" -d "$part" tpm2 '{"pcr_bank":"sha256","pcr_ids":"7"}'
    retry cryptsetup open --key-file "$key" "$part" "$name"
    mkfs.btrfs -q -L "$name" "/dev/mapper/$name"
    # เหลือช่องกุญแจของ TPM ช่องเดียว
    cryptsetup luksRemoveKey "$part" "$key"
    # ขั้นสุดท้าย: หลังจากนี้ถือว่ามีข้อมูลผู้ใช้ได้ ห้ามจัดรูปแบบอีก
    cryptsetup config "$part" --label "$name-luks"
fi
