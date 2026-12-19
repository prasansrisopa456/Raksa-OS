//! พฤติกรรมที่แอปมองเห็น: รัน broker จริงบน socket จริง
use raksa_broker::broker::{ApproverConfig, Broker};
use raksa_broker::ipc::{ApproverRequest, ApproverResponse, WriteMode};
use raksa_broker::{ipc, ipc::Request, policy::Action, policy::Policy};
use std::io::Read;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

struct Env {
    dir: PathBuf,
}

impl Env {
    fn new(name: &str) -> Env {
        let dir = std::env::temp_dir().join(format!("raksa-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("allowed/sub")).unwrap();
        std::fs::create_dir_all(dir.join("secret")).unwrap();
        std::fs::write(dir.join("allowed/a.txt"), "hello").unwrap();
        std::fs::write(dir.join("secret/s.txt"), "top-secret").unwrap();
        std::os::unix::fs::symlink(dir.join("secret/s.txt"), dir.join("allowed/link")).unwrap();
        std::os::unix::fs::symlink(dir.join("secret"), dir.join("allowed/linkdir")).unwrap();
        Env { dir }
    }

    fn start(&self, app: &Path) -> PathBuf {
        let uid = rustix::process::getuid().as_raw();
        let policy = format!(
            "[[rule]]\nuid={uid}\napp={:?}\naction=\"read\"\nresource={:?}\nmax_ttl_s=60\n",
            app,
            self.dir.join("allowed")
        );
        let broker = Broker::new(
            Policy::parse(&policy).unwrap(),
            &self.dir.join("audit.jsonl"),
        )
        .unwrap();
        let socket = self.dir.join("broker.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        std::thread::spawn(move || Arc::new(broker).serve(listener));
        socket
    }

    fn audit(&self) -> String {
        std::fs::read_to_string(self.dir.join("audit.jsonl")).unwrap()
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn request(s: &UnixStream, resource: PathBuf, ttl_s: u64) -> ipc::Response {
    ipc::call(
        s,
        &Request::Request {
            action: Action::Read,
            resource,
            ttl_s,
        },
    )
    .unwrap()
    .0
}

fn open(s: &UnixStream, token: &str, path: &str) -> (Option<String>, Option<String>) {
    let (r, fd) = ipc::call(
        s,
        &Request::Open {
            token: token.into(),
            path: path.into(),
        },
    )
    .unwrap();
    let text = fd.map(|fd| {
        let mut t = String::new();
        std::fs::File::from(fd).read_to_string(&mut t).unwrap();
        t
    });
    (text, r.error)
}

#[test]
fn grants_only_what_the_token_covers() {
    let env = Env::new("scope");
    let socket = env.start(&std::env::current_exe().unwrap());
    let s = UnixStream::connect(&socket).unwrap();

    assert_eq!(
        request(&s, env.dir.join("secret"), 30).error.as_deref(),
        Some("no_rule")
    );
    let token = request(&s, env.dir.join("allowed"), 30).token.unwrap();
    assert_eq!(open(&s, &token, "a.txt").0.as_deref(), Some("hello"));

    let absolute = env.dir.join("secret/s.txt");
    for bad in [
        "link",
        "linkdir/s.txt",
        "../secret/s.txt",
        absolute.to_str().unwrap(),
        "missing",
    ] {
        assert_eq!(
            open(&s, &token, bad),
            (None, Some("open_failed".into())),
            "{bad}"
        );
    }
    assert_eq!(open(&s, &token, "sub"), (None, Some("not_a_file".into())));
    assert_eq!(open(&s, "0000", "a.txt").1.as_deref(), Some("bad_token"));

    let log = env.audit();
    assert!(log.contains("\"allowed\":true") && log.contains("\"reason\":\"no_rule\""));
    assert!(!log.contains(&token), "รหัสโทเค็นต้องไม่อยู่ใน log");
}

#[test]
fn token_expires() {
    let env = Env::new("ttl");
    let socket = env.start(&std::env::current_exe().unwrap());
    let s = UnixStream::connect(&socket).unwrap();
    let token = request(&s, env.dir.join("allowed"), 1).token.unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert_eq!(open(&s, &token, "a.txt").1.as_deref(), Some("bad_token"));
}

#[test]
fn sandboxed_app_reads_only_through_broker() {
    let env = Env::new("sandbox");
    let demo = std::fs::canonicalize(env!("CARGO_BIN_EXE_raksa-demo")).unwrap();
    let socket = env.start(&demo);
    let run = |folder: &str, file: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_raksa-run"))
            .arg(&demo)
            .arg(&socket)
            .arg(env.dir.join(folder))
            .arg(file)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(
        run("allowed", "a.txt"),
        "direct=blocked\nopen=ok content=hello\n"
    );
    assert_eq!(run("secret", "s.txt"), "direct=blocked\nrequest=no_rule\n");
}

// ---- ด่านอนุมัติ: งานเสี่ยงสูงต้องมีคนกด ----

struct Approval {
    env: Env,
    request_socket: PathBuf,
    approver_socket: PathBuf,
    demo: PathBuf,
}

/// `approver_exe` = โปรแกรมที่ broker ยอมรับเป็นผู้อนุมัติ · None = ไม่เปิดช่องอนุมัติเลย
fn approval_env(name: &str, approver_exe: Option<PathBuf>, timeout_ms: u64) -> Approval {
    approval_env_with(name, approver_exe, timeout_ms, None)
}

fn approval_env_with(
    name: &str,
    approver_exe: Option<PathBuf>,
    timeout_ms: u64,
    portal: Option<PathBuf>,
) -> Approval {
    let env = Env::new(name);
    let demo = std::fs::canonicalize(env!("CARGO_BIN_EXE_raksa-demo")).unwrap();
    let uid = rustix::process::getuid().as_raw();
    // risk = "high" ยกการอ่านขึ้นเป็นงานเสี่ยงสูง (นโยบายยกได้ ลดไม่ได้)
    let policy = format!(
        "[[rule]]\nuid={uid}\napp={:?}\naction=\"read\"\nresource={:?}\nmax_ttl_s=60\nrisk=\"high\"\n",
        demo,
        env.dir.join("allowed")
    );
    let mut broker = Broker::new(
        Policy::parse(&policy).unwrap(),
        &env.dir.join("audit.jsonl"),
    )
    .unwrap();
    if let Some(exe) = portal {
        broker = broker.with_portal(exe);
    }
    if let Some(exe) = approver_exe {
        broker = broker.with_approver(ApproverConfig {
            exe,
            timeout: Duration::from_millis(timeout_ms),
        });
    }
    let broker = Arc::new(broker);
    let request_socket = env.dir.join("broker.sock");
    let approver_socket = env.dir.join("approver.sock");
    let l1 = UnixListener::bind(&request_socket).unwrap();
    let l2 = UnixListener::bind(&approver_socket).unwrap();
    let b = broker.clone();
    std::thread::spawn(move || b.serve(l1));
    std::thread::spawn(move || broker.serve_approver(l2));
    Approval {
        env,
        request_socket,
        approver_socket,
        demo,
    }
}

impl Approval {
    /// เปิดแอปทดลองที่ถูกกักด้วย raksa-run แล้วรอผลในเธรดอื่น
    fn run_app(&self) -> std::thread::JoinHandle<String> {
        let child = Command::new(env!("CARGO_BIN_EXE_raksa-run"))
            .arg(&self.demo)
            .arg(&self.request_socket)
            .arg(self.env.dir.join("allowed"))
            .arg("a.txt")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        std::thread::spawn(move || {
            String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
        })
    }

    fn approver(&self) -> (UnixStream, BufReader<UnixStream>) {
        let s = UnixStream::connect(&self.approver_socket).unwrap();
        let r = BufReader::new(s.try_clone().unwrap());
        (s, r)
    }
}

fn ask(
    s: &mut UnixStream,
    r: &mut BufReader<UnixStream>,
    req: &ApproverRequest,
) -> Option<ApproverResponse> {
    writeln!(s, "{}", serde_json::to_string(req).unwrap()).ok()?;
    let mut line = String::new();
    (r.read_line(&mut line).ok()? > 0).then(|| serde_json::from_str(&line).unwrap())
}

/// รอจนมีคำขอค้างอยู่ แล้วคืนรายการแรก
fn wait_pending(
    s: &mut UnixStream,
    r: &mut BufReader<UnixStream>,
) -> raksa_broker::ipc::PendingView {
    for _ in 0..100 {
        let list = ask(s, r, &ApproverRequest::List).unwrap();
        if let Some(p) = list.pending.into_iter().next() {
            return p;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("ไม่มีคำขอค้าง");
}

#[test]
fn approved_request_gets_the_file() {
    let a = approval_env("approve", Some(std::env::current_exe().unwrap()), 20_000);
    let app = a.run_app();
    let (mut s, mut r) = a.approver();
    let p = wait_pending(&mut s, &mut r);
    // สิ่งที่คนเห็นมาจาก broker: ตัวตนจากเคอร์เนล และสิ่งที่ขอจริง
    assert_eq!(p.app, a.demo.to_string_lossy());
    assert_eq!(p.resource, a.env.dir.join("allowed"));
    assert_eq!(p.action, Some(Action::Read));
    assert_eq!(p.ttl_s, 30);
    let d = ask(
        &mut s,
        &mut r,
        &ApproverRequest::Decide {
            id: p.id,
            approve: true,
        },
    )
    .unwrap();
    assert!(d.ok);
    assert_eq!(
        app.join().unwrap(),
        "direct=blocked\nopen=ok content=hello\n"
    );
    // ตัดสินซ้ำไม่ได้ และรายการหายไปแล้ว
    let again = ask(
        &mut s,
        &mut r,
        &ApproverRequest::Decide {
            id: p.id,
            approve: false,
        },
    )
    .unwrap();
    assert_eq!(again.error.as_deref(), Some("unknown_id"));
    let log = a.env.audit();
    assert!(log.contains("\"op\":\"decide\"") && log.contains("\"approve\":true"));
}

#[test]
fn refused_request_gets_nothing() {
    let a = approval_env("refuse", Some(std::env::current_exe().unwrap()), 20_000);
    let app = a.run_app();
    let (mut s, mut r) = a.approver();
    let p = wait_pending(&mut s, &mut r);
    ask(
        &mut s,
        &mut r,
        &ApproverRequest::Decide {
            id: p.id,
            approve: false,
        },
    )
    .unwrap();
    assert_eq!(
        app.join().unwrap(),
        "direct=blocked\nrequest=denied_by_user\n"
    );
    assert!(a.env.audit().contains("\"approve\":false"));
}

#[test]
fn no_answer_means_no() {
    let a = approval_env("timeout", Some(std::env::current_exe().unwrap()), 800);
    assert_eq!(
        a.run_app().join().unwrap(),
        "direct=blocked\nrequest=approval_timeout\n"
    );
    // ไม่มีอะไรค้างอยู่หลังหมดเวลา
    let (mut s, mut r) = a.approver();
    assert!(ask(&mut s, &mut r, &ApproverRequest::List)
        .unwrap()
        .pending
        .is_empty());
}

#[test]
fn without_an_approver_high_risk_is_refused() {
    let a = approval_env("noapprover", None, 0);
    assert_eq!(
        a.run_app().join().unwrap(),
        "direct=blocked\nrequest=approval_required\n"
    );
}

#[test]
fn only_the_configured_program_can_approve() {
    // ตั้งผู้อนุมัติเป็นโปรแกรมอื่น: โปรเซสทดสอบนี้เชื่อมต่อได้แต่ถูกตัดทิ้งทันที ไม่มีทางกดอนุมัติ
    let a = approval_env("stranger", Some("/usr/bin/not-the-approver".into()), 800);
    let app = a.run_app();
    let (mut s, mut r) = a.approver();
    let got = ask(&mut s, &mut r, &ApproverRequest::List);
    assert!(got.is_none(), "คนแปลกหน้าต้องไม่ได้คำตอบ: {got:?}");
    assert_eq!(
        app.join().unwrap(),
        "direct=blocked\nrequest=approval_timeout\n"
    );
    assert!(a.env.audit().contains("approver_connect"));
}

// ---- เขียนไฟล์ผ่าน broker ----

fn write_env(name: &str, rules: &[&str]) -> (Env, UnixStream) {
    let env = Env::new(name);
    let uid = rustix::process::getuid().as_raw();
    let app = std::env::current_exe().unwrap();
    let policy: String = rules
        .iter()
        .map(|a| {
            format!(
                "[[rule]]\nuid={uid}\napp={:?}\naction=\"{a}\"\nresource={:?}\nmax_ttl_s=60\n",
                app,
                env.dir.join("allowed")
            )
        })
        .collect();
    let broker = Broker::new(
        Policy::parse(&policy).unwrap(),
        &env.dir.join("audit.jsonl"),
    )
    .unwrap();
    let socket = env.dir.join("broker.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    std::thread::spawn(move || Arc::new(broker).serve(listener));
    let s = UnixStream::connect(&socket).unwrap();
    (env, s)
}

fn grant(s: &UnixStream, action: Action, resource: PathBuf) -> ipc::Response {
    ipc::call(
        s,
        &Request::Request {
            action,
            resource,
            ttl_s: 30,
        },
    )
    .unwrap()
    .0
}

/// คืน (เขียนสำเร็จหรือไม่, error)
fn write_file(
    s: &UnixStream,
    token: &str,
    path: &str,
    mode: WriteMode,
    data: &str,
) -> Option<String> {
    let (r, fd) = ipc::call(
        s,
        &Request::OpenWrite {
            token: token.into(),
            path: path.into(),
            mode,
        },
    )
    .unwrap();
    match fd {
        Some(fd) => {
            std::io::Write::write_all(&mut std::fs::File::from(fd), data.as_bytes()).unwrap();
            None
        }
        None => Some(r.error.unwrap()),
    }
}

#[test]
fn write_stays_inside_the_granted_folder() {
    let (env, s) = write_env("write", &["read", "write"]);
    let dir = env.dir.join("allowed");
    let secret = std::fs::read_to_string(env.dir.join("secret/s.txt")).unwrap();
    let w = grant(&s, Action::Write, dir.clone()).token.unwrap();

    // สร้างไฟล์ใหม่ได้ สิทธิ์ 0600 และสร้างซ้ำไม่ได้
    assert_eq!(
        write_file(&s, &w, "new.txt", WriteMode::CreateNew, "hi"),
        None
    );
    assert_eq!(std::fs::read_to_string(dir.join("new.txt")).unwrap(), "hi");
    let perm = std::os::unix::fs::PermissionsExt::mode(
        &std::fs::metadata(dir.join("new.txt"))
            .unwrap()
            .permissions(),
    );
    assert_eq!(perm & 0o777, 0o600);
    assert_eq!(
        write_file(&s, &w, "new.txt", WriteMode::CreateNew, "x").as_deref(),
        Some("open_failed")
    );
    // ทับไฟล์เดิมได้ตัดทิ้งก่อนเขียน
    assert_eq!(write_file(&s, &w, "a.txt", WriteMode::Truncate, "Z"), None);
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "Z");

    // ลิงก์ที่วางดักไว้ / ออกนอกโฟลเดอร์ / ไม่ใช่ไฟล์ธรรมดา / ไม่มีไฟล์
    let absolute = env.dir.join("secret/s.txt");
    for (path, mode, want) in [
        ("link", WriteMode::CreateNew, "open_failed"),
        ("link", WriteMode::Truncate, "open_failed"),
        ("linkdir/s.txt", WriteMode::Truncate, "open_failed"),
        ("linkdir/new", WriteMode::CreateNew, "open_failed"),
        ("../secret/s.txt", WriteMode::Truncate, "open_failed"),
        ("../secret/new", WriteMode::CreateNew, "open_failed"),
        (
            absolute.to_str().unwrap(),
            WriteMode::Truncate,
            "open_failed",
        ),
        // เคอร์เนลปฏิเสธการเปิดโฟลเดอร์เพื่อเขียนเอง (EISDIR)
        ("sub", WriteMode::Truncate, "open_failed"),
        ("missing", WriteMode::Truncate, "open_failed"),
        ("nodir/x", WriteMode::CreateNew, "open_failed"),
    ] {
        assert_eq!(
            write_file(&s, &w, path, mode, "PWNED").as_deref(),
            Some(want),
            "{path}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(env.dir.join("secret/s.txt")).unwrap(),
        secret
    );
    assert!(!env.dir.join("secret/new").exists());
    assert!(env.audit().contains("\"op\":\"open_write\""));
}

#[test]
fn read_and_write_tokens_do_not_mix() {
    let (env, s) = write_env("mix", &["read", "write"]);
    let dir = env.dir.join("allowed");
    let r = grant(&s, Action::Read, dir.clone()).token.unwrap();
    let w = grant(&s, Action::Write, dir).token.unwrap();
    assert_eq!(
        write_file(&s, &r, "a.txt", WriteMode::Truncate, "x").as_deref(),
        Some("bad_token")
    );
    assert_eq!(open(&s, &w, "a.txt").1.as_deref(), Some("bad_token"));
    assert_eq!(
        std::fs::read_to_string(env.dir.join("allowed/a.txt")).unwrap(),
        "hello"
    );
}

#[test]
fn write_needs_its_own_rule() {
    let (env, s) = write_env("norule", &["read"]);
    let r = grant(&s, Action::Write, env.dir.join("allowed"));
    assert_eq!(r.error.as_deref(), Some("no_rule"));
}

// ---- คำถามสิทธิ์จาก portal เข้าหน้าจออนุมัติเดียวกัน ----

fn portal_ask(a: &Approval, app_id: &str, title: &str) -> std::thread::JoinHandle<ipc::Response> {
    let s = UnixStream::connect(&a.request_socket).unwrap();
    let req = Request::PortalAsk {
        app_id: app_id.into(),
        title: title.into(),
        body: "b".into(),
    };
    std::thread::spawn(move || ipc::call(&s, &req).unwrap().0)
}

#[test]
fn portal_question_goes_through_the_same_approver() {
    let me = std::env::current_exe().unwrap();
    let a = approval_env_with("portal-yes", Some(me.clone()), 20_000, Some(me));
    let (mut s, mut r) = a.approver();
    let ask = portal_ask(&a, "org.real.App", "\x1b[2Jกด y\nอนุมัติ");
    let p = wait_pending(&mut s, &mut r);
    // ตัวตนมาจากที่ portal ระบุ ไม่ใช่โปรแกรมที่ส่งข้อความมา · ข้อความของแอปถูกกรอง
    assert_eq!(p.app, "flatpak:org.real.App");
    assert_eq!(p.action, None);
    let note = p.note_from_app.clone().unwrap();
    assert!(!note.chars().any(|c| c.is_control()), "{note:?}");
    ask_decide(&mut s, &mut r, p.id, true);
    assert!(ask.join().unwrap().ok);

    let ask = portal_ask(&a, "org.real.App", "t");
    let p = wait_pending(&mut s, &mut r);
    ask_decide(&mut s, &mut r, p.id, false);
    assert_eq!(ask.join().unwrap().error.as_deref(), Some("denied_by_user"));
    let log = a.env.audit();
    assert!(log.contains("portal_ask") && log.contains("\"approve\":true"));
}

fn ask_decide(s: &mut UnixStream, r: &mut BufReader<UnixStream>, id: u64, approve: bool) {
    let d = ask(s, r, &ApproverRequest::Decide { id, approve }).unwrap();
    assert!(d.ok, "{d:?}");
}

#[test]
fn only_the_portal_program_may_ask_for_a_portal() {
    // ไม่ตั้ง portal เลย / ตั้งเป็นโปรแกรมอื่น: ผู้เรียกที่ไม่ใช่ portal ถูกปฏิเสธทันที ไม่มีอะไรค้างให้คนกด
    for (name, portal) in [("np1", None), ("np2", Some("/usr/bin/not-portal".into()))] {
        let me = std::env::current_exe().unwrap();
        let a = approval_env_with(name, Some(me), 20_000, portal);
        let got = portal_ask(&a, "org.evil.App", "t").join().unwrap();
        assert_eq!(got.error.as_deref(), Some("not_portal"), "{name}");
        let (mut s, mut r) = a.approver();
        assert!(ask(&mut s, &mut r, &ApproverRequest::List)
            .unwrap()
            .pending
            .is_empty());
    }
}

#[test]
fn portal_app_id_must_be_well_formed() {
    let me = std::env::current_exe().unwrap();
    let a = approval_env_with("badid", Some(me.clone()), 20_000, Some(me));
    for bad in ["../x", "a b", "org.x\nApp", &"a".repeat(300)] {
        let got = portal_ask(&a, bad, "t").join().unwrap();
        assert_eq!(got.error.as_deref(), Some("bad_app_id"), "{bad:?}");
    }
}

// ---- ลบไฟล์ผ่าน broker ----

/// broker ที่มีกฎลบ · approver = Some → เปิดผู้อนุมัติจริง (examples/approve_all เป็นโปรเซสแยก) · คืน (env, ซ็อกเก็ต, ตัวอนุมัติ)
fn delete_env(name: &str, with_approver: bool) -> (Env, UnixStream, Option<std::process::Child>) {
    let env = Env::new(name);
    let uid = rustix::process::getuid().as_raw();
    let app = std::env::current_exe().unwrap();
    let policy = format!(
        "[[rule]]\nuid={uid}\napp={:?}\naction=\"delete\"\nresource={:?}\nmax_ttl_s=60\n\
         [[rule]]\nuid={uid}\napp={:?}\naction=\"read\"\nresource={:?}\nmax_ttl_s=60\n",
        app,
        env.dir.join("allowed"),
        app,
        env.dir.join("allowed")
    );
    let mut broker = Broker::new(
        Policy::parse(&policy).unwrap(),
        &env.dir.join("audit.jsonl"),
    )
    .unwrap();
    // cargo test สร้าง examples ให้ในโฟลเดอร์ target (ไฟล์เทสต์อาจอยู่ใน build-dir แยก จึงไม่ใช้ตำแหน่งของ current_exe)
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target"));
    let approve_all = target.join("debug/examples/approve_all");
    let approver_socket = env.dir.join("approver.sock");
    let mut child = None;
    if with_approver {
        let exe = std::fs::canonicalize(&approve_all).expect("ต้องมี examples/approve_all");
        broker = broker.with_approver(ApproverConfig {
            exe: exe.clone(),
            timeout: Duration::from_secs(20),
        });
    }
    let broker = Arc::new(broker);
    let socket = env.dir.join("broker.sock");
    let l1 = UnixListener::bind(&socket).unwrap();
    let b = broker.clone();
    std::thread::spawn(move || b.serve(l1));
    if with_approver {
        let l2 = UnixListener::bind(&approver_socket).unwrap();
        std::thread::spawn(move || broker.serve_approver(l2));
        child = Some(
            Command::new(&approve_all)
                .arg(&approver_socket)
                .spawn()
                .unwrap(),
        );
    }
    let s = UnixStream::connect(&socket).unwrap();
    (env, s, child)
}

fn delete_file(s: &UnixStream, token: &str, path: &str) -> Option<String> {
    let (r, _) = ipc::call(
        s,
        &Request::Delete {
            token: token.into(),
            path: path.into(),
        },
    )
    .unwrap();
    (!r.ok).then(|| r.error.unwrap())
}

#[test]
fn delete_needs_a_person_and_stays_inside_the_folder() {
    let (env, s, child) = delete_env("delete", true);
    let mut child = child.unwrap();
    let dir = env.dir.join("allowed");
    std::fs::write(dir.join("gone.txt"), "x").unwrap();
    std::fs::write(dir.join("sub/deep.txt"), "x").unwrap();
    let secret = env.dir.join("secret/s.txt");

    let g = grant(&s, Action::Delete, dir.clone());
    assert!(g.ok, "{:?}", g.error);
    assert_eq!(g.risk, Some(raksa_broker::policy::Risk::High));
    let t = g.token.unwrap();

    assert_eq!(delete_file(&s, &t, "gone.txt"), None);
    assert!(!dir.join("gone.txt").exists());
    assert_eq!(delete_file(&s, &t, "sub/deep.txt"), None);
    assert!(!dir.join("sub/deep.txt").exists());

    // ลิงก์ (ลบตัวลิงก์ก็ไม่ลบ) / โฟลเดอร์ / ผ่านลิงก์ / ออกนอก / path เต็ม / ไม่มีไฟล์ / ว่าง
    let absolute = secret.to_str().unwrap().to_string();
    for (path, want) in [
        ("link", "not_a_file"),
        ("sub", "not_a_file"),
        ("linkdir/s.txt", "open_failed"),
        ("../secret/s.txt", "open_failed"),
        (absolute.as_str(), "open_failed"),
        ("missing", "open_failed"),
        ("", "open_failed"),
        (".", "open_failed"),
    ] {
        assert_eq!(delete_file(&s, &t, path).as_deref(), Some(want), "{path:?}");
    }
    assert!(secret.exists());
    assert!(dir.join("link").symlink_metadata().is_ok());
    assert!(dir.join("sub").is_dir());

    // โทเค็นลบเปิดอ่านไม่ได้ และโทเค็นอ่านลบไม่ได้
    assert_eq!(open(&s, &t, "a.txt").1.as_deref(), Some("bad_token"));
    let r = grant(&s, Action::Read, dir.clone()).token.unwrap();
    assert_eq!(delete_file(&s, &r, "a.txt").as_deref(), Some("bad_token"));
    assert!(dir.join("a.txt").exists());
    assert!(env.audit().contains("\"op\":\"delete\""));
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn delete_without_an_approver_is_refused() {
    let (env, s, _) = delete_env("delete-noapp", false);
    let g = grant(&s, Action::Delete, env.dir.join("allowed"));
    assert!(!g.ok);
    assert_eq!(g.error.as_deref(), Some("approval_required"));
    assert!(env.dir.join("allowed/a.txt").exists());
}

// ---- audit แบบโซ่แฮช ----

#[test]
fn audit_is_a_hash_chain_that_survives_restart_and_catches_edits() {
    let (env, s) = write_env("chain", &["read", "write"]);
    let dir = env.dir.join("allowed");
    let t = grant(&s, Action::Read, dir.clone()).token.unwrap();
    let _ = open(&s, &t, "a.txt");
    let _ = open(&s, &t, "missing");
    let _ = grant(&s, Action::Read, env.dir.join("secret"));

    let v = raksa_broker::audit::verify(&env.audit()).unwrap();
    assert!(v.lines >= 4, "{}", v.lines);
    assert_eq!(v.unchained, 0);

    // broker เริ่มใหม่บนไฟล์เดิม โซ่ต้องต่อจากบรรทัดสุดท้าย
    let b2 = Broker::new(Policy::default(), &env.dir.join("audit.jsonl")).unwrap();
    let sock2 = env.dir.join("b2.sock");
    let l = UnixListener::bind(&sock2).unwrap();
    std::thread::spawn(move || Arc::new(b2).serve(l));
    let s2 = UnixStream::connect(&sock2).unwrap();
    let r = grant(&s2, Action::Read, dir.clone());
    assert!(!r.ok);
    let v2 = raksa_broker::audit::verify(&env.audit()).unwrap();
    assert!(v2.lines > v.lines);

    // แก้ข้อความกลางไฟล์ / ลบบรรทัด → ตรวจจับได้
    let text = env.audit();
    let edited = text.replacen("\"allowed\":false", "\"allowed\":true", 1);
    assert!(raksa_broker::audit::verify(&edited).is_err());
    let mut lines: Vec<&str> = text.lines().collect();
    lines.remove(1);
    assert!(raksa_broker::audit::verify(&lines.join("\n")).is_err());
}
