# เดสก์ท็อปเฟส 1: ภาพ GNOME บูตใน VM (2026-12-17)

- **สิ่งที่แก้:** `image/desktop/`, `tests/desktop/`, `.github/workflows/desktop.yml`
- **ได้แล้ว (บนเครื่อง):** สร้างภาพจาก Silverblue 45 ได้ · แบ่งพาร์ทิชันได้
- **ติด:** `bootc install` บน Mac ARM ล้ม `setns: Invalid argument` (ตัวจำลอง x86) ลองใส่ `--pid=host` และ mount `/var/lib/containers` แล้ว
- **พิสูจน์แล้วบน CI:** ติดตั้ง, บูตถึงหน้า login ของ GNOME, SELinux, Secure Boot, vTPM, firewall
- **สถานะ:** เฟส 1 ผ่าน · ยังไม่เคย login ใช้งานเดสก์ท็อปหรือลองบนเครื่องจริง

## ผลบน CI

- รอบ 1: `max depth exceeded` → เปิด containerd image store
- รอบ 3: `bootc install` สำเร็จ · บูตล้ม `Virtio VGA not available` → เพิ่ม `qemu-device-display-virtio-vga`
- `e54db98`: **ผ่าน** (run 49957635415) — SELinux enforcing, Secure Boot, vTPM, GDM, firewall drop

_อัปเดต: 2026-12-17_
