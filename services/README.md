# services/

## samba/ — แชร์ไฟล์และ Time Machine (บริการแรก)

- รันเป็น container ด้วย Podman Quadlet ภายใต้ systemd และ SELinux · ค่าตั้งของเครื่องอยู่ที่ [image/samba.bu](../image/samba.bu)
- ต้องมีดิสก์ข้อมูลแยก (serial `raksadata`) จัดเป็น Btrfs · snapshot ทุกชั่วโมง เก็บ 48 ชุดล่าสุด
- ผู้ดูแลวางรหัสผ่านของผู้ใช้ `tm` เองที่ `/etc/raksa/smb-password` (โหมด 0600) ไม่มีไฟล์ = บริการไม่เปิด
- ทดสอบ: `tests/boot/run.sh samba`

### การกัก

- firewall ปฏิเสธเป็นค่าเริ่มต้น เปิดเฉพาะ 445 (และ SSH) จากวงภายใน — [policy/nftables](../policy/nftables/raksa.nft)
- SELinux ของเราเอง: ฟังได้เฉพาะพอร์ต SMB และเปิดการเชื่อมต่อออกไม่ได้ — [policy/selinux](../policy/selinux/raksa_samba.cil)
- การทดสอบตรวจทั้งสองข้อจากฝั่งผู้โจมตี

### สำเนาดิสก์ที่สอง, mDNS, image ที่ตรึงไว้

- ดิสก์ serial `raksabackup` รับ snapshot ต่อจากทุกรอบ ([image/backup.bu](../image/backup.bu))
- ประกาศ `_smb._tcp` และ `_adisk._tcp` ผ่าน mDNS
- image ตรึงฐานด้วย digest และแพ็กเกจด้วย checksum ([rpms.lock](samba/rpms.lock)) · **ไม่รับอัปเดตความปลอดภัยเอง** ต้องรัน `samba/lock.sh` ทดสอบ แล้ว commit เป็นรอบ

### ยังไม่ได้ทำ

- **ยังไม่ได้ทดลอง Time Machine จาก Mac จริง** และยังไม่ได้ยืนยันว่า Mac เห็นเซิร์ฟเวอร์บนวง LAN
- image สร้างบนเครื่องตอนบูตแรก ยังต้องต่ออินเทอร์เน็ต
- สำเนาที่สองอยู่เครื่องเดียวกัน: ไม่กันเครื่องหาย ไฟไหม้ หรือผู้บุกรุกที่ได้สิทธิ์ root
- ข้อมูลบนดิสก์ยังไม่เข้ารหัส (LUKS)

## radicale/ — ปฏิทินและรายชื่อ (CalDAV, CardDAV)

- ค่าตั้งของเครื่อง: [image/dav.bu](../image/dav.bu) (ใช้คู่กับ `samba.bu`) · พอร์ต 5232 จากวงภายในเท่านั้น
- TLS ด้วยใบรับรองที่เครื่องออกเอง · รหัสผ่านเก็บเป็น bcrypt ในหน่วยความจำ · รันด้วยผู้ใช้ที่ไม่ใช่ root ไม่มี capability · SELinux ของเราเอง (ต่อออกไม่ได้)
- ผู้ดูแลวางรหัสของผู้ใช้ `raksa` ที่ `/etc/raksa/dav/password` ไม่มีไฟล์ = บริการไม่เปิด
- ข้อมูลมี snapshot และสำเนาดิสก์ที่สองเหมือนแชร์ไฟล์ · ทดสอบในชุด `tests/boot/run.sh samba`

ยังไม่ได้ทำ: ทดลองจาก Mac/iPhone จริง · เครื่องลูกต้องนำ `/etc/raksa/dav/cert.pem` ไปเชื่อถือเอง · มีผู้ใช้เดียว

ยังไม่มี: FreeIPA, MDM
