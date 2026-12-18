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
cp /bin-out/raksa-portal /bin-out/raksa-broker /bin-out/approve_all /tmp/t/
echo > /tmp/t/policy.toml   # ไม่มีกฎไฟล์: ทดสอบเฉพาะทาง portal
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
eval "$(dbus-launch --sh-syntax)"
cd /tmp/t
# broker: ผู้อนุมัติ = approve_all, portal = raksa-portal (เทียบกับ exe จริงของโปรแกรม)
./raksa-broker policy.toml audit.jsonl broker.sock approver.sock ./approve_all 30 ./raksa-portal &
sleep 1
./approve_all approver.sock &
./raksa-portal broker.sock &
sleep 1
call='gdbus call --session --dest org.freedesktop.portal.Desktop --object-path /org/freedesktop/portal/desktop --method org.freedesktop.portal.Camera.AccessCamera "{}"'
out=$(flatpak run --command=sh org.raksa.PortalDemo -c "$call" 2>&1) || true
echo "แอปได้: $out"
for i in $(seq 1 30); do grep -q '"approve":true' audit.jsonl 2>/dev/null && break; sleep 0.5; done
echo "--- audit ---"; cat audit.jsonl
grep -q '"app_id":"org.raksa.PortalDemo".*"op":"portal_ask"' audit.jsonl
grep -q '"approve":true.*"op":"decide".*"app":"flatpak:org.raksa.PortalDemo"' audit.jsonl
echo "ok   แอป Flatpak → portal จริง → raksa-portal → broker → ผู้อนุมัติ → audit"
# โปรแกรมอื่นที่ไม่ใช่ portal ส่ง portal_ask เข้า broker โดยตรง ต้องถูกปฏิเสธ
got=$(printf '{"op":"portal_ask","app_id":"org.evil.App","title":"t","body":"b"}\n' | python3 -c 'import socket,sys;s=socket.socket(socket.AF_UNIX);s.connect("broker.sock");s.sendall(sys.stdin.buffer.read());print(s.recv(999).decode())')
echo "$got" | grep -q not_portal
echo "ok   ผู้เรียกที่ไม่ใช่ portal ถูกปฏิเสธ (not_portal)"
P
su tester -c 'bash /tmp/t/as-user.sh'
