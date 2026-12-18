# broker: ด่านอนุมัติ (2026-12-18)

**เป้าหมาย:** เอกสารออกแบบข้อ 3 — งานเสี่ยงสูงส่งให้คนอนุมัติในหน้าจอที่แอปปลอมแปลงไม่ได้ (เดิมถูกปฏิเสธทั้งหมด)

**ที่ทำ:** `Policy::decide` ไม่ปฏิเสธเสี่ยงสูงเอง · `Broker::await_approval` บล็อกเธรดคำขอ (Condvar, ไม่ถือ lock) · `serve_approver` socket แยก · ipc: `ApproverRequest{List,Decide}` · binaries: `raksa-broker` รับอาร์กิวเมนต์ผู้อนุมัติ, `raksa-approve`

**ทดสอบ** (`broker/test.sh` ใน container, fmt+clippy+test): 8/8 ผ่าน · ใหม่ 5 ข้อ ใช้แอปจริงใน raksa-run: อนุมัติได้ไฟล์ / ปฏิเสธ / หมดเวลา / ไม่มีผู้อนุมัติ / โปรแกรมแปลกหน้ากดไม่ได้ (+ audit มี decide และ approver_connect)

**ยังไม่ทำ:** GUI ใน shell เดสก์ท็อป (ให้ผู้ใช้เห็นแน่ว่าแอปปลอมวาดทับไม่ได้) · interface xdg-desktop-portal · `raksa-approve` ไม่มีเทสต์อัตโนมัติ (ต้อง tty) · รีวิวความปลอดภัยโดยคนอื่น · เขียน/ลบ/เครือข่ายยังไม่บังคับ (ถูกปฏิเสธ `not_implemented` ก่อนถึงหน้าจออนุมัติ)

**เพิ่มภายหลัง (เขียนไฟล์):** `Request::OpenWrite{token,path,mode}` (`create_new`|`truncate`) · เทสต์ใหม่ 3 ข้อ: ไม่ออกนอกโฟลเดอร์/ไม่ตาม symlink (ไฟล์ secret ไม่เปลี่ยน), โทเค็นอ่าน/เขียนไม่ปนกัน, ไม่มีกฎ = no_rule · รวม 11/11

**สถานะ deploy:** ยังไม่ push
