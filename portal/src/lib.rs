//! backend ของ xdg-desktop-portal: `org.freedesktop.impl.portal.Access` (หน้าต่างถาม อนุญาต/ปฏิเสธ)
//! หน้าต่างเป็นของ backend ไม่ใช่ของแอป: แอปส่งได้แค่ข้อความ ซึ่งเราตัดอักขระควบคุมและจำกัดความยาว
//! และแสดงชื่อแอปที่ portal ระบุจากตัว sandbox (ไม่ใช่ที่แอปบอกเอง) แยกจากข้อความของแอปเสมอ
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use zbus::zvariant::{ObjectPath, OwnedValue};

const MAX_TEXT_CHARS: usize = 300;

/// สิ่งที่คนเห็น: `app_id` มาจาก portal (เชื่อถือได้) ส่วน `*_from_app` เป็นข้อความของแอป ห้ามเชื่อ
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub app_id: String,
    pub title_from_app: String,
    pub subtitle_from_app: String,
    pub body_from_app: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
}

/// ช่องทางถามคนจริง (หน้าต่าง GTK ภายหลัง) · ต้องคืนค่าภายใน `timeout` หรือคืน None (= ไม่มีใครตอบ)
pub trait Prompter: Send + Sync + 'static {
    fn ask(&self, q: Question, timeout: Duration) -> Option<Decision>;
}

/// ตัดอักขระควบคุม (escape, ขึ้นบรรทัดใหม่ ที่ใช้ปลอมหน้าจอ) และจำกัดความยาว
pub fn sanitize(s: &str) -> String {
    let mut out: String = s
        .chars()
        .take(MAX_TEXT_CHARS)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if s.chars().count() > MAX_TEXT_CHARS {
        out.push('…');
    }
    out
}

/// ส่งคำถามเข้า broker (ช่อง portal_ask) ให้ผู้อนุมัติตัวเดียวกับคำขอไฟล์เป็นคนตัดสิน และ broker เป็นผู้บันทึก audit
/// broker รับเฉพาะโปรแกรมที่ตั้งเป็น portal ไว้เท่านั้น (ตรวจจาก exe ของผู้เรียก)
pub struct BrokerPrompter {
    pub socket: std::path::PathBuf,
}

impl Prompter for BrokerPrompter {
    fn ask(&self, q: Question, timeout: Duration) -> Option<Decision> {
        use std::io::{BufRead, Write};
        let s = std::os::unix::net::UnixStream::connect(&self.socket).ok()?;
        // broker รอผู้อนุมัติได้นานสุดเท่า timeout ของมันเอง เผื่อเวลาให้ตอบกลับ
        s.set_read_timeout(Some(timeout + Duration::from_secs(5)))
            .ok()?;
        s.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
        let title = format!("{} {}", q.title_from_app, q.subtitle_from_app);
        let req = serde_json::json!({"op": "portal_ask", "app_id": q.app_id,
            "title": title.trim(), "body": q.body_from_app});
        (&s).write_all(format!("{req}\n").as_bytes()).ok()?;
        let mut line = String::new();
        std::io::BufReader::new(&s).read_line(&mut line).ok()?;
        let r: serde_json::Value = serde_json::from_str(&line).ok()?;
        Some(if r["ok"].as_bool() == Some(true) {
            Decision::Allow
        } else {
            Decision::Deny
        })
    }
}

pub struct Access {
    prompter: Arc<dyn Prompter>,
    timeout: Duration,
}

impl Access {
    pub fn new(prompter: Arc<dyn Prompter>, timeout: Duration) -> Self {
        Access { prompter, timeout }
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Access")]
impl Access {
    /// response: 0 = อนุญาต, 1 = ผู้ใช้ปฏิเสธหรือไม่ตอบ, 2 = ผิดพลาดอื่น
    #[allow(clippy::too_many_arguments)]
    async fn access_dialog(
        &self,
        _handle: ObjectPath<'_>,
        app_id: &str,
        _parent_window: &str,
        title: &str,
        subtitle: &str,
        body: &str,
        _options: HashMap<String, OwnedValue>,
    ) -> (u32, HashMap<String, OwnedValue>) {
        let q = Question {
            app_id: sanitize(app_id),
            title_from_app: sanitize(title),
            subtitle_from_app: sanitize(subtitle),
            body_from_app: sanitize(body),
        };
        let (p, t) = (self.prompter.clone(), self.timeout);
        // ถามคนในเธรดแยก ไม่ให้บล็อกการรับคำขออื่น
        let d = blocking::unblock(move || p.ask(q, t)).await;
        let code = match d {
            Some(Decision::Allow) => 0,
            _ => 1,
        };
        (code, HashMap::new())
    }
}
