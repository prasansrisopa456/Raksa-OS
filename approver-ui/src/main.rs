//! raksa-approve-gtk <approver.sock> — แสดงหน้าต่างอนุมัติสำหรับทุกคำขอที่ broker ส่งมา
//! ไม่มีตัวเลือกอนุมัติอัตโนมัติ: ปุ่มอนุมัติมีแต่ที่คนกดเอง
use gtk::prelude::*;
use gtk4 as gtk;
use raksa_approve_gtk::{client::Client, dialog::Dialog};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

fn main() -> gtk::glib::ExitCode {
    let Some(socket) = std::env::args().nth(1) else {
        eprintln!("usage: raksa-approve-gtk <approver.sock>");
        return gtk::glib::ExitCode::FAILURE;
    };
    let client = match Client::connect(socket.as_ref()) {
        Ok(c) => Rc::new(RefCell::new(c)),
        Err(e) => {
            eprintln!("เชื่อมต่อ broker ไม่ได้: {e}");
            return gtk::glib::ExitCode::FAILURE;
        }
    };
    let app = gtk::Application::builder()
        .application_id("org.raksa.Approve")
        .build();
    app.connect_activate(move |app| {
        // ไม่มีหน้าต่างหลัก: แอปค้างอยู่เพื่อรอคำขอ
        std::mem::forget(app.hold());
        let open: Rc<RefCell<HashMap<u64, Dialog>>> = Rc::default();
        let (client, app) = (client.clone(), app.clone());
        gtk::glib::timeout_add_local(Duration::from_millis(500), move || {
            let pending = match client.borrow_mut().list() {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("คุยกับ broker ไม่ได้: {e}");
                    app.quit();
                    return gtk::glib::ControlFlow::Break;
                }
            };
            let mut open = open.borrow_mut();
            open.retain(|id, d| {
                let alive = pending.iter().any(|p| p.id == *id) && d.window.is_visible();
                if !alive {
                    d.dismiss();
                }
                alive
            });
            for p in pending {
                if open.contains_key(&p.id) {
                    continue;
                }
                let (c, id) = (client.clone(), p.id);
                let d = Dialog::new(&p, move |approve| {
                    match c.borrow_mut().decide(id, approve) {
                        Ok(true) => {}
                        Ok(false) => eprintln!("คำขอ #{id} หมดเวลาหรือถูกตัดสินไปแล้ว"),
                        Err(e) => eprintln!("ส่งคำตัดสินไม่ได้: {e}"),
                    }
                });
                d.window.present();
                open.insert(p.id, d);
            }
            gtk::glib::ControlFlow::Continue
        });
    });
    app.run_with_args::<&str>(&[])
}
