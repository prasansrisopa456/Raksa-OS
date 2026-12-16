# services/

## samba/ — แชร์ไฟล์และ Time Machine (บริการแรก)

- รันเป็น container ด้วย Podman Quadlet ภายใต้ systemd และ SELinux · ค่าตั้งของเครื่องอยู่ที่ [image/samba.bu](../image/samba.bu)
- ต้องมีดิสก์ข้อมูลแยก (serial `raksadata`) จัดเป็น Btrfs · snapshot ทุกชั่วโมง เก็บ 48 ชุดล่าสุด
- ผู้ดูแลวางรหัสผ่านของผู้ใช้ `tm` เองที่ `/etc/raksa/smb-password` (โหมด 0600) ไม่มีไฟล์ = บริการไม่เปิด
- ทดสอบ: `tests/boot/run.sh samba`

### ยังไม่ได้ทำ

- **ยังไม่ได้ทดลอง Time Machine จาก Mac จริง** (เกณฑ์ของแผนข้อ 5)
- ยังไม่มีนโยบาย SELinux ของเราเอง ใช้การกักแบบ `container_t` ของระบบ
- ยังไม่ประกาศบริการผ่าน mDNS (ต้องพิมพ์ `smb://` เอง) และยังไม่มีกฎ nftables
- image สร้างบนเครื่องตอนบูตแรก ต้องต่ออินเทอร์เน็ต และไม่ได้ตรึงเวอร์ชันแพ็กเกจ
- snapshot อยู่บนดิสก์เดียวกัน ไม่ใช่สำเนาสำรองกรณีดิสก์เสีย

ยังไม่มี: FreeIPA, MDM, Radicale
