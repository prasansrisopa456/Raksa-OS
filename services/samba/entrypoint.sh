#!/bin/sh
# ตั้งรหัสของผู้ใช้ tm จากไฟล์ที่ผู้ดูแลวางไว้ แล้วรัน smbd
set -eu
# tmpfs ทับโฟลเดอร์ที่แพ็กเกจเตรียมไว้ จึงต้องสร้างใหม่ทุกครั้ง
mkdir -p /var/lib/samba/private /run/samba
chmod 700 /var/lib/samba/private
pw=$(cat /etc/raksa-smb-password)
[ -n "$pw" ] || { echo "รหัสผ่านว่าง" >&2; exit 1; }
printf '%s\n%s\n' "$pw" "$pw" | smbpasswd -s -a tm >/dev/null
exec smbd --foreground --no-process-group --debug-stdout
