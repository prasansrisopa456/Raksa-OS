#!/bin/bash
# จำลองเครื่องอื่นด้วย network namespace แล้วลองต่อเข้ามา — ต้องรันด้วย root บน VM ที่ Samba ทำงานอยู่
# ผลบรรทัดเดียว: lan445 ต้อง open ที่เหลือต้อง blocked
set -u
cleanup() {
    ip netns del peer 2>/dev/null
    ip link del veth-host 2>/dev/null
    podman rm -f raksa-probe >/dev/null 2>&1
    systemctl stop raksa-probe.socket raksa-probe.service >/dev/null 2>&1
}
cleanup
trap cleanup EXIT

ip netns add peer
ip link add veth-host type veth peer name veth-peer
ip link set veth-peer netns peer
ip addr add 192.168.77.1/24 dev veth-host
ip addr add 198.51.100.1/24 dev veth-host
ip link set veth-host up
ip -n peer addr add 192.168.77.2/24 dev veth-peer
ip -n peer addr add 198.51.100.2/24 dev veth-peer
ip -n peer link set veth-peer up
ip -n peer route add default via 192.168.77.1

# ตัวฟังบนเครื่องเอง (ทาง input) และ container ที่ publish พอร์ตซึ่งไม่ได้อนุญาต (ทาง forward)
systemd-run -q --unit=raksa-probe --socket-property=ListenStream=8080 /usr/bin/sleep 60
podman run -d --name raksa-probe -p 8081:9000 --entrypoint /usr/sbin/smbd localhost/raksa-samba \
    --foreground --no-process-group -p 9000 >/dev/null
sleep 8

try() { # ต้นทาง ปลายทาง พอร์ต
    if ip netns exec peer timeout 4 bash -c "exec 3<>/dev/tcp/$2/$3" 2>/dev/null; then echo open; else echo blocked; fi
}
echo "lan445=$(try lan 192.168.77.1 445) lan8080=$(try lan 192.168.77.1 8080) lan8081=$(try lan 192.168.77.1 8081) wan445=$(try wan 198.51.100.1 445) lan5232=$(try lan 192.168.77.1 5232) wan5232=$(try wan 198.51.100.1 5232)"
