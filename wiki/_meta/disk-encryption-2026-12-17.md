# เข้ารหัสดิสก์ข้อมูลและดิสก์สำรอง — 2026-12-17

- **สาเหตุ:** ดิสก์ที่ถูกถอดออกอ่านได้ทั้งหมด · เอกสารออกแบบกำหนด LUKS
- **สิ่งที่แก้:** `storage.luks` + clevis TPM2 PCR 7 ใน `image/samba.bu`, `image/backup.bu` · `services/disk/raksa-recovery-key.sh`
- **ผลทดสอบ:** `tests/boot/run.sh samba` ผ่านในเครื่อง (ตัวจำลอง + swtpm): `luks=ok reboot-unlock=ok recovery=ok seal=pcr7` และผลเดิมของบริการยังครบ · ชุดทดสอบรีบูตหนึ่งรอบก่อนตรวจ
- **ข้อจำกัด:** ดู `services/README.md` หัวข้อ disk/ · ยังไม่ทดสอบติดตั้ง OS ใหม่ทับดิสก์เดิม และเครื่องจริง
- **สถานะ deploy:** ยังไม่มีเครื่องใช้งานจริง · CI ยังไม่รันกับ commit นี้

## แก้หลังทดสอบติดตั้งใหม่

- **สาเหตุ:** Ignition ใช้ LUKS ที่ผูก clevis ซ้ำไม่ได้ (`config must not specify clevis binding`) ติดตั้ง OS ใหม่แล้วเข้าโหมดฉุกเฉิน (ข้อมูลไม่ถูกลบ) · ข้อความข้างบนเรื่อง `storage.luks` เป็นประวัติ
- **แก้:** ลบ `storage.disks/luks/filesystems` ใช้ `raksa-disk@.service` + mount unit (ไม่ผูก local-fs) · ป้าย `-setup` จนเตรียมเสร็จ กันไฟดับกลางทาง
- **ชุดทดสอบ:** swtpm จบเองเมื่อ QEMU ปิด และ `serial.log` เก่าถูกอ่านแทนได้ → เปิด swtpm ใหม่และลบ log ทุกบูต
- **ผล:** `samba` ผ่าน (`resume=ok` จำลองเตรียมค้าง + LUKS ของคนอื่นไม่ถูกแตะ) · `reinstall` ผ่าน (`data-kept`)
- **ที่เจอ:** บน Mac (TCG) เคยค้างหนึ่งครั้งตอนเคอร์เนลเปิด CPU ตัวที่สองหลังรีบูต เครื่องหลับระหว่างนั้น รันใหม่ด้วย `caffeinate` ผ่าน
- **สถานะ:** commit ในเครื่อง · CI ยังไม่รัน
