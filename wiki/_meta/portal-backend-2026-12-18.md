# portal backend (2026-12-18)

**เป้าหมาย:** เอกสารออกแบบ — broker ใช้ interface ของ xdg-desktop-portal เป็นฐาน และหน้าจออนุมัติแอปปลอมไม่ได้

**ข้อค้นพบ:** portal ไม่มี interface "ขอสิทธิ์ทั่วไป" ให้ broker ตรงๆ · backend ที่ทำได้คือ `Access.AccessDialog` (ถามอนุญาต/ปฏิเสธ), `FileChooser` (ผู้ใช้เลือกไฟล์ให้แอป) ฯลฯ · backend ต้องมีไฟล์ `.portal`, ตั้งใน `portals.conf` และเรียกขึ้นด้วย D-Bus activation (จากเอกสาร flatpak.github.io/xdg-desktop-portal/docs/backends.html) · `AccessDialog(o handle, s app_id, s parent_window, s title, s subtitle, s body, a{sv} options) -> (u response, a{sv} results)`

**ที่ทำ:** crate `portal/` (zbus 5) · `Access` + trait `Prompter` · `raksa-portal` (tty) · ไฟล์ `.portal`/`portals.conf`/`.service` · workflow `portal.yml`

**ทดสอบ** (`portal/test.sh`: fmt, clippy, test + dbus-daemon): 4/4 ผ่าน — อนุญาต/ปฏิเสธถึง portal, ข้อความแอปที่มี escape/ขึ้นบรรทัดใหม่/ยาว 5000 ตัวถูกกรองแสดงแยกจากชื่อแอป, ไม่ตอบ = ปฏิเสธภายในเวลา, เรียกผ่านชื่อบน session bus จริงได้

**หมายเหตุ build:** ใน Docker บน Mac ใช้ `CARGO_TARGET_DIR` ในตัว container (ไม่ใช่โฟลเดอร์ที่ mount) เพราะ `/cache` ให้ error `Bad address` ตอนสร้าง rlib ของ syn

**ยังไม่ทำ:** ทดสอบกับ xdg-desktop-portal จริง+Flatpak · GUI · Request.Close · เชื่อม broker · FileChooser · รีวิวความปลอดภัย

**สถานะ deploy:** ยังไม่ push, ไม่ติดตั้งในภาพระบบ
