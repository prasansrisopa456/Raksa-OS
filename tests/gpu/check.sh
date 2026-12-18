#!/bin/bash
# รันในภาพ raksa-nvidia (ดู build.sh) · /cert.der = ใบรับรองที่ใช้เซ็นโมดูลตอนสร้าง
# ตรวจได้เท่าที่ไม่มีการ์ด: โมดูลถูกสร้างและเซ็นถูก ไลบรารีครบ ไม่มีกุญแจหลง · ยังไม่ได้ตรวจกับ GPU จริง
want=580.196.07
kver=$(ls /usr/lib/modules | head -1)
fail=()
ko=$(find "/usr/lib/modules/$kver" -name 'nvidia.ko*' | head -1)
[ -n "$ko" ] || { echo "RAKSA-GPU module=missing"; exit 1; }
tmp=$(mktemp -d)
case $ko in *.xz) xz -dc "$ko" > "$tmp/nvidia.ko" ;; *.zst) zstd -dc "$ko" > "$tmp/nvidia.ko" ;; *.gz) gzip -dc "$ko" > "$tmp/nvidia.ko" ;; *) cp "$ko" "$tmp/nvidia.ko" ;; esac
info() { modinfo -F "$1" "$tmp/nvidia.ko" 2>/dev/null | head -1; }

[ "$(info version)" = "$want" ] || fail+=("version=$(info version)")
info vermagic | grep -q "^$kver " || fail+=("vermagic=$(info vermagic)")
# เซ็นด้วยกุญแจที่ส่งเข้ามา: โมดูลเซ็นแบบ PKCS#7 ซึ่ง modinfo แสดง sig_key เป็น "เลขซีเรียลของใบรับรอง" (ไม่ใช่ SKI)
[ "$(info signer)" = "raksa-test-modsign" ] || fail+=("signer=$(info signer)")
serial=$(openssl x509 -inform DER -in /cert.der -noout -serial | sed 's/^serial=//' | fold -w2 | paste -sd: -)
[ "$(info sig_key | tr -d ' ')" = "$serial" ] || fail+=("sig_key=$(info sig_key)/want=$serial")
# โมดูล proprietary เท่านั้น (Volta ใช้โมดูลเปิดไม่ได้)
[ "$(info license)" = NVIDIA ] || fail+=("license=$(info license)")

# ไดรเวอร์สาขานี้ประกาศว่ารองรับ Tesla V100 (รหัส PCI 1DB4 = V100 PCIe 16GB) · เอกสารไม่ได้ลงในภาพ จึงโหลดมาอ่านชั่วคราว
docs=$(mktemp -d)
if (cd "$docs" && dnf -q download xorg-x11-drv-nvidia-580xx >/dev/null 2>&1 && rpm2archive ./*.rpm | tar -xzO --wildcards '*supportedchips.html' > chips.html 2>/dev/null) \
    && grep -q '1DB4' "$docs/chips.html" && grep -q 'V100' "$docs/chips.html"; then :; else fail+=("v100-not-in-supported-chips"); fi

[ -e "/usr/lib64/libcuda.so.$want" ] || fail+=("libcuda")
[ -x /usr/bin/nvidia-smi ] && ! ldd /usr/bin/nvidia-smi | grep -q 'not found' || fail+=("nvidia-smi")
[ -x /usr/bin/nvidia-ctk ] || fail+=("nvidia-ctk")
grep -q 'modprobe.blacklist=nouveau' /usr/lib/bootc/kargs.d/10-raksa-nvidia.toml || fail+=("nouveau")
# systemctl enable ในภาพเขียนลิงก์ไว้ใน /etc/systemd/system
[ -e /etc/systemd/system/multi-user.target.wants/raksa-nvidia-cdi.service ] || [ -e /usr/lib/systemd/system/multi-user.target.wants/raksa-nvidia-cdi.service ] || fail+=("cdi-service")

# ไม่เหลือกุญแจลับ เครื่องมือคอมไพล์ และซอร์สในภาพ
[ -z "$(find / -xdev \( -name 'private_key*' -o -name '*.priv' \) 2>/dev/null)" ] || fail+=("key-left")
rpm -q akmod-nvidia-580xx kernel-devel >/dev/null 2>&1 && fail+=("build-tools-left")

if [ ${#fail[@]} = 0 ]; then
    echo "RAKSA-GPU driver=$want kernel=$kver signed=ok proprietary=ok v100=listed cuda=ok keys=clean"
else
    echo "RAKSA-GPU FAIL: ${fail[*]}"; exit 1
fi
