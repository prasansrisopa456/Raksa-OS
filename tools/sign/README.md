# raksa-sign — เซนไฟล์ปล่อยรุ่น (ML-DSA-65 + Ed25519ph)

เขียนด้วย Rust ใช้ `ml-dsa` และ `ed25519-dalek` (ตรึงเวอร์ชันใน `Cargo.toml` และ `Cargo.lock`)

```sh
cargo build --locked --release                                  # ได้ target/release/raksa-sign
target/release/raksa-sign keygen release.key release.pub        # ทำครั้งเดียว บนเครื่องที่เจ้าของดูแล
target/release/raksa-sign sign release.key image.qcow2          # ได้ image.qcow2.sig
target/release/raksa-sign verify release.pub image.qcow2        # ผ่านเมื่อถูกทั้งสองลายเซ็น
```

> ⚠️ `ml-dsa` ยังไม่ผ่านการตรวจสอบอิสระ (ผู้พัฒนาระบุเอง) ลายเซ็น Ed25519 ที่เซนคู่กันเป็นตัวกันชั้นที่สอง

- `release.key` ห้ามเข้า repo (`.gitignore` กัน `*.key`) เก็บออฟไลน์ และสำรองไว้
- ทดสอบ: `./test.sh`

กุญแจสาธารณะของโครงการ: [keys/release.pub](../../keys/release.pub) · กุญแจลับอยู่ที่ `~/.raksa-keys/release.key` บนเครื่องเจ้าของ
สร้างเมื่อ 2026-12-17 บนเครื่องพัฒนาโดยผู้ช่วย AI ตามที่เจ้าของสั่ง **ยังไม่ได้ล็อกด้วยรหัสผ่าน** ก่อนปล่อยรุ่นจริงควรสร้างชุดใหม่บนเครื่องออฟไลน์

ยังไม่ได้ทำ: เข้ารหัสไฟล์กุญแจลับด้วยรหัสผ่าน · ให้เครื่องปลายทางตรวจลายเซ็นก่อนรับอัปเดต · เซนใน CI
