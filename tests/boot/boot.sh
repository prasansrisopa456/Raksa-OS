#!/bin/bash
# รันใน container (ดู run.sh): บูตภาพระบบใน QEMU แล้วตรวจ SELinux, Secure Boot, TPM
set -euo pipefail

FW=/usr/share/edk2/ovmf
CODE=${OVMF_CODE:-$FW/OVMF_CODE_4M.secboot.qcow2}
VARS=${OVMF_VARS:-$FW/OVMF_VARS_4M.secboot.qcow2}
WORK=$(mktemp -d)

butane --strict /src/image/raksa.bu -o "$WORK/raksa.ign"
butane --strict --files-dir "$WORK" /src/tests/boot/check.bu -o "$WORK/check.ign"

# coreos-installer ตรวจลายเซ็น GPG ของภาพที่ดาวน์โหลดให้
BASE=$(find /cache -name 'fedora-coreos-*-qemu.x86_64.qcow2' | sort -V | tail -1)
if [ -z "$BASE" ]; then
    BASE=$(coreos-installer download -s stable -a x86_64 -p qemu -f qcow2.xz --decompress -C /cache)
fi
echo "base image: $(basename "$BASE")"
qemu-img create -q -f qcow2 -F qcow2 -b "$BASE" "$WORK/disk.qcow2"
cp "$VARS" "$WORK/vars.qcow2"

mkdir "$WORK/tpm"
swtpm socket --tpm2 --tpmstate dir="$WORK/tpm" --ctrl type=unixio,path="$WORK/tpm.sock" --daemon

ACCEL=(-accel tcg,thread=multi -cpu max)
[ -w /dev/kvm ] && ACCEL=(-accel kvm -cpu host)

timeout "${BOOT_TIMEOUT:-1500}" qemu-system-x86_64 \
    -machine q35,smm=on "${ACCEL[@]}" -smp 4 -m 3072 -nographic \
    -global driver=cfi.pflash01,property=secure,value=on \
    -drive if=pflash,format=qcow2,unit=0,readonly=on,file="$CODE" \
    -drive if=pflash,format=qcow2,unit=1,file="$WORK/vars.qcow2" \
    -drive if=virtio,file="$WORK/disk.qcow2" \
    -nic user,model=virtio-net-pci \
    -chardev socket,id=tpm,path="$WORK/tpm.sock" -tpmdev emulator,id=tpm0,chardev=tpm -device tpm-tis,tpmdev=tpm0 \
    -fw_cfg name=opt/com.coreos/config,file="$WORK/check.ign" \
    -monitor none -serial file:/cache/serial.log || echo "qemu exited with $?"

RESULT=$(grep -a -o 'RAKSA-CHECK .*' /cache/serial.log | tr -d '\r' | tail -1 || true)
echo "${RESULT:-no RAKSA-CHECK line}"
if [ "$RESULT" = "RAKSA-CHECK selinux=Enforcing secureboot=1 tpm=yes host=raksa" ]; then
    echo PASS
else
    echo "FAIL (ดู serial log)"
    tail -40 /cache/serial.log
    exit 1
fi
