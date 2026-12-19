//! ดู/เพิ่ม/ลบกฎสิทธิ์ และอ่านสรุป audit เป็นภาษาไทย
//! การแก้ไฟล์นโยบายทำได้เท่าที่ผู้รันเขียนไฟล์ได้ (ปกติ /etc/raksa = ผู้ดูแล, ใช้ sudo) — โปรแกรมนี้ไม่ข้ามสิทธิ์ใดๆ
use raksa_broker::perms;
use raksa_broker::policy::{Action, Risk, Rule};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

const USAGE: &str = "ใช้: raksa-perms [--policy ไฟล์] [--audit ไฟล์] <คำสั่ง>
  list                          แสดงกฎทั้งหมด
  add --uid N --app APP --action read|write|delete|net_send --resource /โฟลเดอร์ --ttl วินาที [--risk low|medium|high]
  remove N                      ลบกฎลำดับที่ N (ตามที่ list แสดง)
  log [จำนวน]                   สรุปรายการล่าสุดใน audit (ค่าตั้งต้น 20)
  verify [--anchor ไฟล์] [--save]  ตรวจโซ่แฮชของ audit · --anchor เทียบกับหัวโซ่ที่จดไว้ (จับการตัดท้าย/เขียนทับทั้งไฟล์) · --save จดหัวโซ่ใหม่ลงไฟล์นั้นเมื่อผ่านแล้ว\n                                ไฟล์ anchor ต้องอยู่ที่ผู้ใช้ของ broker แก้ไม่ได้ (เช่น /etc/raksa/ ของ root) หรือคัดลอกบรรทัด head ไปเก็บเครื่องอื่น";

fn parse_action(s: &str) -> Result<Action, String> {
    serde_json::from_value(s.into()).map_err(|_| format!("action ไม่ถูกต้อง: {s}"))
}

fn parse_risk(s: &str) -> Result<Risk, String> {
    serde_json::from_value(s.into()).map_err(|_| format!("risk ไม่ถูกต้อง: {s}"))
}

/// เขียนไฟล์ใหม่ทีเดียว (ไฟล์ชั่วคราวข้างๆ แล้ว rename) กัน broker อ่านไฟล์ครึ่งๆ กลางๆ
fn write_atomic(path: &PathBuf, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp).map_err(|e| format!("เขียน {} ไม่ได้: {e}", tmp.display()))?;
    f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn run() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let take = |name: &str, args: &mut Vec<String>| -> Option<String> {
        let i = args.iter().position(|a| a == name)?;
        if i + 1 >= args.len() {
            return None;
        }
        args.remove(i);
        Some(args.remove(i))
    };
    let policy = PathBuf::from(
        take("--policy", &mut args).unwrap_or_else(|| "/etc/raksa/broker-policy.toml".into()),
    );
    let audit = take("--audit", &mut args)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let base = std::env::var("XDG_STATE_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| {
                    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/state")
                });
            base.join("raksa/audit.jsonl")
        });
    let cmd = if args.is_empty() {
        return Err(USAGE.into());
    } else {
        args.remove(0)
    };
    let read_policy =
        || fs::read_to_string(&policy).map_err(|e| format!("อ่าน {} ไม่ได้: {e}", policy.display()));
    match cmd.as_str() {
        "list" => print!("{}", perms::list(&read_policy()?)?),
        "add" => {
            let mut need = |k: &str| take(k, &mut args).ok_or(format!("ขาด {k}\n{USAGE}"));
            let rule = Rule {
                uid: need("--uid")?.parse().map_err(|_| "uid ต้องเป็นตัวเลข")?,
                app: need("--app")?,
                action: parse_action(&need("--action")?)?,
                resource: PathBuf::from(need("--resource")?),
                max_ttl_s: need("--ttl")?.parse().map_err(|_| "ttl ต้องเป็นตัวเลข")?,
                risk: take("--risk", &mut args)
                    .map(|r| parse_risk(&r))
                    .transpose()?,
            };
            write_atomic(&policy, &perms::add(&read_policy()?, rule)?)?;
            println!(
                "เพิ่มกฎแล้ว — broker อ่านนโยบายตอนเริ่ม ให้รีสตาร์ต: systemctl --user restart raksa-broker"
            );
        }
        "remove" => {
            let n = args.first().and_then(|s| s.parse().ok()).ok_or(USAGE)?;
            write_atomic(&policy, &perms::remove(&read_policy()?, n)?)?;
            println!("ลบกฎแล้ว — รีสตาร์ต broker เพื่อให้มีผล: systemctl --user restart raksa-broker");
        }
        "log" => {
            let n = args.first().and_then(|s| s.parse().ok()).unwrap_or(20);
            let text = fs::read_to_string(&audit)
                .map_err(|e| format!("อ่าน {} ไม่ได้: {e}", audit.display()))?;
            print!("{}", perms::log_summary(&text, n));
        }
        "verify" => {
            let anchor = take("--anchor", &mut args).map(PathBuf::from);
            let save = args.iter().any(|a| a == "--save");
            let text = fs::read_to_string(&audit)
                .map_err(|e| format!("อ่าน {} ไม่ได้: {e}", audit.display()))?;
            let v = raksa_broker::audit::verify(&text).map_err(|(n, why)| {
                format!("โซ่ audit ขาดที่บรรทัด {n} ({why}) — มีการแก้ ลบ หรือแทรกบรรทัด")
            })?;
            println!("โซ่ audit ต่อเนื่องครบ {} บรรทัด", v.lines);
            if v.unchained > 0 {
                println!("({} บรรทัดแรกเป็นของรุ่นเก่าที่ยังไม่มีโซ่ ตรวจไม่ได้)", v.unchained);
            }
            println!("head={}", v.head);
            if let Some(path) = anchor {
                match fs::read_to_string(&path) {
                    Ok(a) => {
                        let (n, h) = raksa_broker::audit::parse_anchor(&a)
                            .ok_or(format!("ไฟล์ anchor อ่านไม่ออก: {}", path.display()))?;
                        raksa_broker::audit::check_anchor(&text, n, &h).map_err(
                            |why| match why {
                                "truncated" => {
                                    format!("audit สั้นกว่าที่เคยจดไว้ ({n} บรรทัด) — มีการตัดท้าย")
                                }
                                _ => "audit ไม่ตรงกับหัวโซ่ที่เคยจดไว้ — มีการเขียนทับหรือแก้บรรทัดเก่า"
                                    .to_string(),
                            },
                        )?;
                        println!("ตรงกับ anchor ที่จดไว้ ({n} บรรทัด)");
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound && save => {
                        println!("ยังไม่มีไฟล์ anchor จะสร้างใหม่");
                    }
                    Err(e) => return Err(format!("อ่าน {} ไม่ได้: {e}", path.display())),
                }
                if save {
                    write_atomic(&path, &raksa_broker::audit::format_anchor(&v))?;
                    println!("จด anchor ใหม่ที่ {}", path.display());
                }
            } else if save {
                return Err("--save ต้องใช้คู่กับ --anchor ไฟล์".into());
            }
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
