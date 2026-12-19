use crate::ipc::{
    send_response, ApproverRequest, ApproverResponse, PendingView, Request, Response, WriteMode,
    MAX_LINE,
};
use crate::policy::{is_clean_absolute, Action, Policy, Risk};
use rustix::fs::{
    fstat, ftruncate, openat2, statat, unlinkat, AtFlags, FileType, Mode, OFlags, ResolveFlags, CWD,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_CONNECTIONS: usize = 64;
const MAX_TOKENS_PER_SUBJECT: usize = 32;
const MAX_APPROVER_CONNECTIONS: usize = 4;
/// กันแอปรัวคำขอจนหน้าจออนุมัติท่วม
const MAX_PENDING: usize = 32;
const MAX_PENDING_PER_SUBJECT: usize = 4;

/// ผู้ขอ — อ่านจากเคอร์เนลทั้งหมด
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    pub uid: u32,
    pub app: String,
}

struct Token {
    subject: Subject,
    action: Action,
    resource: PathBuf,
    risk: Risk,
    expires: Instant,
}

/// คำขอเสี่ยงสูงที่รอคนตัดสิน — เก็บเฉพาะสิ่งที่ broker รู้เอง ไม่มีข้อความจากแอป
struct Pending {
    subject: Subject,
    action: Option<Action>,
    resource: PathBuf,
    ttl_s: u64,
    note: Option<String>,
    since: Instant,
    decision: Option<bool>,
}

#[derive(Default)]
struct Approvals {
    next: u64,
    items: HashMap<u64, Pending>,
}

/// ผู้อนุมัติที่เชื่อถือได้: โปรแกรมเดียว (path เต็ม) ที่รันเป็นผู้ใช้เดียวกับ broker
#[derive(Debug, Clone)]
pub struct ApproverConfig {
    pub exe: PathBuf,
    /// รอนานเกินนี้ = ปฏิเสธ
    pub timeout: Duration,
}

pub struct Broker {
    policy: Policy,
    approver: Option<ApproverConfig>,
    /// โปรแกรม portal backend ที่ถามแทนแอปได้ (path เต็ม) · ไม่ตั้ง = ไม่รับ portal_ask
    portal_exe: Option<PathBuf>,
    approvals: Mutex<Approvals>,
    wake: Condvar,
    tokens: Mutex<HashMap<String, Token>>,
    /// ไฟล์ audit + แฮชของบรรทัดล่าสุด (ถือ lock เดียวกัน เพื่อให้โซ่เรียงตามที่เขียนจริง)
    audit: Mutex<(File, String)>,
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
    open_under(root, rel, OFlags::RDONLY, Mode::empty(), None)
}

/// เขียนไฟล์ใต้ root: สร้างใหม่แบบ O_EXCL (ไม่ตาม symlink ที่วางดักไว้) หรือทับไฟล์ธรรมดาเดิม
/// สิทธิ์ไฟล์ใหม่ 0600 · การตัดไฟล์ทำหลังตรวจว่าเป็นไฟล์ธรรมดาแล้วเท่านั้น
fn open_write_beneath(root: &Path, rel: &Path, mode: WriteMode) -> Result<OwnedFd, &'static str> {
    match mode {
        WriteMode::CreateNew => open_under(
            root,
            rel,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL,
            Mode::from_raw_mode(0o600),
            None,
        ),
        WriteMode::Truncate => open_under(root, rel, OFlags::WRONLY, Mode::empty(), Some(())),
    }
}

/// ลบไฟล์ธรรมดาหนึ่งไฟล์ใต้ root: ตรวจโฟลเดอร์แม่ด้วย BENEATH|NO_SYMLINKS แล้ว unlinkat ชื่อสุดท้ายผ่าน fd ของแม่
/// ไม่ใช่ไฟล์ธรรมดา (โฟลเดอร์ ลิงก์ อุปกรณ์) = ไม่ลบ · ถ้าไฟล์ถูกสลับเป็นโฟลเดอร์ระหว่างตรวจกับลบ unlinkat ล้มเอง (EISDIR)
fn delete_beneath(root: &Path, rel: &Path) -> Result<(), &'static str> {
    let comps: Vec<_> = rel.components().collect();
    let clean = !comps.is_empty()
        && comps
            .iter()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
    if !clean {
        return Err("open_failed");
    }
    let name = rel.file_name().ok_or("open_failed")?;
    let parent_rel = rel.parent().unwrap_or(Path::new(""));
    let root_fd = openat2(
        CWD,
        root,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )
    .map_err(|_| "open_failed")?;
    let parent = if parent_rel.as_os_str().is_empty() {
        root_fd
    } else {
        openat2(
            &root_fd,
            parent_rel,
            OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS,
        )
        .map_err(|_| "open_failed")?
    };
    let st = statat(&parent, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| "open_failed")?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile {
        return Err("not_a_file");
    }
    unlinkat(&parent, name, AtFlags::empty()).map_err(|_| "open_failed")
}

fn open_under(
    root: &Path,
    rel: &Path,
    access: OFlags,
    create_mode: Mode,
    truncate: Option<()>,
) -> Result<OwnedFd, &'static str> {
    let flags = access | OFlags::CLOEXEC | OFlags::NONBLOCK;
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
        create_mode,
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS,
    )
    .map_err(|_| "open_failed")?;
    let st = fstat(&fd).map_err(|_| "open_failed")?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile {
        return Err("not_a_file");
    }
    if truncate.is_some() {
        ftruncate(&fd, 0).map_err(|_| "open_failed")?;
    }
    Ok(fd)
}

/// ตัดข้อความของแอปก่อนเก็บลง log/หน้าจอ: อักขระควบคุมกลายเป็นช่องว่าง ยาวเกิน 300 ตัวถูกตัด
fn clip(s: &str) -> String {
    s.chars()
        .take(300)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// ผู้ถามที่ portal ระบุ: app_id ว่าง = โปรแกรมนอก sandbox · รูปแบบแปลก = ปฏิเสธ
fn portal_subject(uid: u32, app_id: &str) -> Option<Subject> {
    let ok = app_id.len() <= 255
        && app_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    ok.then(|| Subject {
        uid,
        app: if app_id.is_empty() {
            "portal:host".into()
        } else {
            format!("flatpak:{app_id}")
        },
    })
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
        // ต่อโซ่จากบรรทัดสุดท้ายที่มีอยู่ (ไฟล์เก่าที่ไม่ใช่ UTF-8 อ่านแบบแทนที่ตัวอักษร ไม่ทำให้ broker สตาร์ตไม่ขึ้น)
        let last = String::from_utf8_lossy(&std::fs::read(audit_path)?)
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .map_or_else(
                || crate::audit::GENESIS.to_string(),
                crate::audit::hash_line,
            );
        Ok(Broker {
            policy,
            approver: None,
            portal_exe: None,
            approvals: Mutex::new(Approvals::default()),
            wake: Condvar::new(),
            tokens: Mutex::new(HashMap::new()),
            audit: Mutex::new((audit, last)),
            flatpak_instances: None,
        })
    }

    /// เปิดทางอนุมัติ: ไม่เรียกฟังก์ชันนี้ = งานเสี่ยงสูงถูกปฏิเสธทั้งหมด
    pub fn with_approver(mut self, cfg: ApproverConfig) -> Self {
        self.approver = Some(cfg);
        self
    }

    /// ให้โปรแกรม portal backend ส่งคำถามสิทธิ์เข้าหน้าจออนุมัติเดียวกัน
    pub fn with_portal(mut self, exe: PathBuf) -> Self {
        self.portal_exe = Some(exe);
        self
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
        let mut guard = self.audit.lock().unwrap();
        let line = json!({"time": at, "uid": who.uid, "app": who.app, "request": detail,
                   "allowed": result.ok, "reason": result.error, "risk": result.risk,
                   "prev": guard.1})
        .to_string();
        guard.0.write_all(format!("{line}\n").as_bytes())?;
        // แฮชขยับเมื่อเขียนสำเร็จเท่านั้น
        guard.1 = crate::audit::hash_line(&line);
        Ok(())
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
            Request::PortalAsk {
                app_id,
                title,
                body,
            } => {
                let detail = json!({"op": "portal_ask", "app_id": clip(&app_id),
                    "title": clip(&title), "body": clip(&body)});
                let is_portal = self.portal_exe.as_deref().map(|p| p.to_string_lossy())
                    == Some(std::borrow::Cow::Borrowed(who.app.as_str()));
                if !is_portal {
                    return (detail, deny("not_portal"), None);
                }
                let Some(asker) = portal_subject(who.uid, &app_id) else {
                    return (detail, deny("bad_app_id"), None);
                };
                let note = format!("{} / {}", clip(&title), clip(&body));
                let r = match self.await_approval(&asker, None, Path::new(""), 0, Some(note)) {
                    Ok(()) => Response {
                        ok: true,
                        ..Default::default()
                    },
                    Err(e) => deny(e),
                };
                (detail, r, None)
            }
            Request::OpenWrite { token, path, mode } => {
                let tokens = self.tokens.lock().unwrap();
                let found = tokens.get(&token).filter(|t| {
                    t.subject == *who && t.expires > Instant::now() && t.action == Action::Write
                });
                let Some(t) = found else {
                    let d = json!({"op": "open_write", "path": path});
                    return (d, deny("bad_token"), None);
                };
                let detail = json!({"op": "open_write", "resource": t.resource,
                    "path": path, "mode": mode});
                match open_write_beneath(&t.resource, &path, mode) {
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
            Request::Delete { token, path } => {
                let tokens = self.tokens.lock().unwrap();
                let found = tokens.get(&token).filter(|t| {
                    t.subject == *who && t.expires > Instant::now() && t.action == Action::Delete
                });
                let Some(t) = found else {
                    return (
                        json!({"op": "delete", "path": path}),
                        deny("bad_token"),
                        None,
                    );
                };
                let detail = json!({"op": "delete", "resource": t.resource, "path": path});
                match delete_beneath(&t.resource, &path) {
                    Ok(()) => {
                        let ok = Response {
                            ok: true,
                            risk: Some(t.risk),
                            ..Default::default()
                        };
                        (detail, ok, None)
                    }
                    Err(e) => (detail, deny(e), None),
                }
            }
            Request::Open { token, path } => {
                let tokens = self.tokens.lock().unwrap();
                // โทเค็นของคนอื่นตอบเหมือนไม่มีอยู่
                // โทเค็นอ่านใช้เขียนไม่ได้ และกลับกัน
                let found = tokens.get(&token).filter(|t| {
                    t.subject == *who && t.expires > Instant::now() && t.action == Action::Read
                });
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
        // ต้นแบบบังคับได้เฉพาะอ่าน เขียน และลบ (เช็คก่อนรออนุมัติ ไม่ให้ผู้ใช้เห็นหน้าจอของสิ่งที่ทำไม่ได้)
        if !matches!(action, Action::Read | Action::Write | Action::Delete) {
            return deny("not_implemented");
        }
        if grant.risk == Risk::High {
            if let Err(e) = self.await_approval(who, Some(action), &resource, grant.ttl_s, None) {
                return deny(e);
            }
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
                action,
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

    /// บล็อกเธรดของคำขอนี้จนมีคนตัดสินหรือหมดเวลา · ไม่ถือ lock ระหว่างรอ
    fn await_approval(
        &self,
        who: &Subject,
        action: Option<Action>,
        resource: &Path,
        ttl_s: u64,
        note: Option<String>,
    ) -> Result<(), &'static str> {
        let Some(cfg) = &self.approver else {
            return Err("approval_required");
        };
        // ผู้อนุมัติขอเองไม่ได้: ไม่มีใครอื่นตัดสินให้ และกันการอนุมัติตัวเอง
        if who.app == cfg.exe.to_string_lossy() {
            return Err("self_approval");
        }
        let mut a = self.approvals.lock().unwrap();
        if a.items.len() >= MAX_PENDING
            || a.items.values().filter(|p| p.subject == *who).count() >= MAX_PENDING_PER_SUBJECT
        {
            return Err("too_many_pending");
        }
        let id = a.next;
        a.next += 1;
        let since = Instant::now();
        a.items.insert(
            id,
            Pending {
                subject: who.clone(),
                action,
                resource: resource.to_path_buf(),
                ttl_s,
                note,
                since,
                decision: None,
            },
        );
        let deadline = since + cfg.timeout;
        loop {
            if let Some(d) = a.items.get(&id).and_then(|p| p.decision) {
                a.items.remove(&id);
                return if d { Ok(()) } else { Err("denied_by_user") };
            }
            let now = Instant::now();
            if now >= deadline {
                a.items.remove(&id);
                return Err("approval_timeout");
            }
            a = self.wake.wait_timeout(a, deadline - now).unwrap().0;
        }
    }

    /// ผู้อนุมัติต้องเป็นผู้ใช้เดียวกับ broker, อยู่ใน namespace เดียวกัน และเป็นโปรแกรมที่ตั้งไว้
    fn identify_approver(&self, s: &UnixStream) -> Result<Subject, &'static str> {
        let cfg = self.approver.as_ref().ok_or("not_approver")?;
        let cred = rustix::net::sockopt::socket_peercred(s).map_err(|_| "not_approver")?;
        let uid = cred.uid.as_raw();
        let pid = cred.pid.as_raw_nonzero().get().to_string();
        let same_ns = mnt_namespace(&pid).ok() == mnt_namespace("self").ok();
        let exe = std::fs::read_link(format!("/proc/{pid}/exe")).map_err(|_| "not_approver")?;
        if uid != rustix::process::getuid().as_raw() || !same_ns || exe != cfg.exe {
            return Err("not_approver");
        }
        Ok(Subject {
            uid,
            app: exe.to_string_lossy().into_owned(),
        })
    }

    fn approver_handle(
        &self,
        who: &Subject,
        req: ApproverRequest,
    ) -> (Option<Value>, ApproverResponse) {
        let mut a = self.approvals.lock().unwrap();
        match req {
            ApproverRequest::List => {
                let mut pending: Vec<PendingView> = a
                    .items
                    .iter()
                    .filter(|(_, p)| p.decision.is_none())
                    .map(|(id, p)| PendingView {
                        id: *id,
                        uid: p.subject.uid,
                        app: p.subject.app.clone(),
                        action: p.action,
                        resource: p.resource.clone(),
                        ttl_s: p.ttl_s,
                        waited_s: p.since.elapsed().as_secs(),
                        note_from_app: p.note.clone(),
                    })
                    .collect();
                pending.sort_by_key(|p| p.id);
                (
                    None,
                    ApproverResponse {
                        ok: true,
                        pending,
                        ..Default::default()
                    },
                )
            }
            ApproverRequest::Decide { id, approve } => {
                let fail = |e: &str| {
                    (
                        Some(json!({"op": "decide", "id": id, "approve": approve})),
                        ApproverResponse {
                            error: Some(e.into()),
                            ..Default::default()
                        },
                    )
                };
                let Some(p) = a.items.get_mut(&id) else {
                    return fail("unknown_id");
                };
                if p.decision.is_some() {
                    return fail("already_decided");
                }
                // กันไว้อีกชั้น: ผู้อนุมัติตัดสินคำขอของโปรแกรมตัวเองไม่ได้
                if p.subject.app == who.app {
                    return fail("self_approval");
                }
                p.decision = Some(approve);
                let detail = json!({"op": "decide", "id": id, "approve": approve,
                    "subject": {"uid": p.subject.uid, "app": p.subject.app},
                    "action": p.action, "resource": p.resource, "ttl_s": p.ttl_s});
                drop(a);
                self.wake.notify_all();
                (
                    Some(detail),
                    ApproverResponse {
                        ok: true,
                        ..Default::default()
                    },
                )
            }
        }
    }

    fn approver_connection(&self, s: UnixStream) -> io::Result<()> {
        s.set_write_timeout(Some(Duration::from_secs(5)))?;
        let who = match self.identify_approver(&s) {
            Ok(w) => w,
            Err(e) => {
                // ผู้ที่ไม่ใช่ผู้อนุมัติมาเคาะประตู = เหตุที่ควรอยู่ใน log
                let stranger = self.identify(&s).unwrap_or(Subject {
                    uid: u32::MAX,
                    app: "unknown".into(),
                });
                self.log(&stranger, json!({"op": "approver_connect"}), &deny(e))?;
                return Ok(());
            }
        };
        let mut reader = BufReader::new(&s);
        loop {
            let mut line = Vec::new();
            (&mut reader)
                .take(MAX_LINE as u64)
                .read_until(b'\n', &mut line)?;
            if !line.ends_with(b"\n") {
                return Ok(());
            }
            let (detail, resp) = match serde_json::from_slice::<ApproverRequest>(&line) {
                Ok(req) => self.approver_handle(&who, req),
                Err(_) => (
                    Some(json!({"op": "invalid"})),
                    ApproverResponse {
                        error: Some("bad_request".into()),
                        ..Default::default()
                    },
                ),
            };
            if let Some(detail) = detail {
                let r = Response {
                    ok: resp.ok,
                    error: resp.error.clone(),
                    ..Default::default()
                };
                // บันทึกไม่ได้ = ไม่ส่งผลการตัดสินกลับ แต่คำขอถูกตัดสินไปแล้ว จึงบันทึกก่อนตอบเท่านั้น
                self.log(&who, detail, &r)?;
            }
            let mut out = serde_json::to_vec(&resp)?;
            out.push(b'\n');
            (&s).write_all(&out)?;
        }
    }

    /// รับผู้อนุมัติบน socket แยกต่างหาก (สิทธิ์ไฟล์ 0600) แอปไม่เห็น socket นี้
    pub fn serve_approver(self: Arc<Self>, listener: UnixListener) -> io::Result<()> {
        let active = Arc::new(AtomicUsize::new(0));
        for stream in listener.incoming() {
            let stream = stream?;
            if active.fetch_add(1, Ordering::SeqCst) >= MAX_APPROVER_CONNECTIONS {
                active.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            let (broker, active) = (self.clone(), active.clone());
            std::thread::spawn(move || {
                if let Err(e) = broker.approver_connection(stream) {
                    eprintln!("approver: {e}");
                }
                active.fetch_sub(1, Ordering::SeqCst);
            });
        }
        Ok(())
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
