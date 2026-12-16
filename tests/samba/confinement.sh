#!/bin/bash
# สิ่งที่ Samba ที่ถูกเจาะต้องทำไม่ได้ — ใช้ root บน VM · ผลบรรทัดเดียว ต้อง denied ทั้งหมด
out=denied listen=denied
ip=$(podman inspect raksa-samba --format '{{.NetworkSettings.Networks.podman.Gateway}}')
podman exec raksa-samba timeout 5 bash -c "exec 3<>/dev/tcp/$ip/22" 2>/dev/null && out=ALLOWED
# smbd ตัวที่สองบนพอร์ตอื่น: ฟังได้สำเร็จจะค้างจนโดน timeout (124)
# แยก pid/lock directory ไม่ให้ชนกับ smbd ตัวจริง
podman exec raksa-samba sh -c 'mkdir -p /tmp/p && timeout 8 smbd --foreground --no-process-group -p 9999 --option="pid directory=/tmp/p" --option="lock directory=/tmp/p" --option="state directory=/tmp/p" --option="cache directory=/tmp/p"' >/dev/null 2>&1
[ $? = 124 ] && listen=ALLOWED
label=$(podman inspect raksa-samba --format '{{.ProcessLabel}}' | cut -d: -f3)
echo "label=$label out=$out listen=$listen"
