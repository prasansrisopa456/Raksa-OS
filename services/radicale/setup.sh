#!/bin/bash
# เตรียมโฟลเดอร์ข้อมูล ใบรับรอง TLS (ออกเอง) และโหลดนโยบาย SELinux
set -euo pipefail
ROOT=/var/srv/timemachine
CONF=/etc/raksa/dav
# semodule ไม่รอคิว: ใช้ lock เดียวกับหน่วยของ Samba
flock /run/raksa-semodule.lock semodule -i /etc/raksa/selinux/raksa_dav.cil /usr/share/udica/templates/base_container.cil
[ -d "$ROOT/dav" ] || btrfs subvolume create "$ROOT/dav"
chown 1001:1001 "$ROOT/dav"
mkdir -p "$CONF"
if [ ! -s "$CONF/cert.pem" ]; then
    # เครื่องลูกต้องนำ cert.pem ไปเชื่อถือเอง
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 825 \
        -subj "/CN=raksa.local" -addext "subjectAltName=DNS:raksa.local" \
        -keyout "$CONF/key.pem" -out "$CONF/cert.pem"
fi
chown 1001:1001 "$CONF" "$CONF/key.pem" "$CONF/cert.pem"
chmod 700 "$CONF"
chmod 400 "$CONF/key.pem"
# ยังไม่มีรหัส = บริการไม่เปิด (ConditionPathExists)
if [ -f "$CONF/password" ]; then
    chown 1001:1001 "$CONF/password"
    chmod 400 "$CONF/password"
fi
