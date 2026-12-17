#!/bin/bash
# รันใน container (ดู run.sh): บูตภาพระบบใน QEMU แล้วตรวจผลจากบรรทัด RAKSA-CHECK
# ชุดทดสอบ: boot (ค่าเริ่มต้น) = SELinux, Secure Boot, TPM · samba = บริการแชร์ไฟล์
set -euo pipefail

FW=/usr/share/edk2/ovmf
CODE=${OVMF_CODE:-$FW/OVMF_CODE_4M.secboot.qcow2}
VARS=${OVMF_VARS:-$FW/OVMF_VARS_4M.secboot.qcow2}
WORK=$(mktemp -d)
SUITE=${1:-boot}
DATA_DISK=()
case $SUITE in
    boot) EXPECT="RAKSA-CHECK selinux=Enforcing secureboot=1 tpm=yes host=raksa" ;;
    samba) EXPECT="RAKSA-CHECK selinux=Enforcing auth=ok anon=denied snapshot=restored backup=restored mdns=found avc=0 lan445=open lan8080=blocked lan8081=blocked wan445=blocked lan5232=open wan5232=blocked label=raksa_samba.process out=denied listen=denied dav: event=ok anon=denied wrongpw=denied label=raksa_dav.process out=denied davbackup=ok luks=ok reboot-unlock=ok recovery=ok seal=pcr7" ;;
    *) echo "ไม่รู้จักชุดทดสอบ: $SUITE" >&2; exit 2 ;;
esac

butane --strict --files-dir /src /src/image/raksa.bu -o "$WORK/raksa.ign"
if [ "$SUITE" = samba ]; then
    butane --strict --files-dir /src /src/image/samba.bu -o "$WORK/samba.ign"
    butane --strict --files-dir /src /src/image/backup.bu -o "$WORK/backup.ign"
    butane --strict --files-dir /src /src/image/dav.bu -o "$WORK/dav.ign"
    qemu-img create -q -f qcow2 "$WORK/data.qcow2" 10G
    qemu-img create -q -f qcow2 "$WORK/backup.qcow2" 10G
    DATA_DISK=(-drive if=none,id=data,format=qcow2,file="$WORK/data.qcow2" -device virtio-blk-pci,drive=data,serial=raksadata
        -drive if=none,id=bak,format=qcow2,file="$WORK/backup.qcow2" -device virtio-blk-pci,drive=bak,serial=raksabackup)
fi
cp /src/tests/"$SUITE"/*.sh "$WORK/" 2>/dev/null || true
butane --strict --files-dir "$WORK" "/src/tests/$SUITE/check.bu" -o "$WORK/check.ign"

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

timeout "${BOOT_TIMEOUT:-2400}" qemu-system-x86_64 \
    -machine q35,smm=on "${ACCEL[@]}" -smp 4 -m 3072 -nographic \
    -global driver=cfi.pflash01,property=secure,value=on \
    -drive if=pflash,format=qcow2,unit=0,readonly=on,file="$CODE" \
    -drive if=pflash,format=qcow2,unit=1,file="$WORK/vars.qcow2" \
    -drive if=virtio,file="$WORK/disk.qcow2" "${DATA_DISK[@]}" \
    -nic user,model=virtio-net-pci \
    -chardev socket,id=tpm,path="$WORK/tpm.sock" -tpmdev emulator,id=tpm0,chardev=tpm -device tpm-tis,tpmdev=tpm0 \
    -fw_cfg name=opt/com.coreos/config,file="$WORK/check.ign" \
    -monitor none -serial file:/cache/serial.log || echo "qemu exited with $?"

RESULT=$(grep -a -o 'RAKSA-CHECK .*' /cache/serial.log | tr -d '\r' | tail -1 || true)
echo "${RESULT:-no RAKSA-CHECK line}"
if [ "$RESULT" = "$EXPECT" ]; then
    echo PASS
else
    echo "FAIL (ดู serial log)"
    tail -40 /cache/serial.log
    exit 1
fi
