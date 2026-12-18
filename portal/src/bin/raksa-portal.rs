//! backend portal ชุดแรก: ถามผ่าน /dev/tty (ยังไม่ใช่หน้าต่างกราฟิก)
//! ไม่มีตัวเลือกตอบอัตโนมัติ ไม่ว่าจากตัวแปรสภาพแวดล้อมหรืออาร์กิวเมนต์: ทุกการอนุญาตต้องมีคนกด
use raksa_portal::{Access, Decision, Prompter, Question};
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.raksa";

struct Tty(Mutex<()>);

impl Prompter for Tty {
    fn ask(&self, q: Question, _timeout: Duration) -> Option<Decision> {
        // ถามทีละคำขอ ไม่ให้คำถามสองข้อปนกันบนจอเดียว
        let _one_at_a_time = self.0.lock().ok()?;
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/tty")
            .ok()?;
        let mut input = std::io::BufReader::new(std::fs::File::open("/dev/tty").ok()?);
        writeln!(
            out,
            "\n=== คำขอสิทธิ์ ===\nแอป (ระบุโดยระบบ): {}\n--- ข้อความจากแอป (ไม่ยืนยัน) ---\n{}\n{}\n{}",
            q.app_id, q.title_from_app, q.subtitle_from_app, q.body_from_app
        )
        .ok()?;
        write!(out, "อนุญาตหรือไม่? [y = อนุญาต / อย่างอื่น = ปฏิเสธ]: ").ok()?;
        out.flush().ok()?;
        let mut line = String::new();
        input.read_line(&mut line).ok()?;
        Some(if line.trim().eq_ignore_ascii_case("y") {
            Decision::Allow
        } else {
            Decision::Deny
        })
    }
}

fn main() -> zbus::Result<()> {
    zbus::block_on(async {
        let access = Access::new(Arc::new(Tty(Mutex::new(()))), Duration::from_secs(60));
        let _conn = zbus::connection::Builder::session()?
            .name(BUS_NAME)?
            .serve_at("/org/freedesktop/portal/desktop", access)?
            .build()
            .await?;
        std::future::pending::<()>().await;
        Ok(())
    })
}
