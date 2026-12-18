# ชั้นไดรเวอร์ NVIDIA (Tesla V100)

**สถานะ: เขียนแล้ว ยังไม่ผ่านการสร้างบน CI และยังไม่ได้ทดสอบกับการ์ดจริง**

## ทำไมเป็นแบบนี้

- V100 เป็นสถาปัตยกรรม Volta → ต้องใช้ไดรเวอร์สาขา **580** (สาขา 590 ขึ้นไปเลิกรองรับ Volta) ใช้แพ็กเกจ `*-580xx` ของ RPM Fusion
- โมดูลเคอร์เนลแบบเปิดของ NVIDIA ใช้ได้ตั้งแต่ Turing ขึ้นไป · Volta ต้องใช้โมดูล proprietary
- โมดูลนอกเคอร์เนลต้องเซ็นจึงจะโหลดได้เมื่อเปิด Secure Boot: คอมไพล์ตอนสร้างภาพและเซ็นด้วยกุญแจของเจ้าของ

## สร้าง

```sh
tests/gpu/build.sh        # ใช้กุญแจชั่วคราว เพื่อทดสอบ · ต้องเป็นเครื่อง x86 (CI: workflow gpu)
```

สำหรับภาพจริง ส่งกุญแจของเจ้าของเป็น build secret (ไม่ฝังในภาพ):

```sh
docker build -f image/nvidia/Containerfile \
  --secret id=modkey,src=<private.pem> --secret id=modcert,src=<cert.der> .
```

## ติดตั้งบนเครื่อง

1. ลงทะเบียนใบรับรองให้ Secure Boot ยอมรับ: `sudo mokutil --import <cert.der>` แล้วรีบูต เลือก Enroll MOK
2. ตรวจ: `nvidia-smi` · สร้างสเปก CDI: บริการ `raksa-nvidia-cdi` ทำให้เมื่อมี GPU
3. รัน container: `podman run --device nvidia.com/gpu=all ...`

## ข้อควรรู้

- **CUDA:** ต้องใช้ CUDA 12.x (ผู้ช่วยเข้าใจว่า CUDA 13 เลิกรองรับ Volta — ควรตรวจกับเอกสาร NVIDIA ก่อนเลือกภาพ container)
- **tinygrad:** แบ็กเอนด์ NV ของ tinygrad รองรับ Ampere ขึ้นไป V100 ใช้ไม่ได้ (ดู [wiki](../../wiki/_meta/nvidia-v100-2026-12-18.md))
- `nvidia-persistenced` ที่ RPM Fusion ให้มาเป็นสาขาใหม่กว่า (620) ตามเงื่อนไข `>=` ของแพ็กเกจ ไม่ได้ทดสอบว่าใช้ร่วมกับ 580 ได้ จึงไม่เปิดบริการให้
- ยังไม่มีนโยบาย SELinux สำหรับ container ที่ใช้ GPU และยังไม่ผ่านตัวคุมสิทธิ์ (broker)
- เซิร์ฟเวอร์ (Fedora CoreOS) ใช้ชั้นนี้ได้ด้วย `--build-arg BASE=<ภาพ CoreOS/bootc>` แล้วย้ายเครื่องไปใช้ภาพนั้น · ยังไม่ได้ทดสอบ
