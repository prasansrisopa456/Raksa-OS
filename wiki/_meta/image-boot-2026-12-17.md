# เริ่มแผนลงมือข้อ 1-3 (2026-12-17)

- **สาเหตุ:** เจ้าของสั่งเริ่มทำตามเอกสารออกแบบ
- **สิ่งที่แก้:** `LICENSE`, โฟลเดอร์ตามหัวข้อ "โครงสร้าง repo", `image/`, `tests/boot/`, `.github/workflows/boot.yml`, บันทึกการตัดสินใจ
- **ผลทดสอบ (เครื่อง dev, TCG):**
  - Fedora CoreOS 45.20261118.3.1: `selinux=Enforcing secureboot=1 tpm=yes` → PASS
  - firmware ที่ไม่มี Secure Boot: `secureboot=none` → FAIL ตามที่ควร
- **ยังไม่ได้พิสูจน์:** workflow บน GitHub ยังไม่เคยรัน (ยังไม่ push) จึงยังไม่ถือว่าข้อ 3 เสร็จ
- **ยังไม่ได้ทำ:** เซนไอเมจเอง, attestation (เกณฑ์ของเฟส 1), ค้นเครื่องหมายการค้า/โดเมน
- **ถัดไป:** ข้อ 4 ต้นแบบ broker (Rust)
- **สถานะ:** commit และ push แล้ว

_อัปเดต: 2026-12-17_
