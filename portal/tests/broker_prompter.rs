//! BrokerPrompter คุยกับ broker ตามสัญญาเดียวกับของจริง (ใช้ broker ปลอมบน socket)
use raksa_portal::{BrokerPrompter, Decision, Prompter, Question};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::time::Duration;

fn q() -> Question {
    Question {
        app_id: "org.real.App".into(),
        title_from_app: "t".into(),
        subtitle_from_app: "s".into(),
        body_from_app: "b".into(),
    }
}

/// broker ปลอม: อ่านคำขอหนึ่งบรรทัด ตอบ `reply` แล้วคืนบรรทัดที่ได้รับ
fn fake_broker(
    name: &str,
    reply: &'static str,
) -> (std::path::PathBuf, std::thread::JoinHandle<String>) {
    let path = std::env::temp_dir().join(format!("raksa-bp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let l = UnixListener::bind(&path).unwrap();
    let h = std::thread::spawn(move || {
        let (s, _) = l.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&s).read_line(&mut line).unwrap();
        (&s).write_all(reply.as_bytes()).unwrap();
        line
    });
    (path, h)
}

#[test]
fn sends_portal_ask_and_maps_the_answer() {
    for (name, reply, want) in [
        ("ok", "{\"ok\":true}\n", Some(Decision::Allow)),
        (
            "no",
            "{\"ok\":false,\"error\":\"denied_by_user\"}\n",
            Some(Decision::Deny),
        ),
        ("junk", "nonsense\n", None),
    ] {
        let (path, h) = fake_broker(name, reply);
        let got = BrokerPrompter { socket: path }.ask(q(), Duration::from_secs(5));
        assert_eq!(got, want, "{name}");
        let sent: serde_json::Value = serde_json::from_str(&h.join().unwrap()).unwrap();
        assert_eq!(sent["op"], "portal_ask");
        assert_eq!(sent["app_id"], "org.real.App");
        assert_eq!(sent["title"], "t s");
    }
}

#[test]
fn unreachable_broker_means_no_answer() {
    let p = BrokerPrompter {
        socket: "/nonexistent/broker.sock".into(),
    };
    assert_eq!(p.ask(q(), Duration::from_secs(1)), None);
}
