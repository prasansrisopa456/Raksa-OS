#!/bin/bash
# client SMB ใน container แยก (เหมือนเครื่องอื่น) — ใช้: client.sh '<คำสั่ง smbclient>' [anon]
ip=$(podman inspect raksa-samba --format '{{.NetworkSettings.Networks.podman.IPAddress}}')
auth=(-N)
[ "${2:-}" = anon ] || auth=(-U "tm%$(cat /etc/raksa/smb-password)")
exec podman run --rm --entrypoint smbclient localhost/raksa-samba "//$ip/timemachine" "${auth[@]}" -c "$1"
