# เข้ารหัสดิสก์ข้อมูลและดิสก์สำรอง — 2026-12-17

- **สาเหตุ:** ดิสก์ที่ถูกถอดออกอ่านได้ทั้งหมด · เอกสารออกแบบกำหนด LUKS
- **สิ่งที่แก้:** `storage.luks` + clevis TPM2 PCR 7 ใน `image/samba.bu`, `image/backup.bu` · `services/disk/raksa-recovery-key.sh`
- **ผลทดสอบ:** `tests/boot/run.sh samba` ผ่านในเครื่อง (ตัวจำลอง + swtpm): `luks=ok reboot-unlock=ok recovery=ok seal=pcr7` และผลเดิมของบริการยังครบ · ชุดทดสอบรีบูตหนึ่งรอบก่อนตรวจ
- **ข้อจำกัด:** ดู `services/README.md` หัวข้อ disk/ · ยังไม่ทดสอบติดตั้ง OS ใหม่ทับดิสก์เดิม และเครื่องจริง
- **สถานะ deploy:** ยังไม่มีเครื่องใช้งานจริง · CI ยังไม่รันกับ commit นี้
