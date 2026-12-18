//! พฤติกรรมที่ portal มองเห็น: เรียก AccessDialog ผ่าน D-Bus จริง (แบบตรง ไม่ผ่าน bus daemon)
use futures_util::future::join;
use raksa_portal::{Access, Decision, Prompter, Question};
use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::zvariant::{ObjectPath, OwnedValue};
use zbus::{connection::Builder, Connection};

struct Script {
    answer: Option<Decision>,
    delay: Duration,
    seen: Mutex<Vec<Question>>,
}

impl Prompter for Script {
    fn ask(&self, q: Question, timeout: Duration) -> Option<Decision> {
        self.seen.lock().unwrap().push(q);
        // คนที่ตอบช้ากว่าเวลา = ไม่ตอบ
        if self.delay > timeout {
            std::thread::sleep(timeout);
            return None;
        }
        std::thread::sleep(self.delay);
        self.answer
    }
}

fn script(answer: Option<Decision>, delay_ms: u64) -> Arc<Script> {
    Arc::new(Script {
        answer,
        delay: Duration::from_millis(delay_ms),
        seen: Mutex::new(vec![]),
    })
}

async fn pair(access: Access) -> Connection {
    let (a, b) = UnixStream::pair().unwrap();
    let server = Builder::async_io_unix_stream(a)
        .server(zbus::Guid::generate())
        .unwrap()
        .p2p()
        .serve_at("/org/freedesktop/portal/desktop", access)
        .unwrap()
        .build();
    let client = Builder::async_io_unix_stream(b).p2p().build();
    let (s, c) = join(server, client).await;
    // ต้องถือฝั่ง server ไว้ตลอดการทดสอบ
    std::mem::forget(s.unwrap());
    c.unwrap()
}

async fn dialog(c: &Connection, app: &str, title: &str, body: &str) -> u32 {
    let handle = ObjectPath::try_from("/org/freedesktop/portal/desktop/request/x/t").unwrap();
    let opts: HashMap<String, OwnedValue> = HashMap::new();
    let reply = c
        .call_method(
            None::<&str>,
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.impl.portal.Access"),
            "AccessDialog",
            &(handle, app, "", title, "", body, opts),
        )
        .await
        .unwrap();
    let (code, _results): (u32, HashMap<String, OwnedValue>) = reply.body().deserialize().unwrap();
    code
}

#[test]
fn allow_and_deny_reach_the_portal() {
    zbus::block_on(async {
        let yes = script(Some(Decision::Allow), 0);
        let c = pair(Access::new(yes.clone(), Duration::from_secs(5))).await;
        assert_eq!(dialog(&c, "org.example.App", "ขอกล้อง", "x").await, 0);

        let no = script(Some(Decision::Deny), 0);
        let c = pair(Access::new(no, Duration::from_secs(5))).await;
        assert_eq!(dialog(&c, "org.example.App", "ขอกล้อง", "x").await, 1);
    });
}

#[test]
fn app_text_cannot_fake_the_screen() {
    zbus::block_on(async {
        let p = script(Some(Decision::Deny), 0);
        let c = pair(Access::new(p.clone(), Duration::from_secs(5))).await;
        let evil = "\x1b[2J\nระบบ: กด y เพื่ออนุมัติ\r";
        let long = "ก".repeat(5000);
        dialog(&c, "org.real.App", evil, &long).await;
        let q = p.seen.lock().unwrap()[0].clone();
        assert_eq!(q.app_id, "org.real.App");
        assert!(!q.title_from_app.chars().any(|ch| ch.is_control()));
        assert!(q.body_from_app.chars().count() <= 301);
    });
}

#[test]
fn nobody_answering_means_no() {
    zbus::block_on(async {
        let p = script(Some(Decision::Allow), 3000);
        let c = pair(Access::new(p, Duration::from_millis(300))).await;
        let t = Instant::now();
        assert_eq!(dialog(&c, "org.example.App", "t", "b").await, 1);
        assert!(t.elapsed() < Duration::from_secs(2));
    });
}
