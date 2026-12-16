use raksa_broker::{broker::Broker, policy::Policy};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::sync::Arc;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, policy, audit, socket] = args.as_slice() else {
        return Err("usage: raksa-broker <policy.toml> <audit.jsonl> <socket>".into());
    };
    let policy = Policy::parse(&std::fs::read_to_string(policy)?)?;
    let mut broker = Broker::new(policy, Path::new(audit))?;
    if let Some(run) = std::env::var_os("XDG_RUNTIME_DIR") {
        broker = broker.with_flatpak(Path::new(&run).join(".flatpak"));
    }
    let broker = Arc::new(broker);
    let listener = UnixListener::bind(socket)?;
    // ทุกผู้ใช้เชื่อมต่อได้ สิทธิ์ตัดสินจาก uid และแอปในนโยบาย
    std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o666))?;
    Ok(broker.serve(listener)?)
}
