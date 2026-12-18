# portal/

backend ของ xdg-desktop-portal (Rust, zbus) — ต้นแบบ · ทำ interface `org.freedesktop.impl.portal.Access` (หน้าต่างถามอนุญาต/ปฏิเสธ)

```sh
./test.sh    # ต้องมี Docker · รัน fmt, clippy, test รวมทดสอบกับ dbus-daemon จริง
```

| ไฟล์ | หน้าที่ |
| --- | --- |
| `raksa-portal` | บริการบน session bus ชื่อ `org.freedesktop.impl.portal.desktop.raksa` ถามคนผ่าน /dev/tty |
| `data/raksa.portal` | ติดตั้งที่ `/usr/share/xdg-desktop-portal/portals/` |
| `data/raksa-portals.conf` | ติดตั้งที่ `/usr/share/xdg-desktop-portal/` ให้ portal เลือก backend นี้สำหรับ Access |
| `data/*.service` | ให้ D-Bus เรียกบริการขึ้นเอง (ปรับ path ตอนติดตั้ง) |

## หลักความปลอดภัย

- ชื่อแอปที่แสดงมาจาก portal (ระบุจาก sandbox) ไม่ใช่จากแอป · ข้อความของแอปแยกเป็นส่วนที่ติดป้าย "ไม่ยืนยัน"
- ตัดอักขระควบคุมและจำกัด 300 ตัวอักษร กันแอปปลอมหน้าจอ
- ไม่ตอบ/หมดเวลา = ปฏิเสธ · ไม่มีโหมดตอบอัตโนมัติ

## ยังไม่ได้ทำ

- ยังไม่ผ่านการทดสอบกับ `xdg-desktop-portal` ตัวจริงและแอป Flatpak จริง (ทดสอบแค่เรียก interface ตรงผ่าน D-Bus)
- ยังไม่มีหน้าต่างกราฟิก (ใช้ tty) · ยังไม่ทำ Request object (`Close`) ที่ portal ใช้ยกเลิกคำถามที่ค้างอยู่
- ยังไม่เชื่อมกับ broker: ตอนนี้ตอบเฉพาะคำถามสิทธิ์ของ portal เอง ไม่ได้ออกโทเค็นไฟล์
- ยังไม่ทำ FileChooser backend (ให้ผู้ใช้เลือกไฟล์ให้แอป) · ยังไม่ผ่านรีวิวความปลอดภัยจากคนอื่น
