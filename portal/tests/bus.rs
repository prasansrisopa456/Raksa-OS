//! ผ่าน session bus จริง (dbus-daemon): ลงทะเบียนชื่อ backend แล้วเรียกจากอีก connection หนึ่ง
//! ข้ามถ้าไม่มี bus (portal/test.sh เปิด dbus-daemon ให้)
use raksa_portal::{Access, Decision, Prompter, Question};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use zbus::zvariant::{ObjectPath, OwnedValue};

struct Yes;
impl Prompter for Yes {
    fn ask(&self, _: Question, _: Duration) -> Option<Decision> {
        Some(Decision::Allow)
    }
}

#[test]
fn backend_is_reachable_by_its_bus_name() {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        eprintln!("ไม่มี session bus ข้าม");
        return;
    }
    zbus::block_on(async {
        let _backend = zbus::connection::Builder::session()
            .unwrap()
            .name("org.freedesktop.impl.portal.desktop.raksatest")
            .unwrap()
            .serve_at(
                "/org/freedesktop/portal/desktop",
                Access::new(Arc::new(Yes), Duration::from_secs(5)),
            )
            .unwrap()
            .build()
            .await
            .unwrap();
        let client = zbus::Connection::session().await.unwrap();
        let handle = ObjectPath::try_from("/org/freedesktop/portal/desktop/request/x/t").unwrap();
        let opts: HashMap<String, OwnedValue> = HashMap::new();
        let reply = client
            .call_method(
                Some("org.freedesktop.impl.portal.desktop.raksatest"),
                "/org/freedesktop/portal/desktop",
                Some("org.freedesktop.impl.portal.Access"),
                "AccessDialog",
                &(handle, "org.example.App", "", "t", "s", "b", opts),
            )
            .await
            .unwrap();
        let (code, _): (u32, HashMap<String, OwnedValue>) = reply.body().deserialize().unwrap();
        assert_eq!(code, 0);
    });
}
