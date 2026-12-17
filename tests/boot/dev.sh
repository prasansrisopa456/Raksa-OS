#!/bin/sh
# VM พัฒนาที่เปิดค้างไว้และเข้าด้วย SSH — ไม่ใช่ชุดทดสอบ
#   dev.sh up | dev.sh ssh '<คำสั่ง>' | dev.sh down
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
D="$ROOT/.cache/dev"
case ${1:-} in
up)
    mkdir -p "$D"
    docker build -q -t raksa-boot -f "$ROOT/tests/boot/Containerfile" "$ROOT/tests/boot" >/dev/null
    docker rm -f raksa-dev >/dev/null 2>&1 || true
    docker run -d --name raksa-dev -v "$ROOT:/src:ro" -v "$ROOT/.cache/boot:/cache" raksa-boot bash -c '
        set -e; W=/root/w; mkdir -p $W/tpm /root/.ssh
        ssh-keygen -q -t ed25519 -N "" -f /root/.ssh/id_ed25519
        butane --strict --files-dir /src /src/image/raksa.bu -o $W/raksa.ign
        butane --strict --files-dir /src /src/image/samba.bu -o $W/samba.ign
        butane --strict --files-dir /src /src/image/backup.bu -o $W/backup.ign
        butane --strict --files-dir /src /src/image/dav.bu -o $W/dav.ign
        printf "variant: fcos\nversion: 1.5.0\nignition: {config: {merge: [{local: raksa.ign}, {local: samba.ign}, {local: backup.ign}, {local: dav.ign}]}}\npasswd: {users: [{name: core, ssh_authorized_keys: [\"%s\"]}]}\n" "$(cat /root/.ssh/id_ed25519.pub)" > $W/dev.bu
        butane --strict --files-dir $W $W/dev.bu -o $W/dev.ign
        BASE=$(find /cache -name "fedora-coreos-*-qemu.x86_64.qcow2" | sort -V | tail -1)
        qemu-img create -q -f qcow2 -F qcow2 -b $BASE $W/disk.qcow2
        qemu-img create -q -f qcow2 $W/data.qcow2 10G
        qemu-img create -q -f qcow2 $W/backup.qcow2 10G
        FW=/usr/share/edk2/ovmf; cp $FW/OVMF_VARS_4M.secboot.qcow2 $W/vars.qcow2
        swtpm socket --tpm2 --tpmstate dir=$W/tpm --ctrl type=unixio,path=$W/tpm.sock --daemon
        exec qemu-system-x86_64 -machine q35,smm=on -accel tcg,thread=multi -cpu max -smp 6 -m 3072 -nographic \
          -global driver=cfi.pflash01,property=secure,value=on \
          -drive if=pflash,format=qcow2,unit=0,readonly=on,file=$FW/OVMF_CODE_4M.secboot.qcow2 \
          -drive if=pflash,format=qcow2,unit=1,file=$W/vars.qcow2 \
          -drive if=virtio,file=$W/disk.qcow2 \
          -drive if=none,id=data,format=qcow2,file=$W/data.qcow2 -device virtio-blk-pci,drive=data,serial=raksadata \
          -drive if=none,id=bak,format=qcow2,file=$W/backup.qcow2 -device virtio-blk-pci,drive=bak,serial=raksabackup \
          -nic user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:2222-:22 \
          -chardev socket,id=tpm,path=$W/tpm.sock -tpmdev emulator,id=tpm0,chardev=tpm -device tpm-tis,tpmdev=tpm0 \
          -fw_cfg name=opt/com.coreos/config,file=$W/dev.ign -monitor none -serial file:$W/serial.log
    ' >/dev/null
    ;;
ssh)
    shift
    docker exec -i raksa-dev ssh -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=10 core@127.0.0.1 "$@"
    ;;
down) docker rm -f raksa-dev >/dev/null ;;
*) echo "usage: dev.sh up | ssh '<cmd>' | down" >&2; exit 2 ;;
esac
