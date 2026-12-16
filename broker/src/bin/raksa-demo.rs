//! แอปทดลอง: ลองเปิดเอง แล้วขอผ่าน broker
use raksa_broker::{ipc, ipc::Request, policy::Action};
use std::io::Read;
use std::os::unix::net::UnixStream;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, socket, folder, file] = args.as_slice() else {
        return Err("usage: raksa-demo <socket> <folder> <file>".into());
    };
    let direct = std::fs::read_to_string(format!("{folder}/{file}"));
    println!("direct={}", if direct.is_ok() { "READ" } else { "blocked" });

    let s = UnixStream::connect(socket)?;
    let (r, _) = ipc::call(
        &s,
        &Request::Request {
            action: Action::Read,
            resource: folder.into(),
            ttl_s: 30,
        },
    )?;
    let Some(token) = r.token else {
        println!("request={}", r.error.unwrap_or_default());
        return Ok(());
    };
    let (r, fd) = ipc::call(
        &s,
        &Request::Open {
            token,
            path: file.into(),
        },
    )?;
    match fd {
        Some(fd) => {
            let mut text = String::new();
            std::fs::File::from(fd).read_to_string(&mut text)?;
            println!("open=ok content={}", text.trim());
        }
        None => println!("open={}", r.error.unwrap_or_default()),
    }
    Ok(())
}
