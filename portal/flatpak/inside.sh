#!/bin/bash
# รันใน container (ดู test.sh): แอป Flatpak จริงเรียก Camera portal → portal ตัวจริงเรียก backend ของเรา
set -euo pipefail

# แอปทดลอง: รัน gdbus ซึ่งมีอยู่ใน runtime
app=org.raksa.PortalDemo
flatpak build-init /tmp/$app $app org.freedesktop.Platform org.freedesktop.Platform 25.08
flatpak build-finish /tmp/$app --command=sh --share=ipc >/dev/null
flatpak build-export /tmp/repo /tmp/$app >/dev/null
flatpak remote-add --if-not-exists --no-gpg-verify local /tmp/repo
flatpak install -y --noninteractive local $app >/dev/null

mkdir -p /run/user/1000 /tmp/t
cp /bin-out/record /tmp/t/record
chown -R tester /tmp/t; chown tester /run/user/1000; chmod 700 /run/user/1000
# ให้ portal เลือก backend ของเราสำหรับ Access
mkdir -p /usr/share/xdg-desktop-portal/portals
install -m644 /test/data/raksa.portal /usr/share/xdg-desktop-portal/portals/raksa.portal

cat > /tmp/t/as-user.sh <<'P'
set -euo pipefail
export XDG_RUNTIME_DIR=/run/user/1000
mkdir -p ~/.config/xdg-desktop-portal
cat > ~/.config/xdg-desktop-portal/portals.conf <<C
[preferred]
default=none
org.freedesktop.impl.portal.Access=raksa
C
: > /tmp/t/seen.txt
eval "$(dbus-launch --sh-syntax)"
/tmp/t/record /tmp/t/seen.txt &
sleep 1
# ให้ portal ตัวจริงขึ้นเองจาก D-Bus activation (ถ้าไม่ขึ้น ลองเรียกตรงๆ)
call='gdbus call --session --dest org.freedesktop.portal.Desktop --object-path /org/freedesktop/portal/desktop --method org.freedesktop.portal.Camera.AccessCamera "{}"'
out=$(flatpak run --command=sh org.raksa.PortalDemo -c "$call" 2>&1) || true
echo "แอปได้: $out"
for i in $(seq 1 20); do grep -q . /tmp/t/seen.txt && break; sleep 0.5; done
echo "backend ได้: $(cat /tmp/t/seen.txt)"
grep -q '^app_id=org.raksa.PortalDemo ' /tmp/t/seen.txt
echo "ok   portal ตัวจริงส่งชื่อแอปที่ถูกต้องมาที่ backend ของเรา"
P
su tester -c 'bash /tmp/t/as-user.sh'
