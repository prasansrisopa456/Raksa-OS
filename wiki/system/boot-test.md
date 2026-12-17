# ภาพระบบและบูตทดสอบ

- `image/raksa.bu` ค่าตั้งของภาพจริง · `tests/boot/check.bu` เพิ่มเฉพาะหน่วยรายงานผลตอนทดสอบ
- `tests/boot/run.sh` → container → `boot.sh` → QEMU (q35 + SMM, OVMF secboot, swtpm) อ่านบรรทัด `RAKSA-CHECK` จาก serial

## กับดัก

- `semodule` ไม่รอ lock: หน่วยใหม่ต้องใช้ `flock /run/raksa-semodule.lock` · `Requires=` ทำงานแม้ `ConditionPathExists` ของบริการไม่ผ่าน
- Fedora `/usr/bin/radicale` ยอมรันเฉพาะผู้ใช้ `radicale` ใช้ `python3 -m radicale`
- VM พัฒนาเข้าด้วย SSH: `tests/boot/dev.sh up|ssh|down` — อย่าแก้สคริปต์ขณะมันกำลังรัน
- podman publish พอร์ตผ่าน hook forward ไม่ใช่ input · ห้าม `flush ruleset` (ลบกฎ podman)
- นโยบาย `raksa_samba` ห้าม connect ทุกอย่าง: client ทดสอบต้องอยู่คนละ container
- smbd ตัวที่สองต้องแยก pid/lock directory ไม่งั้นการทดสอบ "ฟังไม่ได้" ผ่านเพราะชนกันเอง
- ชุด `samba`: `tests/boot/run.sh samba` (บน Mac ARM ประมาณ 35 นาที)
- CoreOS มี AVC denial ของ `coreos-sshd-gen` ตอนบูตอยู่แล้ว ตัวตรวจต้องกรองเฉพาะของบริการ และใช้ `journalctl -o cat` เพราะชื่อเครื่อง `raksa` อยู่ในทุกบรรทัด
- container `ReadOnly=true`: mount ไฟล์ใต้ `/run/secrets` ไม่ได้ · tmpfs ที่ `/var/lib/samba` ทับโฟลเดอร์ `private`
- ลองค่าตั้ง container ด้วย Docker ก่อน เร็วกว่าบูต VM มาก
- บูตแรก UEFI สร้างรายการบูตแล้วรีเซ็ตเครื่องเอง ห้ามใส่ `-no-reboot`
- Secure Boot ต้องใช้ x86_64: firmware aarch64 ของ Fedora ไม่มีกุญแจฝังมา
- บน Mac ARM จำลอง CPU (TCG) จึงช้ากว่า CI ที่มี KVM
- ภาพฐานตามสาย `stable` ล่าสุดตอนดาวน์โหลดครั้งแรก แล้วใช้ตัวที่อยู่ใน `.cache/boot/` ต่อ (ลบไฟล์เพื่อโหลดใหม่) · CI โหลดใหม่ทุกครั้ง

_อัปเดต: 2026-12-17_
