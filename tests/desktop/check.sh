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
echo "RAKSA-CHECK selinux=$(getenforce) secureboot=${sb:-none} tpm=$tpm gdm=$gdm firewall=$fw" > /dev/ttyS0
[ "$gdm" = ok ] || journalctl -b -u gdm -n 30 --no-pager > /dev/ttyS0
