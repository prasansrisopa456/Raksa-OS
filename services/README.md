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

### ยังไม่ได้ทำ

- **ยังไม่ได้ทดลอง Time Machine จาก Mac จริง** (เกณฑ์ของแผนข้อ 5)
- ยังไม่ประกาศบริการผ่าน mDNS (ต้องพิมพ์ `smb://` เอง) 
- image สร้างบนเครื่องตอนบูตแรก ต้องต่ออินเทอร์เน็ต และไม่ได้ตรึงเวอร์ชันแพ็กเกจ
- snapshot อยู่บนดิสก์เดียวกัน ไม่ใช่สำเนาสำรองกรณีดิสก์เสีย

ยังไม่มี: FreeIPA, MDM, Radicale
