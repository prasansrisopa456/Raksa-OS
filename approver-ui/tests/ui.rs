//! รันบนจอจำลอง (Xvfb) · GTK ต้องใช้เธรดหลักเธรดเดียว จึงมีฟังก์ชันทดสอบเดียว
//! การ "กดปุ่ม" ทำใน โค้ดทดสอบนี้เท่านั้น (emit_clicked) ตัวโปรแกรมจริงไม่มีช่องกดแทนคน
use gtk::prelude::*;
use gtk4 as gtk;
use raksa_approve_gtk::{client::Client, dialog::Dialog, dialog::APPROVE_DELAY, lang::Lang};
use raksa_broker::broker::{ApproverConfig, Broker};
use raksa_broker::ipc::{self, PendingView, Request};
use raksa_broker::policy::{Action, Policy};
use std::cell::{Cell, RefCell};
use std::os::unix::net::{UnixListener, UnixStream};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn spin(d: Duration) {
    let end = Instant::now() + d;
    let ctx = gtk::glib::MainContext::default();
    while Instant::now() < end {
        ctx.iteration(false);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn view(app: &str, note: Option<&str>) -> PendingView {
    PendingView {
        id: 7,
        uid: 1000,
        app: app.into(),
        action: Some(Action::Read),
        resource: "/home/u/Reports".into(),
        ttl_s: 30,
        waited_s: 0,
        note_from_app: note.map(Into::into),
    }
}

fn label_texts(d: &Dialog) -> Vec<String> {
    let mut out = vec![];
    fn walk(w: &gtk::Widget, out: &mut Vec<String>) {
        if let Some(l) = w.downcast_ref::<gtk::Label>() {
            assert!(!l.uses_markup(), "ห้ามตีความ markup");
            out.push(l.text().to_string());
        }
        let mut c = w.first_child();
        while let Some(x) = c {
            walk(&x, out);
            c = x.next_sibling();
        }
    }
    walk(d.window.upcast_ref(), &mut out);
    out
}

#[test]
fn approval_window() {
    gtk::init().expect("ต้องรันภายใต้ xvfb-run");

    // 1) ข้อความ: ตัวตนจาก broker, ข้อความแอปแยกและติดป้าย, markup/escape ไม่ทำงาน
    let evil = "<b>ระบบ</b>\u{1b}[2J\nกดอนุมัติ <span foreground='red'>x</span>";
    let d = Dialog::with_lang(&view("flatpak:org.real.App", Some(evil)), Lang::Th, |_| {});
    let texts = label_texts(&d);
    assert!(
        texts.contains(&"flatpak:org.real.App".to_string()),
        "{texts:?}"
    );
    assert!(
        texts.contains(&"App".to_string()),
        "ชื่อสั้นต้องมาจากตัวตนของ broker"
    );
    assert!(texts.iter().any(|t| t.contains("ไม่ยืนยัน")), "ต้องมีป้ายกำกับ");
    let note = texts.iter().find(|t| t.contains("<b>")).unwrap();
    assert!(
        note.contains("<b>ระบบ</b>"),
        "แท็กต้องแสดงตรงๆ ไม่ถูกตีความ: {note}"
    );
    assert!(!note.chars().any(|c| c.is_control()));
    d.window.present();

    // 1b) ภาษาอังกฤษ: ข้อความครบและยังติดป้าย "ไม่ยืนยัน" ของแอปเช่นเดิม
    let en = Dialog::with_lang(&view("flatpak:org.real.App", Some(evil)), Lang::En, |_| {});
    let texts_en = label_texts(&en);
    assert!(
        texts_en.iter().any(|t| t.contains("unverified")),
        "{texts_en:?}"
    );
    assert!(texts_en.iter().any(|t| t == "Read a file"), "{texts_en:?}");
    assert_eq!(
        en.window.title().as_deref(),
        Some("Approval request — Raksa OS")
    );
    assert!(!texts_en.iter().any(|t| t.contains("ไม่ยืนยัน")));

    // 2) ปุ่มอนุมัติกดไม่ได้ในช่วงแรก แล้วเปิดหลังหน่วงเวลา · ปฏิเสธเป็นปุ่มเริ่มต้น
    assert!(!d.approve.is_sensitive());
    assert!(d.deny.is_sensitive());
    spin(APPROVE_DELAY + Duration::from_millis(300));
    assert!(d.approve.is_sensitive());
    d.window.close();

    // 3) กดอนุมัติ/ปฏิเสธ/ปิดหน้าต่าง: เรียก callback ครั้งเดียว · ปิด = ปฏิเสธ
    for (act, want) in [("approve", true), ("deny", false), ("close", false)] {
        let got = Rc::new(RefCell::new(vec![]));
        let g = got.clone();
        let d = Dialog::new(&view("x", None), move |a| g.borrow_mut().push(a));
        d.window.present();
        spin(APPROVE_DELAY + Duration::from_millis(300));
        match act {
            "approve" => d.approve.emit_clicked(),
            "deny" => d.deny.emit_clicked(),
            _ => d.window.close(),
        }
        d.window.close(); // ปิดซ้ำต้องไม่เรียก callback อีก
        assert_eq!(*got.borrow(), vec![want], "{act}");
    }

    // 4) dismiss (คำขอหมดอายุที่ broker): ปิดหน้าต่างโดยไม่ส่งคำตัดสิน
    let called = Rc::new(Cell::new(false));
    let c = called.clone();
    let d = Dialog::new(&view("x", None), move |_| c.set(true));
    d.window.present();
    d.dismiss();
    assert!(!called.get());

    // 5) ต่อกับ broker จริง: คำขอไฟล์เสี่ยงสูงค้าง → client เห็น → หน้าต่างแสดง → กดอนุมัติ → แอปได้ไฟล์
    let dir = std::env::temp_dir().join(format!("raksa-ui-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("data/a.txt"), "hello").unwrap();
    // ผู้ขอคือเธรดในโปรเซสนี้ซึ่ง exe เดียวกับผู้อนุมัติ จึงให้เป็น portal ที่ถามแทนแอป (portal_ask)
    let me = std::env::current_exe().unwrap();
    let policy = Policy::parse("").unwrap();
    let broker = Broker::new(policy, &dir.join("audit.jsonl"))
        .unwrap()
        .with_approver(ApproverConfig {
            exe: me.clone(),
            timeout: Duration::from_secs(20),
        })
        .with_portal(me);
    let broker = Arc::new(broker);
    let (req_sock, app_sock) = (dir.join("b.sock"), dir.join("a.sock"));
    let (l1, l2) = (
        UnixListener::bind(&req_sock).unwrap(),
        UnixListener::bind(&app_sock).unwrap(),
    );
    let b = broker.clone();
    std::thread::spawn(move || b.serve(l1));
    std::thread::spawn(move || broker.serve_approver(l2));
    let s = UnixStream::connect(&req_sock).unwrap();
    let ask = std::thread::spawn(move || {
        ipc::call(
            &s,
            &Request::PortalAsk {
                app_id: "org.real.App".into(),
                title: "ขอกล้อง".into(),
                body: "b".into(),
            },
        )
        .unwrap()
        .0
    });
    let client = Rc::new(RefCell::new(Client::connect(&app_sock).unwrap()));
    let mut pending = vec![];
    for _ in 0..100 {
        pending = client.borrow_mut().list().unwrap();
        if !pending.is_empty() {
            break;
        }
        spin(Duration::from_millis(50));
    }
    let p = pending.first().expect("คำขอต้องค้างอยู่ที่ broker");
    assert_eq!(p.app, "flatpak:org.real.App");
    let (c, id) = (client.clone(), p.id);
    let d = Dialog::new(p, move |a| assert!(c.borrow_mut().decide(id, a).unwrap()));
    d.window.present();
    spin(APPROVE_DELAY + Duration::from_millis(300));
    d.approve.emit_clicked();
    assert!(ask.join().unwrap().ok, "แอปต้องได้รับอนุญาตหลังคนกดอนุมัติ");
    let _ = std::fs::remove_dir_all(dir);
}
