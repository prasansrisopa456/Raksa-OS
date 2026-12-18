use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Read,
    Write,
    Delete,
    NetSend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Low,
    Medium,
    High,
}

impl Action {
    /// ความเสี่ยงขั้นต่ำของการกระทำ — นโยบายยกให้สูงขึ้นได้ แต่ลดลงไม่ได้
    fn base_risk(self) -> Risk {
        match self {
            Action::Read => Risk::Low,
            Action::Write => Risk::Medium,
            Action::Delete | Action::NetSend => Risk::High,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub uid: u32,
    /// path เต็มของโปรแกรม หรือ `flatpak:<app id>`
    pub app: String,
    pub action: Action,
    /// โฟลเดอร์ที่ให้สิทธิ์ ครอบคลุมทุกอย่างข้างใต้
    pub resource: PathBuf,
    pub max_ttl_s: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk: Option<Risk>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    #[serde(default, rename = "rule")]
    pub rules: Vec<Rule>,
}

pub struct Grant {
    pub ttl_s: u64,
    pub risk: Risk,
}

/// ยอมรับเฉพาะ path เต็มที่ไม่มี `..`
pub fn is_clean_absolute(p: &Path) -> bool {
    p.is_absolute()
        && p.components()
            .all(|c| matches!(c, Component::RootDir | Component::Normal(_)))
}

impl Policy {
    pub fn parse(text: &str) -> Result<Self, String> {
        let p: Policy = toml::from_str(text).map_err(|e| e.to_string())?;
        for r in &p.rules {
            if !is_clean_absolute(&r.resource) {
                return Err(format!("resource ต้องเป็น path เต็ม: {:?}", r.resource));
            }
        }
        Ok(p)
    }

    /// ไม่มีกฎตรง = ปฏิเสธ
    pub fn decide(
        &self,
        uid: u32,
        app: &str,
        action: Action,
        resource: &Path,
        ttl_s: u64,
    ) -> Result<Grant, &'static str> {
        if !is_clean_absolute(resource) {
            return Err("bad_resource");
        }
        let rule = self
            .rules
            .iter()
            .find(|r| {
                r.uid == uid
                    && r.app == app
                    && r.action == action
                    // starts_with ของ Path เทียบทีละส่วน: /a/b ไม่ครอบ /a/bc
                    && resource.starts_with(&r.resource)
            })
            .ok_or("no_rule")?;
        let risk = rule.risk.unwrap_or(Risk::Low).max_with(action.base_risk());
        // เสี่ยงสูงไม่ถูกปฏิเสธที่นี่: broker ต้องรอคนอนุมัติ (ไม่มีช่องอนุมัติ = ปฏิเสธ)
        Ok(Grant {
            ttl_s: ttl_s.min(rule.max_ttl_s),
            risk,
        })
    }
}

impl Risk {
    fn max_with(self, other: Risk) -> Risk {
        if (other as u8) > (self as u8) {
            other
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> Policy {
        Policy::parse(
            r#"
            [[rule]]
            uid = 1000
            app = "org.example.App"
            action = "read"
            resource = "/data/reports"
            max_ttl_s = 60
            [[rule]]
            uid = 1000
            app = "org.example.App"
            action = "delete"
            resource = "/data/reports"
            max_ttl_s = 60
            risk = "low"
            "#,
        )
        .unwrap()
    }

    fn reason(uid: u32, app: &str, action: Action, res: &str) -> Option<&'static str> {
        policy().decide(uid, app, action, Path::new(res), 10).err()
    }

    #[test]
    fn default_deny() {
        let app = "org.example.App";
        assert_eq!(reason(1000, app, Action::Read, "/data/reports/q1"), None);
        assert_eq!(
            reason(1001, app, Action::Read, "/data/reports"),
            Some("no_rule")
        );
        assert_eq!(
            reason(1000, "other", Action::Read, "/data/reports"),
            Some("no_rule")
        );
        assert_eq!(
            reason(1000, app, Action::Write, "/data/reports"),
            Some("no_rule")
        );
        assert_eq!(
            reason(1000, app, Action::Read, "/data/reports-old"),
            Some("no_rule")
        );
        assert_eq!(
            reason(1000, app, Action::Read, "/data/reports/../secret"),
            Some("bad_resource")
        );
    }

    #[test]
    fn policy_cannot_lower_risk() {
        let g = policy()
            .decide(
                1000,
                "org.example.App",
                Action::Delete,
                Path::new("/data/reports"),
                10,
            )
            .ok()
            .unwrap();
        assert_eq!(g.risk, Risk::High);
    }

    #[test]
    fn ttl_is_capped() {
        let g = policy()
            .decide(
                1000,
                "org.example.App",
                Action::Read,
                Path::new("/data/reports"),
                9999,
            )
            .ok()
            .unwrap();
        assert_eq!(g.ttl_s, 60);
    }
}
