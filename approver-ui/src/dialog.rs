//! หน้าต่างถามหนึ่งคำขอ · ข้อความทุกบรรทัดมาจาก broker (ตัวตนจากเคอร์เนล/portal) ยกเว้นข้อความของแอป
//! ซึ่งแสดงแยกและติดป้าย "ไม่ยืนยัน" · Label ปิด markup เสมอ แอปแทรกแท็กตกแต่งไม่ได้
use gtk::prelude::*;
use gtk4 as gtk;
use raksa_broker::ipc::PendingView;
use raksa_broker::policy::Action;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// ปุ่มอนุมัติกดไม่ได้ในช่วงแรก กันแอปที่เด้งหน้าต่างอื่นมาทับแล้วหลอกให้คลิกพลาด
pub const APPROVE_DELAY: Duration = Duration::from_millis(1000);

pub struct Dialog {
    pub window: gtk::Window,
    pub approve: gtk::Button,
    pub deny: gtk::Button,
    /// ข้อความที่แสดงทั้งหมด ไว้ให้ทดสอบตรวจ
    pub lines: Vec<String>,
    done: Rc<Cell<bool>>,
}

/// ตัดอักขระควบคุม (escape, ขึ้นบรรทัดใหม่) ออกจากข้อความที่ไม่ไว้ใจ
pub fn plain(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn what(p: &PendingView) -> &'static str {
    match p.action {
        Some(Action::Read) => "อ่านไฟล์",
        Some(Action::Write) => "เขียนไฟล์",
        Some(Action::Delete) => "ลบไฟล์",
        Some(Action::NetSend) => "ส่งข้อมูลออกเครือข่าย",
        None => "สิทธิ์ผ่านระบบ (เช่น กล้อง ตำแหน่ง)",
    }
}

fn label(text: &str, bold: bool) -> gtk::Label {
    let l = gtk::Label::builder()
        .label(text)
        .use_markup(false)
        .wrap(true)
        .xalign(0.0)
        .selectable(false)
        .build();
    if bold {
        l.add_css_class("title-3");
    }
    l
}

impl Dialog {
    /// `on_decide` ถูกเรียกครั้งเดียวเท่านั้น: กดปุ่ม หรือปิดหน้าต่าง (ปิด = ปฏิเสธ)
    pub fn new(p: &PendingView, on_decide: impl Fn(bool) + 'static) -> Dialog {
        let mut lines = vec![format!("แอป: {}", plain(&p.app))];
        lines.push(format!("ต้องการ: {}", what(p)));
        if p.action.is_some() {
            lines.push(format!("ที่: {}", plain(&p.resource.to_string_lossy())));
            lines.push(format!("นาน: {} วินาที", p.ttl_s));
        }
        if let Some(n) = &p.note_from_app {
            lines.push(format!("ข้อความจากแอป (ไม่ยืนยัน): {}", plain(n)));
        }

        let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
        for m in ["top", "bottom", "start", "end"] {
            match m {
                "top" => content.set_margin_top(18),
                "bottom" => content.set_margin_bottom(18),
                "start" => content.set_margin_start(18),
                _ => content.set_margin_end(18),
            }
        }
        content.append(&label("มีแอปขอสิทธิ์", true));
        for l in &lines {
            content.append(&label(l, false));
        }

        let approve = gtk::Button::with_label("อนุมัติ");
        let deny = gtk::Button::with_label("ปฏิเสธ");
        deny.add_css_class("suggested-action");
        approve.set_sensitive(false);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        buttons.set_halign(gtk::Align::End);
        buttons.append(&deny);
        buttons.append(&approve);
        content.append(&buttons);

        let window = gtk::Window::builder()
            .title("คำขออนุมัติ — Raksa OS")
            .resizable(false)
            .child(&content)
            .build();
        window.set_default_widget(Some(&deny));
        deny.grab_focus();

        let done = Rc::new(Cell::new(false));
        let on_decide = Rc::new(on_decide);
        let decide = {
            let (done, window) = (done.clone(), window.clone());
            move |answer: bool| {
                if !done.replace(true) {
                    on_decide(answer);
                }
                window.close();
            }
        };
        let d = decide.clone();
        approve.connect_clicked(move |_| d(true));
        let d = decide.clone();
        deny.connect_clicked(move |_| d(false));
        // ปิดหน้าต่างด้วยวิธีอื่น = ปฏิเสธ · ถ้า dismiss() แล้วจะไม่ส่งอะไร
        let (done2, on2) = (done.clone(), decide);
        window.connect_close_request(move |_| {
            if !done2.get() {
                on2(false);
            }
            gtk::glib::Propagation::Proceed
        });
        let a = approve.clone();
        gtk::glib::timeout_add_local_once(APPROVE_DELAY, move || a.set_sensitive(true));

        Dialog {
            window,
            approve,
            deny,
            lines,
            done,
        }
    }

    /// คำขอหายไปจาก broker แล้ว (หมดเวลาหรือถูกตัดสินที่อื่น): ปิดหน้าต่างโดยไม่ส่งคำตัดสิน
    pub fn dismiss(&self) {
        self.done.set(true);
        self.window.close();
    }
}
