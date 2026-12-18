//! ตัวทดสอบเท่านั้น (examples/ ไม่ถูกติดตั้งในภาพระบบ): ผู้อนุมัติที่กดอนุมัติทุกคำขอ
//! ใช้ทดสอบทางครบ portal → broker → ผู้อนุมัติ ในที่ที่ไม่มีคนนั่งกด
use raksa_broker::ipc::{ApproverRequest, ApproverResponse};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

fn ask(
    s: &mut UnixStream,
    r: &mut BufReader<UnixStream>,
    req: &ApproverRequest,
) -> ApproverResponse {
    writeln!(s, "{}", serde_json::to_string(req).unwrap()).unwrap();
    let mut line = String::new();
    r.read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

fn main() {
    let socket = std::env::args()
        .nth(1)
        .expect("usage: approve_all <approver.sock>");
    let mut s = UnixStream::connect(socket).unwrap();
    let mut r = BufReader::new(s.try_clone().unwrap());
    let mut done = HashSet::new();
    loop {
        for p in ask(&mut s, &mut r, &ApproverRequest::List).pending {
            if done.insert(p.id) {
                ask(
                    &mut s,
                    &mut r,
                    &ApproverRequest::Decide {
                        id: p.id,
                        approve: true,
                    },
                );
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
