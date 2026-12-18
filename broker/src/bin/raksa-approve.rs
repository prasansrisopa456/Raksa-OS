//! หน้าต่างอนุมัติแบบข้อความ (ชุดแรก) — ข้อความที่แสดงมาจาก broker ทั้งหมด แอปแต่งเองไม่ได้
//! ใช้ /dev/tty ถามคน เพื่อให้ stdin ของโปรแกรมอื่นสวมรอยตอบแทนไม่ได้
use raksa_broker::ipc::{ApproverRequest, ApproverResponse, PendingView};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

fn ask(
    s: &mut UnixStream,
    r: &mut BufReader<UnixStream>,
    req: &ApproverRequest,
) -> Result<ApproverResponse, Box<dyn std::error::Error>> {
    writeln!(s, "{}", serde_json::to_string(req)?)?;
    let mut line = String::new();
    if r.read_line(&mut line)? == 0 {
        return Err("broker ไม่ยอมรับโปรแกรมนี้เป็นผู้อนุมัติ หรือปิดการเชื่อมต่อ".into());
    }
    Ok(serde_json::from_str(&line)?)
}

/// ตัดอักขระควบคุมออก กันชื่อ/path แปลกๆ หลอกหน้าจอ (เช่น escape sequence)
fn plain(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

fn action_th(p: &PendingView) -> &'static str {
    use raksa_broker::policy::Action::*;
    match p.action {
        Some(Read) => "อ่านไฟล์",
        Some(Write) => "เขียนไฟล์",
        Some(Delete) => "ลบไฟล์",
        Some(NetSend) => "ส่งข้อมูลออกเครือข่าย",
        None => "สิทธิ์ผ่าน portal (เช่น กล้อง ตำแหน่ง)",
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let socket = std::env::args()
        .nth(1)
        .ok_or("usage: raksa-approve <approver.sock>")?;
    let mut s = UnixStream::connect(socket)?;
    let mut r = BufReader::new(s.try_clone()?);
    let mut tty_in = BufReader::new(std::fs::File::open("/dev/tty")?);
    let mut tty_out = std::fs::OpenOptions::new().write(true).open("/dev/tty")?;
    let mut seen = HashSet::new();
    loop {
        for p in ask(&mut s, &mut r, &ApproverRequest::List)?.pending {
            if !seen.insert(p.id) {
                continue;
            }
            writeln!(
                tty_out,
                "\n=== คำขออนุมัติ #{} ===\nแอป      : {}\nผู้ใช้    : uid {}\nต้องการ  : {}\nที่       : {}\nนาน      : {} วินาที\nรอมา     : {} วินาที",
                p.id, plain(&p.app), p.uid, action_th(&p), plain(&p.resource.to_string_lossy()), p.ttl_s, p.waited_s
            )?;
            if let Some(note) = &p.note_from_app {
                writeln!(tty_out, "ข้อความจากแอป (ไม่ยืนยัน): {}", plain(note))?;
            }
            write!(tty_out, "อนุมัติหรือไม่? [y = อนุมัติ / อย่างอื่น = ปฏิเสธ]: ")?;
            tty_out.flush()?;
            let mut answer = String::new();
            tty_in.read_line(&mut answer)?;
            let approve = answer.trim().eq_ignore_ascii_case("y");
            let d = ask(
                &mut s,
                &mut r,
                &ApproverRequest::Decide { id: p.id, approve },
            )?;
            // หมดเวลาไปแล้วระหว่างรอคนตอบ = broker ตอบ unknown_id
            writeln!(
                tty_out,
                "{}",
                match (d.ok, approve) {
                    (true, true) => "อนุมัติแล้ว".to_string(),
                    (true, false) => "ปฏิเสธแล้ว".to_string(),
                    (false, _) => format!("ไม่สำเร็จ: {}", d.error.unwrap_or_default()),
                }
            )?;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
