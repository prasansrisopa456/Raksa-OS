# แผน: เดสก์ท็อป โปรแกรมพื้นฐาน และร้านแอป (เฟส 5) — 2026-12-17

เจ้าของขอ: มีโปรแกรมเริ่มต้นติดมากับ OS เหมือนระบบอื่น · ดาวน์โหลดโปรแกรมผ่านร้านแอปของ Linux
สถานะ: **แผน ยังไม่เริ่มเขียนโค้ด** · เจ้าของเลือก GNOME แล้ว · เริ่มหลังเฟส F ของ services ผ่าน

## ข้อเสนอ

- เดสก์ท็อป: GNOME (ฐาน Fedora Silverblue)
- ร้านแอป: GNOME Software + Flathub
- ภาพเดสก์ท็อปแยกจากภาพเซิร์ฟเวอร์ (CoreOS) ใช้นโยบายความปลอดภัยชุดเดียวกัน

| งาน | โปรแกรม | ที่มา |
| --- | --- | --- |
| เว็บ | Firefox | ติดมากับฐานระบบ |
| อีเมล | Thunderbird | Flatpak |
| เอกสาร | LibreOffice | Flatpak |
| PDF, รูป, วิดีโอ | Papers, Loupe, Showtime | Flatpak |
| แก้ข้อความ, เครื่องคิดเลข | Text Editor, Calculator | Flatpak |
| ปฏิทิน, รายชื่อ (ต่อกับ Radicale) | Calendar, Contacts | Flatpak |
| ไฟล์, เทอร์มินัล, ตั้งค่า | Files, Ptyxis, Settings | ติดมากับฐานระบบ |

## เฟส

1. [x] ภาพเดสก์ท็อปบูตใน VM: SELinux enforcing, Secure Boot
2. [x] ติดตั้งโปรแกรมพื้นฐานจากรายการตอนติดตั้งเครื่อง
3. [ ] ร้านแอป + Flathub เฉพาะชุดที่ผ่านการยืนยันผู้พัฒนา (verified) เป็นค่าเริ่มต้น
4. [ ] จำกัดสิทธิ์ Flatpak เป็นค่าเริ่มต้น และแสดงสิทธิ์ก่อนติดตั้ง
5. [ ] ให้สิทธิ์ผ่าน broker ของ Raksa (ต้องมี interface แบบ xdg-desktop-portal ก่อน)

## ข้อจำกัดด้านความปลอดภัย

จนกว่าเฟส 5 จะเสร็จ แอปจากร้านได้สิทธิ์ตามที่ Flatpak ประกาศ **ไม่ผ่าน broker ของ Raksa** บางแอปขอเข้าถึงไฟล์ทั้ง home

## เฟส 2–3: บูตจริงผ่านบน CI (`91ca8c1`) · หน้าร้านแอปยังไม่ได้ลอง

- `image/desktop/raksa.preinstall` + `raksa-preinstall.service`: `flatpak preinstall` ตอนบูตครั้งแรก ล้มแล้วลองใหม่ทุก 60 วินาที
- `image/desktop/flathub.flatpakrepo`: ไฟล์ทางการ + `Subset=verified` · ปิด `flatpak-add-fedora-repos.service`
- ทดสอบใน container (Flathub จริง): เหลือร้านเดียว `flathub:verified` · ลงครบ 9/9 (5.3 GB) · ลบแล้วไม่ถูกลงกลับ
- เห็น `bwrap: Creating new namespace failed` ตอนติดตั้งใน container — คาดว่าเกิดจาก container บนตัวจำลอง **ยังไม่พิสูจน์** ต้องดูใน VM
- CI `91ca8c1` ผ่าน: บูตแล้วบริการลงแอปจาก Flathub ครบ `apps=9/9 store=flathub:verified`
- ยังไม่ได้ทดสอบ: หน้าร้านแอป GNOME Software, เปิดแอปใช้งานจริง (ข้อความ `bwrap` ใน container จึงยังไม่ได้พิสูจน์ใน VM)

: 2026-12-17_

## เฟส 4: จำกัดสิทธิ์ (ผ่านใน container · ยังไม่ผ่านการบูต)

- สาเหตุ: LibreOffice, Loupe, Text Editor ขอ `filesystems=host` · Papers ขอ `home:ro` · Thunderbird ขอ `devices=all`
- สิ่งที่แก้: `image/desktop/flatpak-override` (ค่ากลาง) ผูกเข้า `/var/lib/flatpak/overrides/global` ทุกบูตด้วย tmpfiles
- ทดสอบ: `tests/desktop/sandbox-local.sh` (Flatpak จริง, arm64) ได้ `sandbox=confined`: กันได้ · ถอดค่ากลางแล้วอ่านได้ · ผู้ใช้เปิดคืนได้
- ยังไม่ได้ทดสอบ: ใน VM ที่บูตจริง (ชุดบูตตรวจ `sandbox=confined`), การปิด `org.freedesktop.Flatpak` / ssh-auth / devices, เปิดไฟล์ผ่านหน้าต่างเลือกไฟล์ในแต่ละแอป
- ข้อจำกัด: ยังไม่ปิด `x11` (แอป X11 จะเปิดไม่ได้) · แอปที่ขอโฟลเดอร์ย่อยเฉพาะยังได้ตามที่ขอ · สิทธิ์เครือข่ายยังเปิด · ผู้ดูแลเครื่องแก้ค่ากลางเองแล้วจะถูกตั้งกลับตอนบูต (ปรับรายแอปได้)
- "แสดงสิทธิ์ก่อนติดตั้ง" อาศัย GNOME Software ยังไม่ได้ตรวจหน้าจอ
