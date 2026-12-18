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
| `raksa-perms list\|add\|remove\|log` | ดู/แก้กฎ และอ่านสรุป audit เป็นภาษาไทย · แก้ได้เท่าที่ผู้รันเขียนไฟล์นโยบายได้ (ใช้ sudo) · broker อ่านนโยบายตอนเริ่ม ต้องรีสตาร์ตหลังแก้ |
| `raksa-demo` | แอปทดลอง |
| `raksa-approve <approver.sock>` | หน้าต่างอนุมัติแบบข้อความ |

รับคำถามจาก portal backend ได้ด้วย: `raksa-broker … <approver.sock> <โปรแกรมอนุมัติ> <timeout_s> <โปรแกรม portal>` ดู [portal/](../portal/README.md)

ตัวอย่างนโยบาย: [policy.example.toml](policy.example.toml)

## ยังไม่ได้ทำ

- **ยังไม่ผ่านการรีวิวความปลอดภัยจากคนอื่น ห้ามใช้ปกป้องข้อมูลจริง**
- ยังไม่มี interface ของ xdg-desktop-portal: แอป Flatpak ต้องคุยกับ broker ผ่าน socket โดยตรง (`--filesystem=<โฟลเดอร์ socket>`)
- บังคับได้เฉพาะอ่านและเขียนไฟล์ (ใต้โฟลเดอร์ที่ให้ ไม่สร้างโฟลเดอร์ ไม่ลบ/เปลี่ยนชื่อ) · ลบและส่งเครือข่ายยังไม่ได้ทำ
- หน้าจออนุมัติมีแค่แบบข้อความ (`raksa-approve`, ไม่มีเทสต์อัตโนมัติเพราะต้องใช้ tty) ยังไม่มี GUI ที่แอปปลอมไม่ได้ · ไม่ตั้งช่องอนุมัติ = เสี่ยงสูงถูกปฏิเสธทั้งหมด · ผู้ใช้เดียวกันที่ไม่ถูกกักยังสวมรอยเป็นผู้อนุมัติไม่ได้ด้วย exe แต่ ptrace ได้
- `raksa-run` จำกัดเฉพาะไฟล์ ไม่ได้จำกัดเครือข่ายหรือ syscall
- audit log ต่อท้ายไฟล์ธรรมดา ยังแก้ย้อนหลังได้
- ระบุตัวแอปด้วย pid · ผู้ใช้เดียวกันที่ **ไม่ถูกกัก** ยังสวมรอยได้ (LD_PRELOAD, ptrace, เขียนบันทึก instance ของ Flatpak ปลอม) แอปที่ไม่ไว้ใจจึงต้องรันใน Flatpak หรือ `raksa-run` เท่านั้น
- ผู้ขอที่อยู่คนละ mount namespace และไม่ใช่ Flatpak ที่ host รู้จัก ถูกปฏิเสธ
