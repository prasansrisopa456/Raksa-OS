use crate::ipc::{send_response, Request, Response, MAX_LINE};
use crate::policy::{is_clean_absolute, Action, Policy, Risk};
use rustix::fs::{fstat, openat2, FileType, Mode, OFlags, ResolveFlags, CWD};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_CONNECTIONS: usize = 64;
const MAX_TOKENS_PER_SUBJECT: usize = 32;

/// ผู้ขอ — อ่านจากเคอร์เนลทั้งหมด
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    pub uid: u32,
    pub app: String,
}

struct Token {
    subject: Subject,
    resource: PathBuf,
    risk: Risk,
    expires: Instant,
}

pub struct Broker {
    policy: Policy,
    tokens: Mutex<HashMap<String, Token>>,
    audit: Mutex<File>,
    /// `$XDG_RUNTIME_DIR/.flatpak` ของผู้ใช้ที่รัน broker · ไม่ตั้ง = ไม่รับแอป Flatpak
    flatpak_instances: Option<PathBuf>,
}

/// หาชื่อแอป Flatpak จากบันทึกที่ flatpak เขียนไว้ฝั่ง host — ไม่อ่านอะไรจาก root ของผู้ขอเลย
/// แอปใน sandbox เขียนโฟลเดอร์นี้ไม่ได้ · ต้องตรงรายการเดียว และ process หลักของ instance ต้องยังอยู่
/// ใน namespace นั้น (เลข namespace ของ instance ที่ปิดแล้วถูกใช้ซ้ำได้)
fn flatpak_app(instances: &Path, mnt_ns: u64) -> Option<String> {
    let mut found = None;
    for entry in std::fs::read_dir(instances).ok()?.flatten() {
        let dir = entry.path();
        let Ok(text) = std::fs::read(dir.join("bwrapinfo.json")) else {
            continue;
        };
        let Ok(bwrap) = serde_json::from_slice::<Value>(&text) else {
            continue;
        };
        if bwrap["mnt-namespace"].as_u64() != Some(mnt_ns) {
            continue;
        }
        let child = bwrap["child-pid"].as_u64()?;
        if mnt_namespace(&child.to_string()).ok() != Some(mnt_ns) {
            continue;
        }
        let info = std::fs::read_to_string(dir.join("info")).ok()?;
        let name = info
            .lines()
            .skip_while(|l| *l != "[Application]")
            .skip(1)
            .take_while(|l| !l.starts_with('['))
            .find_map(|l| l.strip_prefix("name="))?;
        if found.replace(format!("flatpak:{name}")).is_some() {
            return None;
        }
    }
    found
}

fn mnt_namespace(pid: &str) -> io::Result<u64> {
    Ok(std::fs::metadata(format!("/proc/{pid}/ns/mnt"))?.ino())
}

fn new_token_id() -> io::Result<String> {
    let mut b = [0u8; 16];
    let n = rustix::rand::getrandom(&mut b[..], rustix::rand::GetRandomFlags::empty())?;
    if n != b.len() {
        return Err(io::Error::other("getrandom สั้น"));
    }
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// เปิดไฟล์ธรรมดาใต้ root เท่านั้น: ห้าม symlink, ห้าม `..`, ห้ามออกนอก root
/// ไม่ส่ง fd ของโฟลเดอร์ เพราะผู้รับ openat("..") ต่อได้
fn open_beneath(root: &Path, rel: &Path) -> Result<OwnedFd, &'static str> {
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let dir = openat2(
        CWD,
        root,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )
    .map_err(|_| "open_failed")?;
    let fd = openat2(
        &dir,
        rel,
        flags,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS,
    )
    .map_err(|_| "open_failed")?;
    let st = fstat(&fd).map_err(|_| "open_failed")?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile {
        return Err("not_a_file");
    }
    Ok(fd)
}

fn deny(error: &str) -> Response {
    Response {
        error: Some(error.into()),
        ..Default::default()
    }
}

impl Broker {
    pub fn new(policy: Policy, audit_path: &Path) -> io::Result<Self> {
        let audit = File::options().create(true).append(true).open(audit_path)?;
        Ok(Broker {
            policy,
            tokens: Mutex::new(HashMap::new()),
            audit: Mutex::new(audit),
            flatpak_instances: None,
        })
    }

    pub fn with_flatpak(mut self, instances: PathBuf) -> Self {
        self.flatpak_instances = Some(instances);
        self
    }

    /// ระบุผู้ขอ: process ใน namespace เดียวกับ broker ใช้ path ของโปรแกรม, Flatpak ใช้บันทึกฝั่ง host
    /// ข้อจำกัดต้นแบบ: ใช้ pid (แข่งกันได้ถ้า pid ถูกใช้ซ้ำ) และ uid เดียวกันที่ไม่ถูกกักยังสวมรอยได้
    /// (LD_PRELOAD, ptrace, เขียนบันทึก instance ปลอม) จึงต้องกักแอปที่ไม่ไว้ใจทุกตัว
    fn identify(&self, s: &UnixStream) -> io::Result<Subject> {
        let cred = rustix::net::sockopt::socket_peercred(s)?;
        let uid = cred.uid.as_raw();
        let pid = cred.pid.as_raw_nonzero().get().to_string();
        let ns = mnt_namespace(&pid)?;
        // process ที่สร้าง mount namespace เองวางไฟล์อะไรไว้ path ไหนก็ได้ จึงเชื่อ path ไม่ได้
        let app = if ns == mnt_namespace("self")? {
            std::fs::read_link(format!("/proc/{pid}/exe"))?
                .to_string_lossy()
                .into_owned()
        } else {
            self.flatpak_instances
                .as_deref()
                // บันทึก instance เป็นของผู้ใช้ที่รัน broker เท่านั้น
                .filter(|_| uid == rustix::process::getuid().as_raw())
                .and_then(|dir| flatpak_app(dir, ns))
                .ok_or_else(|| io::Error::other("ผู้ขออยู่ใน mount namespace ที่ไม่รู้จัก"))?
        };
        Ok(Subject { uid, app })
    }

    fn log(&self, who: &Subject, detail: Value, result: &Response) -> io::Result<()> {
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        // ไม่บันทึกรหัสโทเค็น: ใครอ่าน log ได้ต้องเอาไปใช้ต่อไม่ได้
        let line = format!(
            "{}\n",
            json!({"time": at, "uid": who.uid, "app": who.app, "request": detail,
                   "allowed": result.ok, "reason": result.error, "risk": result.risk})
        );
        self.audit.lock().unwrap().write_all(line.as_bytes())
    }

    fn handle(&self, who: &Subject, req: Request) -> (Value, Response, Option<OwnedFd>) {
        match req {
            Request::Request {
                action,
                resource,
                ttl_s,
            } => {
                let detail = json!({"op": "request", "action": action, "resource": resource, "ttl_s": ttl_s});
                (detail, self.issue(who, action, resource, ttl_s), None)
            }
            Request::Open { token, path } => {
                let tokens = self.tokens.lock().unwrap();
                // โทเค็นของคนอื่นตอบเหมือนไม่มีอยู่
                let found = tokens
                    .get(&token)
                    .filter(|t| t.subject == *who && t.expires > Instant::now());
                let Some(t) = found else {
                    return (json!({"op": "open", "path": path}), deny("bad_token"), None);
                };
                let detail = json!({"op": "open", "resource": t.resource, "path": path});
                match open_beneath(&t.resource, &path) {
                    Ok(fd) => {
                        let ok = Response {
                            ok: true,
                            risk: Some(t.risk),
                            ..Default::default()
                        };
                        (detail, ok, Some(fd))
                    }
                    Err(e) => (detail, deny(e), None),
                }
            }
        }
    }

    fn issue(&self, who: &Subject, action: Action, resource: PathBuf, ttl_s: u64) -> Response {
        if !is_clean_absolute(&resource) {
            return deny("bad_resource");
        }
        let grant = match self
            .policy
            .decide(who.uid, &who.app, action, &resource, ttl_s)
        {
            Ok(g) => g,
            Err(e) => return deny(e),
        };
        // ต้นแบบบังคับได้เฉพาะการอ่าน
        if action != Action::Read {
            return deny("not_implemented");
        }
        let Ok(id) = new_token_id() else {
            return deny("internal");
        };
        let mut tokens = self.tokens.lock().unwrap();
        let now = Instant::now();
        tokens.retain(|_, t| t.expires > now);
        if tokens.values().filter(|t| t.subject == *who).count() >= MAX_TOKENS_PER_SUBJECT {
            return deny("too_many_tokens");
        }
        tokens.insert(
            id.clone(),
            Token {
                subject: who.clone(),
                resource,
                risk: grant.risk,
                expires: now + Duration::from_secs(grant.ttl_s),
            },
        );
        Response {
            ok: true,
            token: Some(id),
            expires_in_s: Some(grant.ttl_s),
            risk: Some(grant.risk),
            ..Default::default()
        }
    }

    fn connection(&self, s: UnixStream) -> io::Result<()> {
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        s.set_write_timeout(Some(Duration::from_secs(5)))?;
        let who = self.identify(&s)?;
        let mut reader = BufReader::new(&s);
        loop {
            let mut line = Vec::new();
            (&mut reader)
                .take(MAX_LINE as u64)
                .read_until(b'\n', &mut line)?;
            if !line.ends_with(b"\n") {
                return Ok(()); // ปิดการเชื่อมต่อ หรือยาวเกิน
            }
            let (detail, response, fd) = match serde_json::from_slice::<Request>(&line) {
                Ok(req) => self.handle(&who, req),
                Err(_) => (json!({"op": "invalid"}), deny("bad_request"), None),
            };
            // บันทึกไม่ได้ = ไม่ให้สิทธิ์ (ปิดการเชื่อมต่อโดยไม่ตอบ)
            self.log(&who, detail, &response)?;
            send_response(&s, &response, fd.as_ref())?;
        }
    }

    pub fn serve(self: Arc<Self>, listener: UnixListener) -> io::Result<()> {
        let active = Arc::new(AtomicUsize::new(0));
        for stream in listener.incoming() {
            let stream = stream?;
            if active.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                active.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            let (broker, active) = (self.clone(), active.clone());
            std::thread::spawn(move || {
                if let Err(e) = broker.connection(stream) {
                    eprintln!("connection: {e}");
                }
                active.fetch_sub(1, Ordering::SeqCst);
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatpak_identity_needs_one_live_record() {
        let dir = std::env::temp_dir().join(format!("raksa-fp-{}", std::process::id()));
        let ns = mnt_namespace("self").unwrap();
        let add = |id: &str, pid: u32, name: &str| {
            let d = dir.join(id);
            std::fs::create_dir_all(&d).unwrap();
            let json = json!({"child-pid": pid, "mnt-namespace": ns});
            std::fs::write(d.join("bwrapinfo.json"), json.to_string()).unwrap();
            let info = format!("[Application]\nname={name}\n[Instance]\nname=other\n");
            std::fs::write(d.join("info"), info).unwrap();
        };
        add("dead", 0, "org.dead.App");
        assert_eq!(flatpak_app(&dir, ns), None);
        add("live", std::process::id(), "org.live.App");
        assert_eq!(
            flatpak_app(&dir, ns).as_deref(),
            Some("flatpak:org.live.App")
        );
        assert_eq!(flatpak_app(&dir, ns + 1), None);
        add("twin", std::process::id(), "org.twin.App");
        assert_eq!(flatpak_app(&dir, ns), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
