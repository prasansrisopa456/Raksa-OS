# broker/

ตัวคุมสิทธิ์ (Rust, Linux เท่านั้น) — ต้นแบบ

```sh
./test.sh            # ต้องมี Docker และเคอร์เนลที่เปิด Landlock
./flatpak/test.sh    # ทดสอบกับ Flatpak จริง (container แบบ --privileged)
```

| โปรแกรม | หน้าที่ |
| --- | --- |
| `raksa-broker <policy.toml> <audit.jsonl> <socket>` | รับคำขอ ตรวจนโยบาย ออกโทเค็น บันทึก log |
| `raksa-run <program>` | รันโปรแกรมโดยตัดสิทธิ์ไฟล์ด้วย Landlock |
| `raksa-demo` | แอปทดลอง |

ตัวอย่างนโยบาย: [policy.example.toml](policy.example.toml)

## ยังไม่ได้ทำ

- **ยังไม่ผ่านการรีวิวความปลอดภัยจากคนอื่น ห้ามใช้ปกป้องข้อมูลจริง**
- ยังไม่มี interface ของ xdg-desktop-portal: แอป Flatpak ต้องคุยกับ broker ผ่าน socket โดยตรง (`--filesystem=<โฟลเดอร์ socket>`)
- บังคับได้เฉพาะการอ่านไฟล์ · เขียน ลบ ส่งเครือข่าย ยังไม่ได้ทำ
- ไม่มีหน้าจออนุมัติ งานเสี่ยงสูงถูกปฏิเสธทั้งหมด
- `raksa-run` จำกัดเฉพาะไฟล์ ไม่ได้จำกัดเครือข่ายหรือ syscall
- audit log ต่อท้ายไฟล์ธรรมดา ยังแก้ย้อนหลังได้
- ระบุตัวแอปด้วย pid · ผู้ใช้เดียวกันที่ **ไม่ถูกกัก** ยังสวมรอยได้ (LD_PRELOAD, ptrace, เขียนบันทึก instance ของ Flatpak ปลอม) แอปที่ไม่ไว้ใจจึงต้องรันใน Flatpak หรือ `raksa-run` เท่านั้น
- ผู้ขอที่อยู่คนละ mount namespace และไม่ใช่ Flatpak ที่ host รู้จัก ถูกปฏิเสธ
