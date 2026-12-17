# เดสก์ท็อปเฟส 1: ภาพ GNOME บูตใน VM (2026-12-17)

- **สิ่งที่แก้:** `image/desktop/`, `tests/desktop/`, `.github/workflows/desktop.yml`
- **ได้แล้ว (บนเครื่อง):** สร้างภาพจาก Silverblue 45 ได้ · แบ่งพาร์ทิชันได้
- **ติด:** `bootc install` บน Mac ARM ล้ม `setns: Invalid argument` (ตัวจำลอง x86) ลองใส่ `--pid=host` และ mount `/var/lib/containers` แล้ว
- **ยังไม่ได้พิสูจน์:** การติดตั้ง, การบูต, GNOME, Secure Boot, firewall บนภาพเดสก์ท็อป · workflow ยังไม่เคยรัน
- **สถานะ:** commit เพื่อให้ CI ทดสอบ (ยังไม่ผ่านการทดสอบ)

## ผลบน CI

- รอบ 1: `max depth exceeded` → เปิด containerd image store
- รอบ 3: `bootc install` สำเร็จ · บูตล้ม `Virtio VGA not available` → เพิ่ม `qemu-device-display-virtio-vga`
- ยังไม่เคยบูตภาพได้

_อัปเดต: 2026-12-17_
