#!/bin/bash
# รันหลังรีบูต: ดิสก์ต้องถูกเข้ารหัส ปลดล็อกเองได้ กุญแจกู้คืนใช้ได้ และ TPM ไม่คายกุญแจเมื่อ PCR 7 เปลี่ยน
# ตัวสุดท้ายแก้ค่า PCR จึงต้องรันท้ายสุด
data=/dev/disk/by-partlabel/raksadata bak=/dev/disk/by-partlabel/raksabackup
luks=ok
cryptsetup isLuks "$data" && cryptsetup isLuks "$bak" || luks=fail
reboot=fail
[ "$(findmnt -no SOURCE /var/srv/timemachine)" = /dev/mapper/raksadata ] &&
    [ "$(findmnt -no SOURCE /var/srv/backup)" = /dev/mapper/raksabackup ] && reboot=ok
recovery=fail
key=$(raksa-recovery-key | sed -n 's/^.*: //p')
opens() { cryptsetup open --test-passphrase --key-file <(printf %s "$1") "$2" 2>/dev/null; }
# กุญแจถูกเปิดได้ทั้งสองดิสก์ กุญแจผิดเปิดไม่ได้ และสั่งซ้ำต้องไม่สร้างเพิ่ม
[ -n "$key" ] && opens "$key" "$data" && opens "$key" "$bak" && ! opens wrong "$data" &&
    ! raksa-recovery-key >/dev/null 2>&1 && recovery=ok
# จำลองไฟดับระหว่างเตรียมดิสก์: ป้าย -setup ต้องถูกทำใหม่จนใช้ได้ · LUKS ของคนอื่นห้ามแตะ
resume=fail
printf x > /run/k
systemctl stop var-srv-backup.mount raksa-disk@raksabackup && cryptsetup close raksabackup 2>/dev/null
cryptsetup luksFormat --batch-mode --label foreign --key-file /run/k "$bak"
if ! systemctl restart raksa-disk@raksabackup 2>/dev/null && opens x "$bak"; then
    cryptsetup luksFormat --batch-mode --label raksabackup-setup --key-file /run/k "$bak"
    systemctl reset-failed raksa-disk@raksabackup
    systemctl start var-srv-backup.mount && ! opens x "$bak" &&
        [ "$(findmnt -no SOURCE /var/srv/backup)" = /dev/mapper/raksabackup ] &&
        [ "$(blkid -p -s LABEL -o value "$bak")" = raksabackup-luks ] && resume=ok
fi
seal=fail
slot=$(clevis luks list -d "$data" | awk -F: '/"pcr_ids":"7"/ {print $1; exit}')
if [ -n "$slot" ] && clevis luks pass -d "$data" -s "$slot" >/dev/null 2>&1; then
    tpm2_pcrextend 7:sha256=0000000000000000000000000000000000000000000000000000000000000001
    clevis luks pass -d "$data" -s "$slot" >/dev/null 2>&1 || { opens "$key" "$data" && seal=pcr7; }
fi
echo "luks=$luks reboot-unlock=$reboot recovery=$recovery resume=$resume seal=$seal"
