# portal backend (2026-12-18)

**เป้าหมาย:** เอกสารออกแบบ — broker ใช้ interface ของ xdg-desktop-portal เป็นฐาน และหน้าจออนุมัติแอปปลอมไม่ได้

**ข้อค้นพบ:** portal ไม่มี interface "ขอสิทธิ์ทั่วไป" ให้ broker ตรงๆ · backend ที่ทำได้คือ `Access.AccessDialog` (ถามอนุญาต/ปฏิเสธ), `FileChooser` (ผู้ใช้เลือกไฟล์ให้แอป) ฯลฯ · backend ต้องมีไฟล์ `.portal`, ตั้งใน `portals.conf` และเรียกขึ้นด้วย D-Bus activation (จากเอกสาร flatpak.github.io/xdg-desktop-portal/docs/backends.html) · `AccessDialog(o handle, s app_id, s parent_window, s title, s subtitle, s body, a{sv} options) -> (u response, a{sv} results)`

**ที่ทำ:** crate `portal/` (zbus 5) · `Access` + trait `Prompter` · `raksa-portal` (tty) · ไฟล์ `.portal`/`portals.conf`/`.service` · workflow `portal.yml`

**ทดสอบ** (`portal/test.sh`: fmt, clippy, test + dbus-daemon): 4/4 ผ่าน — อนุญาต/ปฏิเสธถึง portal, ข้อความแอปที่มี escape/ขึ้นบรรทัดใหม่/ยาว 5000 ตัวถูกกรองแสดงแยกจากชื่อแอป, ไม่ตอบ = ปฏิเสธภายในเวลา, เรียกผ่านชื่อบน session bus จริงได้

**เชื่อมกับ broker (2026-12-19):** `Request::PortalAsk` ใน broker + `BrokerPrompter` ใน portal · ทดสอบ broker 14/14 (ใหม่ 3: portal ถามผ่านผู้อนุมัติเดียวกัน/ปฏิเสธ, ผู้เรียกที่ไม่ใช่ portal → `not_portal` ไม่มีอะไรค้าง, app_id ผิดรูปแบบ → `bad_app_id`), portal 6/6 · ทางครบใน container: แอป Flatpak → Camera portal จริง → `raksa-portal` → broker → `approve_all` (ตัวทดสอบใน broker/examples ไม่ถูกติดตั้ง) → audit มี `portal_ask` ของ `org.raksa.PortalDemo` และ `decide` approve · ตัว `examples/record` เดิมถูกแทนที่ · ไม่ได้รัน `broker/flatpak/test.sh` ซ้ำรอบนี้

**ทดสอบกับของจริง** (`portal/flatpak/test.sh`, 2026-12-19, container --privileged บน Debian): แอป Flatpak `org.raksa.PortalDemo` เรียก `org.freedesktop.portal.Camera.AccessCamera` ผ่าน gdbus → xdg-desktop-portal ตัวจริงเรียก backend ของเราตาม `.portal` + `portals.conf` → backend ได้ `app_id=org.raksa.PortalDemo` (ชื่อมาจาก sandbox ไม่ใช่จากแอป) · ใช้ `examples/record.rs` (ตัวทดสอบ ตอบอนุญาตเสมอ ไม่ถูกติดตั้งในภาพ) · ผ่านรอบแรก ยังไม่ทดสอบ: ปฏิเสธ/ยกเลิกผ่านตัวจริง, portal อื่น, การเรียกขึ้นด้วย D-Bus activation (ใช้เริ่มมือ)

**หมายเหตุ build:** ใน Docker บน Mac ใช้ `CARGO_TARGET_DIR` ในตัว container (ไม่ใช่โฟลเดอร์ที่ mount) เพราะ `/cache` ให้ error `Bad address` ตอนสร้าง rlib ของ syn

**ยังไม่ทำ:** GUI · Request.Close · ผลอนุญาตยังไม่ไปกำหนดสิทธิ์จริงใน broker · FileChooser · รีวิวความปลอดภัย

**สถานะ deploy:** ยังไม่ push, ไม่ติดตั้งในภาพระบบ
