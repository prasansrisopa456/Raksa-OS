#!/bin/bash
# ใช้บริการปฏิทินจาก container อื่น และตรวจการกัก · ต้องรันด้วย root บน VM · ผลบรรทัดเดียว
set -u
ip=$(podman inspect raksa-dav --format '{{.NetworkSettings.Networks.podman.IPAddress}}')
gw=$(podman inspect raksa-dav --format '{{.NetworkSettings.Networks.podman.Gateway}}')
pw=$(cat /etc/raksa/dav/password)
cert=$(cat /etc/raksa/dav/cert.pem)
# ตรวจใบรับรองจริง (ไม่ใช้ -k) · ส่งรหัสผ่าน env ไม่ใช่ argument ของ podman
req() { # user:pass method path [ข้อมูล]
    AUTH=$1 CERT=$cert BODY=${4:-} podman run --rm -e AUTH -e CERT -e BODY --entrypoint sh localhost/raksa-dav -c '
        echo "$CERT" > /tmp/ca.pem
        printf "%s" "$BODY" | curl -s --max-time 20 --cacert /tmp/ca.pem --resolve raksa.local:5232:'"$ip"' \
            -u "$AUTH" -X '"$2"' --data-binary @- -H "Content-Type: text/calendar" -w "\n%{http_code}" https://raksa.local:5232'"$3"
}
ics=$'BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:raksa-test\r\nBEGIN:VEVENT\r\nUID:t1\r\nDTSTAMP:20261217T000000Z\r\nDTSTART:20261218T000000Z\r\nSUMMARY:raksa-event\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n'
req "raksa:$pw" MKCALENDAR /raksa/cal/ >/dev/null
req "raksa:$pw" PUT /raksa/cal/t1.ics "$ics" >/dev/null
event=fail anon=allowed wrong=allowed out=ALLOWED
req "raksa:$pw" GET /raksa/cal/t1.ics | grep -q raksa-event && event=ok
[ "$(req ':' GET /raksa/cal/t1.ics | tail -1)" = 401 ] && anon=denied
[ "$(req 'raksa:wrong' GET /raksa/cal/t1.ics | tail -1)" = 401 ] && wrong=denied
podman exec raksa-dav timeout 5 python3 -c "import socket; socket.create_connection(('$gw', 22), 3)" 2>/dev/null || out=denied
label=$(podman inspect raksa-dav --format '{{.ProcessLabel}}' | cut -d: -f3)
echo "event=$event anon=$anon wrongpw=$wrong label=$label out=$out"
