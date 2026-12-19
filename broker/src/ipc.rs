//! ข้อความ JSON หนึ่งบรรทัดต่อหนึ่งคำขอ บน Unix socket · ไฟล์ที่เปิดแล้วส่งกลับเป็น fd (SCM_RIGHTS)
use crate::policy::{Action, Risk};
use rustix::net::{
    recvmsg, sendmsg, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags,
};
use serde::{Deserialize, Serialize};
use std::io::{self, IoSlice, IoSliceMut, Write};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

pub const MAX_LINE: usize = 8 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// ขอโทเค็นสิทธิ์ — ไม่มีช่องให้บอกว่าตัวเองคือใคร broker อ่านจากเคอร์เนลเอง
    Request {
        action: Action,
        resource: PathBuf,
        ttl_s: u64,
    },
    /// ใช้โทเค็นเปิดไฟล์หนึ่งไฟล์ใต้ resource ที่ได้รับ
    Open { token: String, path: PathBuf },
    /// คำถามสิทธิ์จาก portal backend (ไม่เกี่ยวกับไฟล์) · รับเฉพาะโปรแกรม portal ที่ตั้งไว้เท่านั้น
    /// `app_id` เชื่อได้เพราะผู้ส่งคือ portal ซึ่งอ่านจาก sandbox · title/body เป็นข้อความของแอป ไม่ยืนยัน
    PortalAsk {
        app_id: String,
        title: String,
        body: String,
    },
    /// ใช้โทเค็นลบหนึ่งไฟล์ธรรมดาใต้ resource · ไม่ลบโฟลเดอร์ ไม่ตามลิงก์ · ไม่มี fd ส่งกลับ
    Delete { token: String, path: PathBuf },
    /// ใช้โทเค็นเขียนหนึ่งไฟล์ใต้ resource · ไม่สร้างโฟลเดอร์ ไม่ตามลิงก์
    OpenWrite {
        token: String,
        path: PathBuf,
        mode: WriteMode,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WriteMode {
    /// สร้างไฟล์ใหม่ ถ้ามีอยู่แล้วล้มเหลว (ไม่ทับของเดิมโดยไม่ตั้งใจ)
    CreateNew,
    /// ทับไฟล์ธรรมดาที่มีอยู่ (ตัดเหลือ 0 ไบต์) ไม่สร้างใหม่
    Truncate,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Response {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in_s: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk: Option<Risk>,
}

/// ช่องของผู้อนุมัติ (หน้าจออนุมัติ) — แยก socket จากแอป · ข้อความที่แสดงให้คนอ่านมาจากฝั่ง broker ทั้งหมด
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum ApproverRequest {
    /// ขอรายการคำขอที่รออยู่
    List,
    /// ตัดสินคำขอหนึ่งรายการ · อนุมัติได้เฉพาะตามที่แอปขอมา แก้ resource/เวลาไม่ได้
    Decide { id: u64, approve: bool },
}

/// คำขอที่รออนุมัติ ตามที่ broker อ่านจากเคอร์เนลและนโยบาย
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PendingView {
    pub id: u64,
    pub uid: u32,
    pub app: String,
    /// None = คำถามสิทธิ์จาก portal (ไม่ใช่การเข้าถึงไฟล์)
    pub action: Option<Action>,
    pub resource: PathBuf,
    pub ttl_s: u64,
    pub waited_s: u64,
    /// ข้อความที่แอปส่งมา (เฉพาะคำถามจาก portal) ต้องแสดงแยกเป็น "ไม่ยืนยัน"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_from_app: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ApproverResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending: Vec<PendingView>,
}

pub fn send_response(s: &UnixStream, r: &Response, fd: Option<&OwnedFd>) -> io::Result<()> {
    let mut line = serde_json::to_vec(r)?;
    line.push(b'\n');
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    let fds;
    if let Some(fd) = fd {
        fds = [fd.as_fd()];
        control.push(SendAncillaryMessage::ScmRights(&fds));
    }
    let n = sendmsg(s, &[IoSlice::new(&line)], &mut control, SendFlags::NOSIGNAL)?;
    (&*s).write_all(&line[n..])
}

/// ฝั่งแอป: ส่งคำขอหนึ่งครั้ง รับคำตอบและ fd (ถ้ามี)
pub fn call(s: &UnixStream, req: &Request) -> io::Result<(Response, Option<OwnedFd>)> {
    let mut line = serde_json::to_vec(req)?;
    line.push(b'\n');
    (&*s).write_all(&line)?;

    let mut got = Vec::new();
    let mut file = None;
    while !got.ends_with(b"\n") {
        let mut buf = [0u8; 1024];
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = RecvAncillaryBuffer::new(&mut space);
        let msg = recvmsg(
            s,
            &mut [IoSliceMut::new(&mut buf)],
            &mut control,
            RecvFlags::CMSG_CLOEXEC,
        )?;
        for m in control.drain() {
            if let RecvAncillaryMessage::ScmRights(mut fds) = m {
                file = fds.next();
            }
        }
        if msg.bytes == 0 || got.len() > MAX_LINE {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        got.extend_from_slice(&buf[..msg.bytes]);
    }
    Ok((serde_json::from_slice(&got)?, file))
}
