#!/bin/bash
# รันใน container: บูตดิสก์ที่ติดตั้งแล้ว (Secure Boot + vTPM) และตรวจบรรทัด RAKSA-CHECK
set -euo pipefail
FW=/usr/share/edk2/ovmf
W=$(mktemp -d); mkdir "$W/tpm"
cp "$FW/OVMF_VARS_4M.secboot.qcow2" "$W/vars.qcow2"
qemu-img create -q -f qcow2 -F raw -b /out/disk.raw "$W/disk.qcow2"
swtpm socket --tpm2 --tpmstate dir="$W/tpm" --ctrl type=unixio,path="$W/tpm.sock" --daemon
ACCEL=(-accel tcg,thread=multi -cpu max)
[ -w /dev/kvm ] && ACCEL=(-accel kvm -cpu host)
# ลบ log เก่า ไม่งั้น QEMU ที่เปิดไม่ขึ้นจะได้ผลของรอบก่อนมาแทน
rm -f /cache/serial.log
timeout "${BOOT_TIMEOUT:-3600}" qemu-system-x86_64 -machine q35,smm=on "${ACCEL[@]}" -smp 6 -m 4096 \
    -display none -vga virtio \
    -global driver=cfi.pflash01,property=secure,value=on \
    -drive if=pflash,format=qcow2,unit=0,readonly=on,file="$FW/OVMF_CODE_4M.secboot.qcow2" \
    -drive if=pflash,format=qcow2,unit=1,file="$W/vars.qcow2" \
    -drive if=virtio,file="$W/disk.qcow2" -nic user,model=virtio-net-pci \
    -chardev socket,id=tpm,path="$W/tpm.sock" -tpmdev emulator,id=tpm0,chardev=tpm -device tpm-tis,tpmdev=tpm0 \
    -monitor none -serial file:/cache/serial.log || echo "qemu exited with $?"
RESULT=$(grep -a -o 'RAKSA-CHECK .*' /cache/serial.log | tr -d '\r' | tail -1 || true)
echo "${RESULT:-no RAKSA-CHECK line}"
if [ "$RESULT" = "RAKSA-CHECK selinux=Enforcing secureboot=1 tpm=yes gdm=ok firewall=drop apps=9/9 store=flathub:verified sandbox=confined broker=ok brokersvc=active" ]; then
    echo PASS
else
    echo FAIL; tail -40 /cache/serial.log; exit 1
fi
