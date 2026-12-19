//! ข้อความของหน้าต่างอนุมัติ 2 ภาษา (ไทย/อังกฤษ) · ภาษาอื่นใช้อังกฤษ · ไม่ได้ตั้งค่าภาษาเลย = ไทย (ค่าตั้งต้นของโครงการ)
//! ข้อความทั้งหมดมาจากที่นี่ที่เดียว ไม่มีข้อความของแอปปนเข้ามาทางนี้
use raksa_broker::policy::Action;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Th,
    En,
}

impl Lang {
    /// อ่านตามลำดับของ locale: LC_ALL, LC_MESSAGES, LANG (ค่าว่างและ C/POSIX ข้ามไป)
    pub fn from_env() -> Lang {
        Lang::from_vars(|k| std::env::var(k).ok())
    }

    pub fn from_vars(get: impl Fn(&str) -> Option<String>) -> Lang {
        for k in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            let v = get(k).unwrap_or_default();
            if v.is_empty() || v == "C" || v == "POSIX" {
                continue;
            }
            return if v.to_ascii_lowercase().starts_with("th") {
                Lang::Th
            } else {
                Lang::En
            };
        }
        Lang::Th
    }

    pub fn what(self, a: Option<Action>) -> &'static str {
        match (self, a) {
            (Lang::Th, Some(Action::Read)) => "อ่านไฟล์",
            (Lang::Th, Some(Action::Write)) => "เขียนไฟล์",
            (Lang::Th, Some(Action::Delete)) => "ลบไฟล์",
            (Lang::Th, Some(Action::NetSend)) => "ส่งข้อมูลออกเครือข่าย",
            (Lang::Th, None) => "ใช้สิทธิ์ของระบบ (เช่น กล้อง ตำแหน่ง)",
            (Lang::En, Some(Action::Read)) => "Read a file",
            (Lang::En, Some(Action::Write)) => "Write a file",
            (Lang::En, Some(Action::Delete)) => "Delete a file",
            (Lang::En, Some(Action::NetSend)) => "Send data over the network",
            (Lang::En, None) => "Use a system permission (e.g. camera, location)",
        }
    }

    pub fn duration(self, s: u64) -> String {
        match (self, s) {
            (Lang::Th, 0..=89) => format!("{s} วินาที"),
            (Lang::Th, _) => format!("{} นาที", s.div_ceil(60)),
            (Lang::En, 0..=89) => format!("{s} s"),
            (Lang::En, _) => format!("{} min", s.div_ceil(60)),
        }
    }

    pub fn wants(self) -> &'static str {
        match self {
            Lang::Th => "ต้องการ",
            Lang::En => "Wants to",
        }
    }
    pub fn at(self) -> &'static str {
        match self {
            Lang::Th => "ที่",
            Lang::En => "Where",
        }
    }
    pub fn for_(self) -> &'static str {
        match self {
            Lang::Th => "นาน",
            Lang::En => "For",
        }
    }
    pub fn note_plain(self) -> &'static str {
        match self {
            Lang::Th => "ข้อความจากแอป (ไม่ยืนยัน)",
            Lang::En => "Message from the app (unverified)",
        }
    }
    pub fn note_caption(self) -> &'static str {
        match self {
            Lang::Th => "ข้อความจากแอป · ไม่ยืนยัน",
            Lang::En => "Message from the app · unverified",
        }
    }
    pub fn approve(self) -> &'static str {
        match self {
            Lang::Th => "อนุมัติ",
            Lang::En => "Approve",
        }
    }
    pub fn deny(self) -> &'static str {
        match self {
            Lang::Th => "ปฏิเสธ",
            Lang::En => "Deny",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Lang::Th => "คำขออนุมัติ — Raksa OS",
            Lang::En => "Approval request — Raksa OS",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> Lang {
        Lang::from_vars(|k| {
            pairs
                .iter()
                .find(|(a, _)| *a == k)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn picks_language_from_locale_variables() {
        assert_eq!(env(&[("LANG", "th_TH.UTF-8")]), Lang::Th);
        assert_eq!(env(&[("LANG", "en_US.UTF-8")]), Lang::En);
        assert_eq!(env(&[("LANG", "ja_JP.UTF-8")]), Lang::En);
        // LC_ALL ชนะ LANG · C/POSIX/ว่างข้ามไปตัวถัดไป · ไม่มีเลย = ไทย
        assert_eq!(
            env(&[("LC_ALL", "en_US.UTF-8"), ("LANG", "th_TH.UTF-8")]),
            Lang::En
        );
        assert_eq!(env(&[("LC_ALL", "C"), ("LANG", "th_TH.UTF-8")]), Lang::Th);
        assert_eq!(env(&[("LANG", "C"), ("LC_MESSAGES", "en_GB")]), Lang::En);
        assert_eq!(env(&[]), Lang::Th);
    }
}
