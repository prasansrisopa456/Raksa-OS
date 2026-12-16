#!/bin/bash
# รันใน container (ดู test.sh): ติดตั้ง raksa-demo เป็นแอป Flatpak สองตัว แล้วให้ผู้ใช้ธรรมดารัน
set -euo pipefail
BIN=/cache/target/debug

for app in org.raksa.Demo org.raksa.Other; do
    flatpak build-init "/tmp/$app" $app org.freedesktop.Platform org.freedesktop.Platform 25.08
    install -D -m755 $BIN/raksa-demo "/tmp/$app/files/bin/raksa-demo"
    flatpak build-finish "/tmp/$app" --command=raksa-demo >/dev/null
    flatpak build-export /tmp/repo "/tmp/$app" >/dev/null
    flatpak remote-add --if-not-exists --no-gpg-verify local /tmp/repo
    flatpak install -y --noninteractive local $app >/dev/null
done

mkdir -p /tmp/t/{data,secret,sock} /run/user/1000
echo hello > /tmp/t/data/a.txt
echo top-secret > /tmp/t/secret/s.txt
cat > /tmp/t/policy.toml <<P
[[rule]]
uid = 1000
app = "flatpak:org.raksa.Demo"
action = "read"
resource = "/tmp/t/data"
max_ttl_s = 60
P
chown -R tester /tmp/t /run/user/1000
chmod 700 /run/user/1000

cat > /tmp/t/as-user.sh <<'P'
set -euo pipefail
export XDG_RUNTIME_DIR=/run/user/1000
/cache/target/debug/raksa-broker /tmp/t/policy.toml /tmp/t/audit.jsonl /tmp/t/sock/broker.sock &
sleep 1
check() { # ชื่อ, แอป, โฟลเดอร์, ไฟล์, ผลที่ต้องได้
    got=$(flatpak run --filesystem=/tmp/t/sock "$2" /tmp/t/sock/broker.sock "/tmp/t/$3" "$4" 2>&1 | tr '\n' ' ')
    if [ "$got" = "$5 " ]; then echo "ok   $1"; else echo "FAIL $1: $got"; exit 1; fi
}
check "อ่านโฟลเดอร์ที่ได้สิทธิ์" org.raksa.Demo data a.txt "direct=blocked open=ok content=hello"
check "โฟลเดอร์อื่นถูกปฏิเสธ" org.raksa.Demo secret s.txt "direct=blocked request=no_rule"
check "แอปอื่นถูกปฏิเสธ" org.raksa.Other data a.txt "direct=blocked request=no_rule"
grep -q '"allowed":true,"app":"flatpak:org.raksa.Demo"' /tmp/t/audit.jsonl
grep -q '"allowed":false,"app":"flatpak:org.raksa.Other"' /tmp/t/audit.jsonl
echo "ok   audit log มีทั้งอนุญาตและปฏิเสธ"
kill %1
P
su tester -c 'bash /tmp/t/as-user.sh'
