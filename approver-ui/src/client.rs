//! ฝั่งผู้อนุมัติของ broker: ถามรายการที่รออยู่ และส่งคำตัดสิน
use raksa_broker::ipc::{ApproverRequest, ApproverResponse, PendingView};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

pub struct Client {
    s: UnixStream,
    r: BufReader<UnixStream>,
}

impl Client {
    pub fn connect(socket: &Path) -> std::io::Result<Client> {
        let s = UnixStream::connect(socket)?;
        let r = BufReader::new(s.try_clone()?);
        Ok(Client { s, r })
    }

    fn ask(&mut self, req: &ApproverRequest) -> std::io::Result<ApproverResponse> {
        writeln!(self.s, "{}", serde_json::to_string(req)?)?;
        let mut line = String::new();
        if self.r.read_line(&mut line)? == 0 {
            // broker ตัดการเชื่อมต่อ: โปรแกรมนี้ไม่ใช่ผู้อนุมัติที่ broker ตั้งไว้ หรือ broker ปิดแล้ว
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        Ok(serde_json::from_str(&line)?)
    }

    pub fn list(&mut self) -> std::io::Result<Vec<PendingView>> {
        Ok(self.ask(&ApproverRequest::List)?.pending)
    }

    /// Ok(true) = broker รับคำตัดสิน · Ok(false) = ไม่รับ (หมดเวลาไปแล้ว หรือถูกตัดสินแล้ว)
    pub fn decide(&mut self, id: u64, approve: bool) -> std::io::Result<bool> {
        Ok(self.ask(&ApproverRequest::Decide { id, approve })?.ok)
    }
}
