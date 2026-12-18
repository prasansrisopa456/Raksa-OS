# portal/

backend ของ xdg-desktop-portal (Rust, zbus) — ต้นแบบ · ทำ interface `org.freedesktop.impl.portal.Access` (หน้าต่างถามอนุญาต/ปฏิเสธ)

```sh
./test.sh           # ต้องมี Docker · รัน fmt, clippy, test รวมทดสอบกับ dbus-daemon จริง
./flatpak/test.sh   # แอป Flatpak จริง → xdg-desktop-portal จริง → backend ของเรา (container --privileged)
```

| ไฟล์ | หน้าที่ |
| --- | --- |
| `raksa-portal <broker.sock>` | บริการบน session bus ชื่อ `org.freedesktop.impl.portal.desktop.raksa` ส่งทุกคำถามเข้า broker (`portal_ask`) ให้ผู้อนุมัติตัวเดียวกับคำขอไฟล์ตัดสิน · broker ต้องตั้งโปรแกรมนี้เป็น portal (อาร์กิวเมนต์ที่ 7 ของ `raksa-broker`) |
| `data/raksa.portal` | ติดตั้งที่ `/usr/share/xdg-desktop-portal/portals/` |
| `data/raksa-portals.conf` | ติดตั้งที่ `/usr/share/xdg-desktop-portal/` ให้ portal เลือก backend นี้สำหรับ Access |
| `data/*.service` | ให้ D-Bus เรียกบริการขึ้นเอง (ปรับ path ตอนติดตั้ง) |

## หลักความปลอดภัย

- ชื่อแอปที่แสดงมาจาก portal (ระบุจาก sandbox) ไม่ใช่จากแอป · ข้อความของแอปแยกเป็นส่วนที่ติดป้าย "ไม่ยืนยัน"
- ตัดอักขระควบคุมและจำกัด 300 ตัวอักษร กันแอปปลอมหน้าจอ
- ไม่ตอบ/หมดเวลา = ปฏิเสธ · ไม่มีโหมดตอบอัตโนมัติ · broker รับ `portal_ask` เฉพาะจากโปรแกรมที่ตั้งเป็น portal (เทียบ exe) และ app_id ต้องเป็นตัวอักษร/ตัวเลข/`._-` ยาวไม่เกิน 255

## ยังไม่ได้ทำ

- ทดสอบกับ portal ตัวจริงแล้วเฉพาะทางเรียกผ่าน Camera portal (`AccessCamera`) · ยังไม่ได้ทดสอบ portal อื่น (Location, Screenshot ฯลฯ) หรือเดสก์ท็อปจริง
- ยังไม่มีหน้าต่างกราฟิก (ใช้ tty) · ยังไม่ทำ Request object (`Close`) ที่ portal ใช้ยกเลิกคำถามที่ค้างอยู่
- เชื่อมกับ broker แล้วเฉพาะ "คำถามสิทธิ์" · ผลอนุญาตจาก portal ยังไม่ได้ไปกำหนดสิทธิ์จริงใน broker (ไม่ออกโทเค็น) และ portal เองจะจำการตัดสินใน permission store ของมัน
- ในไฟล์ audit รายการ `decide` มาก่อน `portal_ask` ของคำถามเดียวกัน (portal_ask บันทึกตอนจบ)
- ยังไม่ทำ FileChooser backend (ให้ผู้ใช้เลือกไฟล์ให้แอป) · ยังไม่ผ่านรีวิวความปลอดภัยจากคนอื่น
