#!/bin/bash
# รันเป็น root บนระบบที่ลง TextEditor แล้ว (แอปที่ประกาศขอ filesystems=host)
# พิมพ์ confined เมื่อ: ค่ากลางกันไฟล์ไว้ได้ · ถอดค่ากลางแล้วอ่านได้ (ตัวเทียบ) · ผู้ใช้เปิดคืนเองได้
set -u
APP=org.gnome.TextEditor
GLOBAL=/var/lib/flatpak/overrides/global
id raksatest >/dev/null 2>&1 || useradd -m raksatest
home=$(getent passwd raksatest | cut -d: -f6)
rt=/run/raksatest
install -d -m 700 -o raksatest -g raksatest "$rt"
echo canary > "$home/canary"
chown raksatest: "$home/canary"
# อ่านไฟล์จากใน sandbox · อาร์กิวเมนต์ = ตัวเลือกเพิ่มของ flatpak run
peek() {
    runuser -u raksatest -- env HOME="$home" XDG_RUNTIME_DIR="$rt" dbus-run-session -- \
        flatpak run "$@" --command=cat "$APP" "$home/canary" 2>"$rt/err"
}
runs() { runuser -u raksatest -- env HOME="$home" XDG_RUNTIME_DIR="$rt" dbus-run-session -- flatpak run --command=true "$APP" 2>"$rt/err"; }

# แอปต้องเปิดได้จริงก่อน ไม่งั้น "อ่านไม่ได้" ไม่มีความหมาย
runs || { echo "no-sandbox"; cat "$rt/err" >&2; exit 1; }
[ "$(peek)" = canary ] && { echo "leak"; exit 1; }
[ "$(peek --filesystem=home)" = canary ] || { echo "grant-broken"; exit 1; }
mv "$GLOBAL" "$GLOBAL.off"
control=$(peek)
mv "$GLOBAL.off" "$GLOBAL"
[ "$control" = canary ] || { echo "control-failed"; exit 1; }
echo confined
