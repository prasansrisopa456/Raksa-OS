# ภาพระบบและบูตทดสอบ

- `image/raksa.bu` ค่าตั้งของภาพจริง · `tests/boot/check.bu` เพิ่มเฉพาะหน่วยรายงานผลตอนทดสอบ
- `tests/boot/run.sh` → container → `boot.sh` → QEMU (q35 + SMM, OVMF secboot, swtpm) อ่านบรรทัด `RAKSA-CHECK` จาก serial

## กับดัก

- บูตแรก UEFI สร้างรายการบูตแล้วรีเซ็ตเครื่องเอง ห้ามใส่ `-no-reboot`
- Secure Boot ต้องใช้ x86_64: firmware aarch64 ของ Fedora ไม่มีกุญแจฝังมา
- บน Mac ARM จำลอง CPU (TCG) จึงช้ากว่า CI ที่มี KVM
- ภาพฐานตามสาย `stable` ล่าสุดตอนดาวน์โหลดครั้งแรก แล้วใช้ตัวที่อยู่ใน `.cache/boot/` ต่อ (ลบไฟล์เพื่อโหลดใหม่) · CI โหลดใหม่ทุกครั้ง

_อัปเดต: 2026-12-17_
