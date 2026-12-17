# raksa-sign — เซนไฟล์ปล่อยรุ่น (ML-DSA-65 + Ed25519)

```sh
go build -o raksa-sign .                       # ต้องใช้ Go 1.27 ขึ้นไป
./raksa-sign keygen release.key release.pub    # ทำครั้งเดียว บนเครื่องที่เจ้าของดูแล
./raksa-sign sign release.key image.qcow2      # ได้ image.qcow2.sig
./raksa-sign verify release.pub image.qcow2    # ผ่านเมื่อถูกทั้งสองลายเซ็น
```

- `release.key` ห้ามเข้า repo (`.gitignore` กัน `*.key`) เก็บออฟไลน์ และสำรองไว้
- ทดสอบ: `./test.sh`

ยังไม่ได้ทำ: เข้ารหัสไฟล์กุญแจลับด้วยรหัสผ่าน · ให้เครื่องปลายทางตรวจลายเซ็นก่อนรับอัปเดต · เซนใน CI
