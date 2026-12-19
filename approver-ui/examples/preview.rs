//! แสดงหน้าต่างตัวอย่างค้างไว้ 6 วินาที ไว้ถ่ายภาพหน้าจอตรวจหน้าตา (ตัวทดสอบ ไม่ถูกติดตั้ง) · ภาษาตาม LANG, ข้อความของแอปตั้งด้วย RAKSA_PREVIEW_NOTE
use gtk::prelude::*;
use gtk4 as gtk;
use raksa_approve_gtk::dialog::Dialog;
use raksa_broker::ipc::PendingView;
use raksa_broker::policy::Action;

fn main() {
    gtk::init().unwrap();
    let p = PendingView {
        id: 1,
        uid: 1000,
        app: "flatpak:org.mozilla.thunderbird".into(),
        action: Some(Action::Write),
        resource: "/var/home/user/Documents/Reports".into(),
        ttl_s: 60,
        waited_s: 0,
        note_from_app: Some(
            std::env::var("RAKSA_PREVIEW_NOTE")
                .unwrap_or_else(|_| "<b>ต้องการบันทึกรายงาน</b>".into()),
        ),
    };
    let d = Dialog::new(&p, |_| {});
    d.window.present();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(6);
    while std::time::Instant::now() < end {
        gtk::glib::MainContext::default().iteration(false);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
