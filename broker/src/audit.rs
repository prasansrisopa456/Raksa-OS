//! audit แบบโซ่แฮช: ทุกบรรทัดมี `prev` = SHA-256 ของบรรทัดก่อนหน้า (ข้อความดิบ ไม่รวม \n)
//! แก้/ลบ/แทรก/สลับบรรทัดกลางไฟล์แล้วโซ่ขาด `verify` จับได้ · **ไม่กันคนที่เขียนทั้งไฟล์ใหม่ทั้งโซ่**
//! (ผู้ใช้เดียวกับ broker คำนวณโซ่ใหม่ได้) จึงต้องเก็บแฮชหัวโซ่ (`head`) ไว้นอกเครื่องหรือที่ผู้อื่นแก้ไม่ได้ จึงจะจับกรณีนั้นได้
use sha2::{Digest, Sha256};

/// แฮชก่อนบรรทัดแรกของโซ่
pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

pub fn hash_line(line: &str) -> String {
    Sha256::digest(line.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
pub struct Verified {
    pub lines: usize,
    /// แฮชของบรรทัดสุดท้าย (หัวโซ่) · GENESIS ถ้าไฟล์ว่าง
    pub head: String,
    /// บรรทัดแรกๆ ก่อนเริ่มมีโซ่ (ไฟล์เก่าจากรุ่นที่ยังไม่มี prev) ซึ่งตรวจไม่ได้
    pub unchained: usize,
}

/// ตรวจโซ่ทั้งไฟล์ · Err(เลขบรรทัดที่ 1-based, เหตุผล) ที่บรรทัดแรกที่ผิด
/// บรรทัดแรกๆ ที่ไม่มี `prev` ยอมรับได้ (ไฟล์เก่า) แต่เมื่อเริ่มมีโซ่แล้วต้องต่อเนื่องถึงท้ายไฟล์
pub fn verify(text: &str) -> Result<Verified, (usize, &'static str)> {
    let mut prev: Option<String> = None;
    let mut unchained = 0;
    let mut lines = 0;
    let mut head = GENESIS.to_string();
    for (i, l) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let n = i + 1;
        let v: serde_json::Value = serde_json::from_str(l).map_err(|_| (n, "not_json"))?;
        let claimed = v.get("prev").and_then(|p| p.as_str());
        match (&prev, claimed) {
            (None, None) => unchained += 1,
            (None, Some(c)) => {
                // บรรทัดแรกของโซ่: ถ้ามีบรรทัดเก่าอยู่ก่อน ต้องชี้ไปที่แฮชของมัน ไม่งั้นต้องเป็น GENESIS
                let expect = if lines == 0 {
                    GENESIS.to_string()
                } else {
                    head.clone()
                };
                if c != expect {
                    return Err((n, "chain_broken"));
                }
            }
            (Some(p), Some(c)) if c == p => {}
            (Some(_), Some(_)) => return Err((n, "chain_broken")),
            (Some(_), None) => return Err((n, "chain_missing")),
        }
        head = hash_line(l);
        // บรรทัดเก่าที่ไม่มี prev ไม่ทำให้โซ่เริ่ม
        if claimed.is_some() {
            prev = Some(head.clone());
        }
        lines += 1;
    }
    Ok(Verified {
        lines,
        head,
        unchained,
    })
}

/// เทียบ audit กับ anchor ที่เก็บไว้ก่อนหน้า (`lines head`): ต้องมีอย่างน้อย `lines` บรรทัด และบรรทัดที่ `lines` ต้องแฮชได้ `head`
/// ตัดท้าย → "truncated" · เขียนใหม่/แก้บรรทัดที่เคยจดไว้ → "rewritten"
/// ใช้ได้ผลเมื่อไฟล์ anchor อยู่ที่ผู้ใช้ของ broker แก้ไม่ได้ (root, เครื่องอื่น) เท่านั้น
pub fn check_anchor(text: &str, lines: usize, head: &str) -> Result<(), &'static str> {
    if lines == 0 {
        return if head == GENESIS {
            Ok(())
        } else {
            Err("rewritten")
        };
    }
    let line = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .nth(lines - 1)
        .ok_or("truncated")?;
    if hash_line(line) == head {
        Ok(())
    } else {
        Err("rewritten")
    }
}

pub fn format_anchor(v: &Verified) -> String {
    format!("{} {}\n", v.lines, v.head)
}

pub fn parse_anchor(text: &str) -> Option<(usize, String)> {
    let mut it = text.split_whitespace();
    let n = it.next()?.parse().ok()?;
    let h = it.next()?.to_string();
    (h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()) && it.next().is_none())
        .then_some((n, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(n: usize) -> Vec<String> {
        let mut out = Vec::new();
        let mut prev = GENESIS.to_string();
        for i in 0..n {
            let l = format!("{{\"n\":{i},\"prev\":\"{prev}\"}}");
            prev = hash_line(&l);
            out.push(l);
        }
        out
    }

    #[test]
    fn intact_chain_verifies() {
        let c = chain(4);
        let v = verify(&(c.join("\n") + "\n")).unwrap();
        assert_eq!(v.lines, 4);
        assert_eq!(v.head, hash_line(&c[3]));
        assert_eq!(verify("").unwrap().head, GENESIS);
    }

    #[test]
    fn edit_delete_insert_reorder_are_caught() {
        let c = chain(4);
        let mut edited = c.clone();
        edited[1] = edited[1].replace("\"n\":1", "\"n\":9");
        assert_eq!(verify(&edited.join("\n")), Err((3, "chain_broken")));
        let mut deleted = c.clone();
        deleted.remove(1);
        assert_eq!(verify(&deleted.join("\n")), Err((2, "chain_broken")));
        let mut swapped = c.clone();
        swapped.swap(1, 2);
        assert!(verify(&swapped.join("\n")).is_err());
        let mut no_prev = c.clone();
        no_prev[2] = "{\"n\":2}".into();
        assert_eq!(verify(&no_prev.join("\n")), Err((3, "chain_missing")));
        // ตัดท้ายออกจับไม่ได้จากไฟล์เดียว: ต้องเทียบ head ที่เก็บไว้ข้างนอก
        let cut = c[..3].join("\n");
        assert_eq!(verify(&cut).unwrap().head, hash_line(&c[2]));
        assert_ne!(verify(&cut).unwrap().head, hash_line(&c[3]));
    }

    #[test]
    fn legacy_lines_before_the_chain_are_allowed() {
        let legacy = "{\"old\":1}\n{\"old\":2}";
        let l = format!("{{\"n\":0,\"prev\":\"{}\"}}", hash_line("{\"old\":2}"));
        let v = verify(&format!("{legacy}\n{l}\n")).unwrap();
        assert_eq!((v.lines, v.unchained), (3, 2));
        let wrong = format!("{legacy}\n{{\"n\":0,\"prev\":\"{GENESIS}\"}}\n");
        assert_eq!(verify(&wrong), Err((3, "chain_broken")));
    }

    #[test]
    fn anchor_catches_truncation_and_rewrite() {
        let c = chain(5);
        let full = c.join("\n");
        let v = verify(&full).unwrap();
        let a = format_anchor(&v);
        let (n, h) = parse_anchor(&a).unwrap();
        assert_eq!(check_anchor(&full, n, &h), Ok(()));
        // ต่อท้ายเพิ่มได้ตามปกติ
        let more = chain(7).join("\n");
        assert_eq!(check_anchor(&more, n, &h), Ok(()));
        // ตัดท้าย: โซ่ยังต่อเนื่องแต่สั้นกว่าที่จดไว้
        let cut = c[..3].join("\n");
        assert!(verify(&cut).is_ok());
        assert_eq!(check_anchor(&cut, n, &h), Err("truncated"));
        // เขียนใหม่ทั้งโซ่ด้วยเนื้อหาอื่น
        let mut other = Vec::new();
        let mut prev = GENESIS.to_string();
        for i in 0..5 {
            let l = format!("{{\"x\":{i},\"prev\":\"{prev}\"}}");
            prev = hash_line(&l);
            other.push(l);
        }
        let other = other.join("\n");
        assert!(verify(&other).is_ok());
        assert_eq!(check_anchor(&other, n, &h), Err("rewritten"));
        assert!(parse_anchor("bad").is_none());
        assert!(parse_anchor("5 xyz").is_none());
    }
}
