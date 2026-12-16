//! พฤติกรรมที่แอปมองเห็น: รัน broker จริงบน socket จริง
use raksa_broker::{broker::Broker, ipc, ipc::Request, policy::Action, policy::Policy};
use std::io::Read;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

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
