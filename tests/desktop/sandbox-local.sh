#!/bin/sh
# ทดสอบค่าปิดสิทธิ์บนเครื่องพัฒนา: Flatpak จริงจาก Flathub ใน container สถาปัตยกรรมของเครื่องเอง
# (bwrap ใช้ไม่ได้ใต้ตัวจำลอง CPU จึงไม่ใช้ภาพเดสก์ท็อป x86)
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
docker run --rm --privileged -v "$ROOT:/src:ro" fedora:43 sh -ceu '
    dnf -q -y install flatpak dbus-daemon util-linux shadow-utils >/dev/null
    mkdir -p /etc/flatpak/remotes.d /var/lib/flatpak/overrides /usr/share/raksa
    cp /src/image/desktop/flathub.flatpakrepo /etc/flatpak/remotes.d/
    flatpak install --system -y --noninteractive flathub org.gnome.TextEditor//stable >/dev/null 2>&1
    cp /src/image/desktop/flatpak-override /usr/share/raksa/
    cp /src/image/desktop/raksa-flatpak.conf /tmp/ && systemd-tmpfiles --create /tmp/raksa-flatpak.conf
    r=$(bash /src/tests/desktop/sandbox.sh); echo "sandbox=$r"; [ "$r" = confined ]'
