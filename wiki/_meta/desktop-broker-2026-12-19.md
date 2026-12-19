# ติดตั้ง broker/portal/หน้าต่างอนุมัติในภาพเดสก์ท็อป (2026-12-19)

**เป้าหมาย:** รวมชิ้นที่ทดสอบแยกกันมาแล้วเข้าภาพเดสก์ท็อป เป็นขั้นแรกของเกณฑ์ผ่านเฟส 5

**ที่ทำ:** `image/desktop/Containerfile` เป็น multi-stage: สร้าง `raksa-broker`, `raksa-run`, `raksa-portal`, `raksa-approve-gtk` ด้วย `cargo build --release --locked` บน `fedora:45` แล้วคัดลอกเข้า `/usr/bin` · ยูนิตผู้ใช้ `raksa-broker.service` (เริ่มกับ default.target) และ `raksa-approve.service` (เริ่มกับ graphical-session เมื่อมี Wayland) เปิดด้วย `systemctl --global enable` · D-Bus service + `raksa.portal` + `/etc/xdg-desktop-portal/gnome-portals.conf` (Access=raksa, อื่นๆ ใช้ gnome;gtk) · นโยบายเริ่มต้น `/etc/raksa/broker-policy.toml` ว่าง · `raksa-portal` ไม่ใส่อาร์กิวเมนต์ = ใช้ `$XDG_RUNTIME_DIR/raksa/broker.sock`

**ทดสอบในเครื่อง** (`tests/desktop/broker-local.sh` ในภาพ Silverblue 45 สถาปัตยกรรม arm64 ที่สร้างจริง): ไบนารีทั้งสี่ไม่ขาดไลบรารี (`ldd`) · ไฟล์ติดตั้งครบ · บริการถูก enable · รัน broker ตาม `ExecStart` ของยูนิตจริงเป็นผู้ใช้ธรรมดา: `approver.sock` เป็น 0600, ไม่มีกฎ → `no_rule`, `portal_ask` จากผู้ไม่ใช่ portal → `not_portal`, audit มีรายการปฏิเสธ · ผล `broker=ok`

**เพิ่มใน VM ของ CI (ยังไม่เคยรัน):** `check.sh` ต่อท้ายบรรทัด RAKSA-CHECK ด้วย `broker=ok brokersvc=active` (รัน `raksa-broker-check` + เปิด user manager ของ raksatest ด้วย linger แล้วดูว่า systemd เปิด `raksa-broker` เอง) · `tests/desktop/boot.sh` คาดค่าใหม่ · workflow desktop ติดตามการแก้ broker/portal/approver-ui

**ยังไม่ทำ / ยังไม่พิสูจน์:** หน้าต่างอนุมัติยังไม่เคยแสดงบน GNOME/Wayland จริง (VM ไม่มี login ของผู้ใช้) · ยังไม่ทดสอบว่า GNOME portal เรียก raksa สำหรับ Access จริงบนเดสก์ท็อป · ยังไม่ได้ใส่ ProtectSystem/PrivateTmp ในยูนิต · audit อยู่ใน `~/.local/state/raksa` ผู้ใช้เดียวกันแก้ได้ · ไม่ได้ทดสอบ x86 ในเครื่อง (ทดสอบ arm64) · นโยบายว่าง = ยังไม่มีแอปใช้ broker ได้จริง

**สถานะ deploy:** ยังไม่ push

## อัปเดต: เส้นทาง portal (ไม่ต้องมีจอ)

- คำถามเดิม: GNOME เรียก raksa สำหรับ Access จริงหรือไม่ · ตอบด้วยการรัน `/usr/libexec/xdg-desktop-portal -r -v` ใต้ `dbus-run-session` เป็นผู้ใช้ธรรมดา ตั้ง `XDG_CURRENT_DESKTOP=GNOME` แล้วอ่าน log ของ portal เอง
- ผลจริงในภาพ: `Found 'raksa' in configuration for ...Access` และ `Using raksa.portal for org.freedesktop.impl.portal.Access (interface specific config)` · interface อื่น (เช่น Lockdown) ยังใช้ gnome.portal ตามที่ตั้งใจ
- ทำเป็นขั้นที่ 3 ของ `tests/desktop/broker-check.sh` · ข้ามเมื่อไม่มี `dbus-run-session` (broker-local.sh ติดตั้ง dbus-daemon ชั่วคราวให้ ชั้นทดสอบของ VM มีอยู่แล้ว)
- ทดลองกรณีล้ม: ถอด Access ออกจาก raksa.portal → ตรวจล้มพร้อมบรรทัด XDP ให้ดู
- **ยังไม่ได้พิสูจน์:** ว่าหน้าต่างจริงเด้งขึ้นบน GNOME/Wayland และแอปได้คำตอบกลับ (พิสูจน์ได้เฉพาะการเลือก backend) · ไม่ได้รันใน VM ของ CI
