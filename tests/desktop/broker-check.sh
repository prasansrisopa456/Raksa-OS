#!/bin/bash
# ตรวจตัวควบคุมสิทธิ์ในภาพเดสก์ท็อป (รันในภาพเอง ไม่ต้องมี systemd/จอ) · พิมพ์บรรทัดสุดท้าย `broker=ok` เมื่อผ่านทั้งหมด
# ใช้ทั้งในเครื่อง (tests/desktop/broker-local.sh) และในชุดตรวจของ VM
set -u
fail() { echo "FAIL: $*"; exit 1; }

# 1) ไฟล์ติดตั้งครบ และไลบรารีที่ไบนารีต้องใช้มีครบในภาพ (สร้างบน Fedora ไปรันบน Silverblue)
for b in raksa-broker raksa-run raksa-perms raksa-portal raksa-approve-gtk; do
    [ -x /usr/bin/$b ] || fail "ไม่มี /usr/bin/$b"
    missing=$(ldd /usr/bin/$b 2>&1 | grep 'not found')
    [ -z "$missing" ] || fail "$b ขาดไลบรารี: $missing"
done
for f in /etc/raksa/broker-policy.toml /usr/lib/systemd/user/raksa-broker.service /usr/lib/systemd/user/raksa-approve.service \
         /usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.raksa.service \
         /usr/share/xdg-desktop-portal/portals/raksa.portal /etc/xdg-desktop-portal/gnome-portals.conf; do
    [ -f "$f" ] || fail "ไม่มี $f"
done
grep -q '^org.freedesktop.impl.portal.Access=raksa' /etc/xdg-desktop-portal/gnome-portals.conf || fail "portals.conf ไม่เลือก raksa"
# เปิดบริการระดับผู้ใช้ทุกคนแล้ว
[ -e /etc/systemd/user/default.target.wants/raksa-broker.service ] || fail "raksa-broker ไม่ถูก enable"
[ -e /etc/systemd/user/graphical-session.target.wants/raksa-approve.service ] || fail "raksa-approve ไม่ถูก enable"
echo "ok   ไฟล์ติดตั้ง ไลบรารี และการเปิดบริการครบ"

# 2) รัน broker จริงด้วยค่าเดียวกับยูนิต (แยกเป็นผู้ใช้ธรรมดา) แล้วลองคำขอที่ต้องถูกปฏิเสธ
id raksachk >/dev/null 2>&1 || useradd -m raksachk
runuser -u raksachk -- bash -c '
    set -u
    d=$(mktemp -d); mkdir -p $d/home/Documents; echo secret > $d/home/Documents/a.txt
    # ExecStart ในยูนิตทุกคำ ยกเว้นตัวแปร systemd (%t/%S) ซึ่งแทนด้วยโฟลเดอร์ทดสอบ
    cmd=$(sed -n "s/^ExecStart=//p" /usr/lib/systemd/user/raksa-broker.service | sed "s|%t|$d|g; s|%S|$d|g")
    mkdir -p $d/raksa
    $cmd & pid=$!
    for i in $(seq 1 50); do [ -S $d/raksa/broker.sock ] && break; sleep 0.1; done
    [ -S $d/raksa/broker.sock ] || { echo "FAIL: broker ไม่ขึ้น"; exit 1; }
    [ "$(stat -c %a $d/raksa/approver.sock)" = 600 ] || { echo "FAIL: approver.sock ต้อง 0600"; exit 1; }
    ask() { python3 -c "
import socket,sys
s=socket.socket(socket.AF_UNIX); s.connect(\"$d/raksa/broker.sock\"); s.sendall(sys.argv[1].encode()+b\"\\n\"); print(s.recv(999).decode().strip())" "$1"; }
    r1=$(ask "{\"op\":\"request\",\"action\":\"read\",\"resource\":\"$d/home/Documents\",\"ttl_s\":10}")
    r2=$(ask "{\"op\":\"portal_ask\",\"app_id\":\"org.evil.App\",\"title\":\"t\",\"body\":\"b\"}")
    kill $pid
    echo "$r1" | grep -q no_rule || { echo "FAIL: ไม่มีกฎต้องถูกปฏิเสธ: $r1"; exit 1; }
    echo "$r2" | grep -q not_portal || { echo "FAIL: ผู้เรียกที่ไม่ใช่ portal ต้องถูกปฏิเสธ: $r2"; exit 1; }
    grep -q "\"allowed\":false" $d/raksa/audit.jsonl 2>/dev/null || grep -q "\"allowed\":false" $d/raksa/*.jsonl || { echo "FAIL: audit ไม่มีรายการปฏิเสธ"; ls $d $d/raksa; exit 1; }
    echo "ok   broker ขึ้น ปฏิเสธตามค่าเริ่มต้น และบันทึก audit"
' || exit 1

# 3) xdg-desktop-portal ตัวจริงของภาพ ภายใต้ GNOME ต้องส่งคำถามสิทธิ์ (Access) มาที่ raksa · ดูจาก log ของ portal เอง ไม่ต้องมีจอ
#    ต้องมี dbus-run-session (ชั้นทดสอบของ VM ติดตั้งไว้ · broker-local.sh ติดตั้งให้) ไม่มี = ข้ามและบอกว่าข้าม
if command -v dbus-run-session >/dev/null 2>&1; then
    cat > /tmp/portal-route.sh <<'EOS'
rt=$(mktemp -d); chmod 700 "$rt"
export XDG_RUNTIME_DIR=$rt XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland G_MESSAGES_DEBUG=all
dbus-run-session -- bash -c '/usr/libexec/xdg-desktop-portal -r -v > "$0/p.log" 2>&1 & p=$!
    for i in $(seq 1 60); do grep -q "portal for org.freedesktop.impl.portal.Access" "$0/p.log" && break; sleep 0.25; done
    kill $p 2>/dev/null' "$rt"
grep -q "Using raksa.portal for org.freedesktop.impl.portal.Access" "$rt/p.log" || {
    echo "FAIL: GNOME ไม่ส่ง Access มาที่ raksa"; grep -E "Access|raksa|configuration" "$rt/p.log" | head -12; exit 1; }
EOS
    chmod 755 /tmp/portal-route.sh
    # ข้อความดีบักของ portal เยอะมาก: เก็บลงไฟล์ แล้วแสดงเฉพาะตอนล้ม
    runuser -u raksachk -- bash /tmp/portal-route.sh > /tmp/portal-route.out 2>&1 || { grep -E '^FAIL|XDP:' /tmp/portal-route.out | head -15; exit 1; }
    echo "ok   xdg-desktop-portal ภายใต้ GNOME เลือก raksa สำหรับ Access"
else
    echo "skip ไม่มี dbus-run-session: ไม่ได้ตรวจเส้นทาง portal"
fi
echo "broker=ok"
