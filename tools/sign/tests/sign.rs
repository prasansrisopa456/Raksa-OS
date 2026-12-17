use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};

struct Dir(PathBuf);

impl Dir {
    fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_string()
    }
    fn run(&self, command: &str, a: &str, b: &str) -> bool {
        Command::new(env!("CARGO_BIN_EXE_raksa-sign"))
            .args([command, &self.path(a), &self.path(b)])
            .status()
            .unwrap()
            .success()
    }
}

#[test]
fn sign_and_verify() {
    let d = Dir(std::env::temp_dir().join(format!("raksa-sign-{}", std::process::id())));
    fs::create_dir(&d.0).unwrap();
    fs::write(d.path("image"), "raksa image").unwrap();
    assert!(d.run("keygen", "a.key", "a.pub"));
    assert!(d.run("keygen", "b.key", "b.pub"));
    assert!(d.run("sign", "a.key", "image"));
    assert!(d.run("verify", "a.pub", "image"));

    let mode = fs::metadata(d.path("a.key")).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "กุญแจลับต้องเป็น 0600");
    assert!(!d.run("keygen", "a.key", "c.pub"), "เขียนทับกุญแจ");
    assert!(!d.run("verify", "b.pub", "image"), "กุญแจคนอื่น");
    // เซนซ้ำทับลายเซ็นเดิมได้
    assert!(d.run("sign", "a.key", "image"));

    let good: serde_json::Value =
        serde_json::from_slice(&fs::read(d.path("image.sig")).unwrap()).unwrap();
    let write = |v: &serde_json::Value| fs::write(d.path("image.sig"), v.to_string()).unwrap();
    // เสียหรือหายแค่ตัวเดียวก็ต้องไม่ผ่าน
    for field in ["mldsa65", "ed25519"] {
        let text = good[field].as_str().unwrap();
        let swapped = if text.starts_with('A') { "B" } else { "A" };
        let mut bad = good.clone();
        bad[field] = format!("{swapped}{}", &text[1..]).into();
        write(&bad);
        assert!(!d.run("verify", "a.pub", "image"), "{field} เสีย");
        bad[field] = "".into();
        write(&bad);
        assert!(!d.run("verify", "a.pub", "image"), "{field} ว่าง");
        bad.as_object_mut().unwrap().remove(field);
        write(&bad);
        assert!(!d.run("verify", "a.pub", "image"), "ไม่มี {field}");
    }

    write(&good);
    assert!(d.run("verify", "a.pub", "image"));
    fs::write(d.path("image"), "raksa imagE").unwrap();
    assert!(!d.run("verify", "a.pub", "image"), "ไฟล์ถูกแก้");
    fs::remove_dir_all(&d.0).unwrap();
}
