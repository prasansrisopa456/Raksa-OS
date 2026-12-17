#!/bin/sh
# สร้างไฟล์ผู้ใช้ (bcrypt) ใน tmpfs จากรหัสที่ผู้ดูแลวางไว้ แล้วรัน Radicale
set -eu
umask 077
python3 -c 'import bcrypt
pw = open("/etc/raksa-dav/password", "rb").read().strip()
assert pw, "empty password"
print("raksa:" + bcrypt.hashpw(pw, bcrypt.gensalt()).decode())' > /tmp/users
# /usr/bin/radicale ของ Fedora ยอมรันเฉพาะผู้ใช้ชื่อ radicale จึงเรียกโมดูลตรง
exec python3 -m radicale --config /etc/radicale/raksa.conf
