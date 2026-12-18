#!/bin/bash
# รอหน้า login ของ GNOME แล้วรายงานผล
gdm=fail
for _ in $(seq 1 180); do
    loginctl list-sessions --no-legend 2>/dev/null | grep -q greeter && systemctl is-active -q gdm && gdm=ok && break
    sleep 5
done
sb=$(od -An -t u1 /sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c 2>/dev/null | awk '{print $NF}')
fw=missing
nft list chain inet raksa input 2>/dev/null | grep -q 'policy drop' && fw=drop
tpm=no
[ -c /dev/tpm0 ] && tpm=yes
# โปรแกรมเริ่มต้นโหลดจาก Flathub ตอนบูตครั้งแรก: รอจนครบ
want=$(sed -n 's/^\[Flatpak Preinstall \(.*\)\]$/\1/p' /usr/share/flatpak/preinstall.d/raksa.preinstall)
total=$(echo "$want" | wc -l)
count() { n=0; for a in $want; do flatpak info --system "$a" >/dev/null 2>&1 && n=$((n+1)); done; echo $n; }
for _ in $(seq 1 180); do
    [ "$(count)" = "$total" ] && break
    sleep 10
done
# ต้องมีร้านเดียว คือ Flathub ชุด verified
store=$(flatpak remotes --system --columns=name,subset | tr -s ' \t\n' ':')
sandbox=$(/usr/bin/raksa-sandbox 2>/run/raksa-sandbox.err | tail -1)
# ตัวควบคุมสิทธิ์: ไบนารี/ไลบรารี/ไฟล์ติดตั้ง + รันตามยูนิตจริง · แล้วดูบริการระดับผู้ใช้ที่ systemd เปิดเอง (linger = ไม่ต้อง login)
broker=$(/usr/bin/raksa-broker-check 2>/run/raksa-broker.err | tail -1)
broker=${broker#broker=}
uid=$(id -u raksatest)
loginctl enable-linger raksatest
systemctl start "user@$uid.service"
user_sh() { runuser -u raksatest -- env XDG_RUNTIME_DIR="/run/user/$uid" DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" "$@"; }
for _ in $(seq 1 60); do [ -S "/run/user/$uid/raksa/broker.sock" ] && break; sleep 1; done
brokersvc=$(user_sh systemctl --user is-active raksa-broker.service 2>&1 | tail -1)
echo "RAKSA-CHECK selinux=$(getenforce) secureboot=${sb:-none} tpm=$tpm gdm=$gdm firewall=$fw apps=$(count)/$total store=${store%:} sandbox=${sandbox:-none} broker=${broker:-none} brokersvc=${brokersvc:-none}" > /dev/ttyS0
[ "$sandbox" = confined ] || tail -20 /run/raksa-sandbox.err > /dev/ttyS0
[ "$broker" = ok ] || tail -20 /run/raksa-broker.err > /dev/ttyS0
[ "$brokersvc" = active ] || user_sh journalctl --user -u raksa-broker.service -n 20 --no-pager > /dev/ttyS0 2>&1
[ "$(count)" = "$total" ] || journalctl -b -u raksa-preinstall -n 20 --no-pager > /dev/ttyS0
[ "$gdm" = ok ] || journalctl -b -u gdm -n 30 --no-pager > /dev/ttyS0
