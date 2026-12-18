use raksa_broker::{
    broker::{ApproverConfig, Broker},
    policy::Policy,
};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const USAGE: &str = "usage: raksa-broker <policy.toml> <audit.jsonl> <socket> \
    [<approver.sock> <approver-program> [timeout_s [<portal-program>]]]";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (policy, audit, socket, approver) = match args.as_slice() {
        [p, a, s] => (p, a, s, None),
        [p, a, s, sock, exe] => (p, a, s, Some((sock, exe, 60, None))),
        [p, a, s, sock, exe, t] => (p, a, s, Some((sock, exe, t.parse()?, None))),
        [p, a, s, sock, exe, t, portal] => (p, a, s, Some((sock, exe, t.parse()?, Some(portal)))),
        _ => return Err(USAGE.into()),
    };
    let policy = Policy::parse(&std::fs::read_to_string(policy)?)?;
    let mut broker = Broker::new(policy, Path::new(audit))?;
    if let Some(run) = std::env::var_os("XDG_RUNTIME_DIR") {
        broker = broker.with_flatpak(Path::new(&run).join(".flatpak"));
    }
    let approver_listener = match approver {
        Some((sock, exe, timeout_s, portal)) => {
            if let Some(portal) = portal {
                broker = broker.with_portal(std::fs::canonicalize(portal)?);
            }
            // ต้องเป็น path จริงของโปรแกรม เพราะ broker เทียบกับ /proc/<pid>/exe
            broker = broker.with_approver(ApproverConfig {
                exe: std::fs::canonicalize(exe)?,
                timeout: Duration::from_secs(timeout_s),
            });
            let l = UnixListener::bind(sock)?;
            // เฉพาะเจ้าของ: แอปที่รันเป็นผู้ใช้อื่นไม่เห็นช่องนี้
            std::fs::set_permissions(sock, std::fs::Permissions::from_mode(0o600))?;
            Some(l)
        }
        None => None,
    };
    let broker = Arc::new(broker);
    let listener = UnixListener::bind(socket)?;
    // ทุกผู้ใช้เชื่อมต่อได้ สิทธิ์ตัดสินจาก uid และแอปในนโยบาย
    std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o666))?;
    if let Some(l) = approver_listener {
        let b = broker.clone();
        std::thread::spawn(move || {
            if let Err(e) = b.serve_approver(l) {
                eprintln!("approver: {e}");
            }
        });
    }
    Ok(broker.serve(listener)?)
}
