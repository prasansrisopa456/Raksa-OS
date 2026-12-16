//! รันโปรแกรมโดยไม่มีสิทธิ์ไฟล์ติดตัว (Landlock) เปิดได้เฉพาะตัวโปรแกรมกับ library ของระบบ
use landlock::{
    path_beneath_rules, Access, AccessFs, Ruleset, RulesetAttr, RulesetCreatedAttr, RulesetStatus,
    ABI,
};
use std::os::unix::process::CommandExt;
use std::process::Command;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let program = args.next().ok_or("usage: raksa-run <program> [args]")?;
    let program = std::fs::canonicalize(program)?;
    let abi = ABI::V3;
    let status = Ruleset::default()
        .handle_access(AccessFs::from_all(abi))?
        .create()?
        .add_rules(path_beneath_rules(
            ["/usr", "/lib", "/lib64"],
            AccessFs::from_read(abi),
        ))?
        .add_rules(path_beneath_rules([&program], AccessFs::from_read(abi)))?
        .restrict_self()?;
    // บังคับได้ไม่ครบ = ไม่รัน
    if status.ruleset != RulesetStatus::FullyEnforced {
        return Err(format!("Landlock บังคับได้ไม่ครบ: {:?}", status.ruleset).into());
    }
    Err(Command::new(program).args(args).exec().into())
}
