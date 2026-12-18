//! แก้นโยบายและอ่านสรุป audit เป็นภาษาคน — ตรรกะของ `raksa-perms` (ไม่แตะ socket ของ broker)
use crate::policy::{Action, Policy, Rule};
use serde_json::Value;

const HEADER: &str =
    "# นโยบาย broker · แก้ด้วย raksa-perms (ความเห็นเดิมในไฟล์จะหายเมื่อแก้)\n# ไม่มีกฎ = แอปทุกตัวถูกปฏิเสธ\n\n";

pub fn action_th(a: Action) -> &'static str {
    match a {
        Action::Read => "อ่านไฟล์",
        Action::Write => "เขียนไฟล์",
        Action::Delete => "ลบไฟล์",
        Action::NetSend => "ส่งข้อมูลออกเครือข่าย",
    }
}

/// ตัดอักขระควบคุมออก ชื่อแอป/path ในไฟล์หรือ log หลอกหน้าจอด้วย escape ไม่ได้
fn plain(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

pub fn render(p: &Policy) -> Result<String, String> {
    let body = toml::to_string(p).map_err(|e| e.to_string())?;
    Ok(format!("{HEADER}{body}"))
}

/// เพิ่มกฎ แล้วตรวจซ้ำด้วยตัวอ่านนโยบายจริง (path ต้องเต็มและไม่มี ..)
pub fn add(text: &str, rule: Rule) -> Result<String, String> {
    let mut p = Policy::parse(text)?;
    if rule.max_ttl_s == 0 {
        return Err("ttl ต้องมากกว่า 0".into());
    }
    if p.rules.contains(&rule) {
        return Err("มีกฎนี้อยู่แล้ว".into());
    }
    p.rules.push(rule);
    let out = render(&p)?;
    Policy::parse(&out)?;
    Ok(out)
}

/// ลบกฎลำดับที่ n (นับจาก 1 ตามที่ `list` แสดง)
pub fn remove(text: &str, n: usize) -> Result<String, String> {
    let mut p = Policy::parse(text)?;
    if n == 0 || n > p.rules.len() {
        return Err(format!("ไม่มีกฎลำดับที่ {n} (มี {} ข้อ)", p.rules.len()));
    }
    p.rules.remove(n - 1);
    render(&p)
}

pub fn list(text: &str) -> Result<String, String> {
    let p = Policy::parse(text)?;
    if p.rules.is_empty() {
        return Ok("ยังไม่มีกฎ — แอปทุกตัวถูกปฏิเสธการเข้าถึงไฟล์ผ่าน broker\n".into());
    }
    let mut out = String::new();
    for (i, r) in p.rules.iter().enumerate() {
        out += &format!(
            "{}. ผู้ใช้ {} · {} · {} · {} · นานสุด {} วินาที\n",
            i + 1,
            r.uid,
            plain(&r.app),
            action_th(r.action),
            plain(&r.resource.to_string_lossy()),
            r.max_ttl_s
        );
    }
    Ok(out)
}

/// สรุป n รายการล่าสุดของ audit (JSON ต่อบรรทัด) · บรรทัดเสียถูกข้ามและนับแจ้งท้ายผลลัพธ์
pub fn log_summary(text: &str, n: usize) -> String {
    let mut lines = Vec::new();
    let mut bad = 0;
    for l in text.lines().filter(|l| !l.trim().is_empty()) {
        match serde_json::from_str::<Value>(l) {
            Ok(v) => lines.push(v),
            Err(_) => bad += 1,
        }
    }
    let start = lines.len().saturating_sub(n);
    let mut out = String::new();
    for v in &lines[start..] {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
        let req = &v["request"];
        let op = req["op"].as_str().unwrap_or("?");
        let what = req["resource"]
            .as_str()
            .or_else(|| req["path"].as_str())
            .unwrap_or("");
        let verdict = if v["allowed"].as_bool() == Some(true) {
            "อนุญาต".to_string()
        } else {
            format!("ปฏิเสธ ({})", plain(s("reason")))
        };
        out += &format!(
            "{} · {} · {} {} · {}\n",
            v["time"].as_u64().unwrap_or(0),
            plain(s("app")),
            plain(op),
            plain(what),
            verdict
        );
    }
    if bad > 0 {
        out += &format!("(ข้าม {bad} บรรทัดที่อ่านไม่ได้)\n");
    }
    if out.is_empty() {
        out = "ยังไม่มีบันทึก\n".into();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn rule(app: &str, res: &str) -> Rule {
        Rule {
            uid: 1000,
            app: app.into(),
            action: Action::Read,
            resource: PathBuf::from(res),
            max_ttl_s: 60,
            risk: None,
        }
    }

    #[test]
    fn add_then_list_then_remove() {
        let t = add("", rule("flatpak:org.a.B", "/data/x")).unwrap();
        assert!(list(&t).unwrap().contains("flatpak:org.a.B"));
        let t2 = add(&t, rule("flatpak:org.c.D", "/data/y")).unwrap();
        assert_eq!(Policy::parse(&t2).unwrap().rules.len(), 2);
        let t3 = remove(&t2, 1).unwrap();
        let p = Policy::parse(&t3).unwrap();
        assert_eq!(p.rules.len(), 1);
        assert_eq!(p.rules[0].app, "flatpak:org.c.D");
    }

    #[test]
    fn refuses_bad_rules() {
        assert!(add("", rule("a", "relative/path")).is_err());
        assert!(add("", rule("a", "/x/../etc")).is_err());
        let mut r = rule("a", "/x");
        r.max_ttl_s = 0;
        assert!(add("", r).is_err());
        let t = add("", rule("a", "/x")).unwrap();
        assert!(add(&t, rule("a", "/x")).is_err());
        assert!(remove(&t, 0).is_err());
        assert!(remove(&t, 2).is_err());
    }

    #[test]
    fn log_summary_is_plain_and_tolerates_garbage() {
        let log = "{\"time\":5,\"app\":\"x\\u001b[31m\",\"request\":{\"op\":\"open\",\"path\":\"/a\"},\"allowed\":false,\"reason\":\"no_rule\"}\nnot json\n";
        let s = log_summary(log, 10);
        assert!(!s.contains('\u{1b}'));
        assert!(s.contains("ปฏิเสธ (no_rule)"));
        assert!(s.contains("ข้าม 1 บรรทัด"));
        assert_eq!(log_summary("", 5), "ยังไม่มีบันทึก\n");
    }
}
