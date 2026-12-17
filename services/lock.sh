#!/bin/sh
# สร้าง rpms.lock ใหม่ (ใช้เมื่อต้องการรับอัปเดตความปลอดภัย แล้วทดสอบและ commit)
# ฐาน image อ่านจาก Containerfile
# ความเชื่อถือ: ตรวจลายเซ็น Fedora ที่นี่ → ล็อกไฟล์บน koji (เก็บถาวร แต่อาจไม่มีลายเซ็น)
# เฉพาะเมื่อ header digest ตรงกับฉบับที่ตรวจแล้ว · ตอนสร้าง image ตรวจ checksum ตาม lock
set -eu
# ใช้: lock.sh <โฟลเดอร์บริการ> <แพ็กเกจ>...
DIR=$(cd "$1" && pwd)
shift
BASE=$(sed -n 's/^FROM //p' "$DIR/Containerfile")
docker run --rm --platform linux/amd64 -e PKGS="$*" -v "$DIR:/out" "$BASE" sh -ceu '
    dnf -y -q install --setopt=install_weak_deps=False --setopt=keepcache=true $PKGS >/dev/null
    for k in /etc/pki/rpm-gpg/RPM-GPG-KEY-fedora-4[1-4]-primary; do rpmkeys --import "$k"; done
    : > /tmp/lock
    for f in $(find /var/cache/libdnf5 -name "*.rpm" | sort); do
        rpmkeys -K "$f" | grep -q "signatures OK" || { echo "ลายเซ็นไม่ผ่าน: $f" >&2; exit 1; }
        src=$(rpm -qp --qf "%{SOURCERPM}" "$f"); src=${src%.src.rpm}
        arch=$(rpm -qp --qf "%{ARCH}" "$f")
        rel=${src##*-}; nv=${src%-*}; ver=${nv##*-}; name=${nv%-*}
        url=https://kojipkgs.fedoraproject.org/packages/$name/$ver/$rel/$arch/${f##*/}
        curl -sSfL -o /tmp/k.rpm "$url"
        [ "$(rpm -qp --qf "%{SHA256HEADER}" /tmp/k.rpm)" = "$(rpm -qp --qf "%{SHA256HEADER}" "$f")" ] \
            && rpmkeys -K --nosignature /tmp/k.rpm >/dev/null \
            || { echo "เนื้อหาไม่ตรง: $url" >&2; exit 1; }
        echo "$(sha256sum /tmp/k.rpm | cut -d" " -f1) $url" >> /tmp/lock
    done
    cp /tmp/lock /out/rpms.lock
' >/dev/null
echo "$(wc -l < "$DIR/rpms.lock") แพ็กเกจ"
