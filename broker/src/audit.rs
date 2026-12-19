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
}
