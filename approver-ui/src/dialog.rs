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
        None => "ใช้สิทธิ์ของระบบ (เช่น กล้อง ตำแหน่ง)",
    }
}

/// สีของป้ายตามความเสี่ยงของการกระทำ (อ่าน = ต่ำ, เขียน = กลาง, อื่นๆ = สูง)
fn risk_class(p: &PendingView) -> &'static str {
    match p.action {
        Some(Action::Read) => "risk-low",
        Some(Action::Write) | None => "risk-mid",
        Some(Action::Delete) | Some(Action::NetSend) => "risk-high",
    }
}

/// ชื่อสั้นของแอปจากตัวตนที่ broker ระบุ (ไม่ใช้ข้อความของแอป): `flatpak:org.mozilla.thunderbird` → `Thunderbird`
pub fn short_name(app: &str) -> String {
    let id = app.strip_prefix("flatpak:").unwrap_or(app);
    let last = id.rsplit(['.', '/']).find(|s| !s.is_empty()).unwrap_or(id);
    let mut c = plain(last).chars().collect::<Vec<_>>();
    if let Some(f) = c.first_mut() {
        *f = f.to_uppercase().next().unwrap_or(*f);
    }
    c.into_iter().collect()
}

fn duration_th(s: u64) -> String {
    match s {
        0..=89 => format!("{s} วินาที"),
        _ => format!("{} นาที", s.div_ceil(60)),
    }
}

const CSS: &str = "
.raksa-badge { background: #3584e4; color: white; border-radius: 999px;
    min-width: 52px; min-height: 52px; font-weight: 800; font-size: 24px; }
.raksa-pill { border-radius: 999px; padding: 3px 14px; font-weight: 700; }
.risk-low  { background: rgba(46,194,126,.20); color: #1b7a4b; }
.risk-mid  { background: rgba(245,194,17,.28); color: #7a5b00; }
.risk-high { background: rgba(224,27,36,.18);  color: #a51d2d; }
.raksa-key { opacity: .65; font-size: 90%; }
.raksa-path { font-family: monospace; }
.raksa-note { background: rgba(128,128,128,.12); border-left: 3px solid rgba(128,128,128,.55);
    border-radius: 6px; }
.raksa-note-caption { opacity: .7; font-size: 85%; font-weight: 700; }
.raksa-actions button { min-height: 38px; padding: 0 22px; font-weight: 600; }
";

fn load_css() {
    thread_local!(static DONE: Cell<bool> = const { Cell::new(false) });
    if DONE.with(|d| d.replace(true)) {
        return;
    }
    if let Some(display) = gtk::gdk::Display::default() {
        let provider = gtk::CssProvider::new();
        provider.load_from_string(CSS);
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::builder()
        .label(text)
        .use_markup(false)
        // ตัดบรรทัดเฉพาะข้อความยาว: ป้ายสั้นๆ ที่ตัดได้ทำให้ GTK วัดความสูงผิด
        .wrap(text.chars().count() > 28)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .width_chars(if text.chars().count() > 28 { 30 } else { -1 })
        .max_width_chars(46)
        .xalign(0.0)
        .selectable(false)
        .build();
    for c in classes {
        l.add_css_class(c);
    }
    l
}

impl Dialog {
    /// `on_decide` ถูกเรียกครั้งเดียวเท่านั้น: กดปุ่ม หรือปิดหน้าต่าง (ปิด = ปฏิเสธ)
    pub fn new(p: &PendingView, on_decide: impl Fn(bool) + 'static) -> Dialog {
        load_css();
        let name = short_name(&p.app);
        let mut lines = vec![plain(&p.app), what(p).to_string()];

        let content = gtk::Box::new(gtk::Orientation::Vertical, 14);
        content.set_margin_top(22);
        content.set_margin_bottom(20);
        content.set_margin_start(24);
        content.set_margin_end(24);

        // หัว: ไอคอนวงกลมตัวอักษรแรกของแอป + ชื่อสั้น + ตัวตนเต็ม (ทั้งหมดมาจาก broker)
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        let letter = name
            .chars()
            .next()
            .map_or("?".to_string(), |c| c.to_string());
        let badge = gtk::Label::new(Some(&letter));
        badge.add_css_class("raksa-badge");
        badge.set_valign(gtk::Align::Center);
        let names = gtk::Box::new(gtk::Orientation::Vertical, 2);
        names.append(&label(&name, &["title-2"]));
        names.append(&label(&plain(&p.app), &["raksa-key"]));
        head.append(&badge);
        head.append(&names);
        content.append(&head);

        // บรรทัดสิทธิ์: ป้ายสีตามความเสี่ยง
        let ask = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        ask.append(&label("ต้องการ", &["raksa-key"]));
        let pill = label(what(p), &["raksa-pill", risk_class(p)]);
        pill.set_halign(gtk::Align::Start);
        ask.append(&pill);
        content.append(&ask);

        if p.action.is_some() {
            let grid = gtk::Grid::builder()
                .row_spacing(6)
                .column_spacing(14)
                .build();
            let path = plain(&p.resource.to_string_lossy());
            let ttl = duration_th(p.ttl_s);
            lines.push(path.clone());
            lines.push(ttl.clone());
            grid.attach(&label("ที่", &["raksa-key"]), 0, 0, 1, 1);
            grid.attach(&label(&path, &["raksa-path"]), 1, 0, 1, 1);
            grid.attach(&label("นาน", &["raksa-key"]), 0, 1, 1, 1);
            grid.attach(&label(&ttl, &[]), 1, 1, 1, 1);
            content.append(&grid);
        }

        // ข้อความของแอป: กล่องแยก ป้ายกำกับชัดว่าไม่ยืนยัน
        if let Some(n) = &p.note_from_app {
            let note = gtk::Box::new(gtk::Orientation::Vertical, 3);
            note.add_css_class("raksa-note");
            let text = plain(n);
            lines.push(format!("ข้อความจากแอป (ไม่ยืนยัน): {text}"));
            let caption = label("ข้อความจากแอป · ไม่ยืนยัน", &["raksa-note-caption"]);
            let body = label(&text, &[]);
            // ระยะขอบใช้ margin ไม่ใช่ CSS padding: padding บนกล่องที่มีข้อความตัดบรรทัดทำให้ GTK วัดความสูงผิด
            for l in [&caption, &body] {
                l.set_margin_start(12);
                l.set_margin_end(12);
            }
            caption.set_margin_top(8);
            body.set_margin_bottom(8);
            note.append(&caption);
            note.append(&body);
            content.append(&note);
        }

        let approve = gtk::Button::with_label("อนุมัติ");
        let deny = gtk::Button::with_label("ปฏิเสธ");
        deny.add_css_class("suggested-action");
        approve.set_sensitive(false);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        buttons.add_css_class("raksa-actions");
        buttons.set_halign(gtk::Align::End);
        buttons.set_margin_top(6);
        buttons.append(&deny);
        buttons.append(&approve);
        content.append(&buttons);

        let window = gtk::Window::builder()
            .title("คำขออนุมัติ — Raksa OS")
            .default_width(460)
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
