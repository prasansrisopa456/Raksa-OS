//! ตัวทดสอบเท่านั้น (อยู่ใน examples/ ไม่ถูกติดตั้งในภาพระบบ): ตอบอนุญาตเสมอ และจดคำถามที่ portal ส่งมาลงไฟล์
//! ใช้พิสูจน์ว่า xdg-desktop-portal ตัวจริงเรียก backend ของเรา และส่งชื่อแอปที่ถูกต้องมา
use raksa_portal::{Access, Decision, Prompter, Question};
use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

struct Record(String);

impl Prompter for Record {
    fn ask(&self, q: Question, _: Duration) -> Option<Decision> {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.0)
            .ok()?;
        writeln!(f, "app_id={} title={}", q.app_id, q.title_from_app).ok()?;
        Some(Decision::Allow)
    }
}

fn main() -> zbus::Result<()> {
    let out = std::env::args().nth(1).expect("usage: record <file>");
    zbus::block_on(async {
        let _c = zbus::connection::Builder::session()?
            .name("org.freedesktop.impl.portal.desktop.raksa")?
            .serve_at(
                "/org/freedesktop/portal/desktop",
                Access::new(Arc::new(Record(out)), Duration::from_secs(30)),
            )?
            .build()
            .await?;
        std::future::pending::<()>().await;
        Ok(())
    })
}
