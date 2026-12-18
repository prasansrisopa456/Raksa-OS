//! backend portal: ส่งทุกคำถามเข้า broker (ผู้อนุมัติและ audit อยู่ที่ broker ที่เดียว)
//! ไม่มีตัวเลือกตอบอัตโนมัติ ไม่ว่าจากตัวแปรสภาพแวดล้อมหรืออาร์กิวเมนต์: ทุกการอนุญาตต้องมีคนกดผ่านผู้อนุมัติ
//! broker ต้องตั้งโปรแกรมนี้เป็น portal (อาร์กิวเมนต์สุดท้ายของ raksa-broker) ไม่งั้น broker ปฏิเสธทุกคำถาม
use raksa_portal::{Access, BrokerPrompter};
use std::sync::Arc;
use std::time::Duration;

const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.raksa";

fn main() -> zbus::Result<()> {
    let socket = std::env::args()
        .nth(1)
        .expect("usage: raksa-portal <broker.sock>");
    zbus::block_on(async {
        // นานกว่าที่ broker รอผู้อนุมัติ (ค่าเริ่มต้น 60 วินาที) เพื่อให้ broker เป็นฝ่ายตัดสินว่าหมดเวลา
        let access = Access::new(
            Arc::new(BrokerPrompter {
                socket: socket.into(),
            }),
            Duration::from_secs(120),
        );
        let _conn = zbus::connection::Builder::session()?
            .name(BUS_NAME)?
            .serve_at("/org/freedesktop/portal/desktop", access)?
            .build()
            .await?;
        std::future::pending::<()>().await;
        Ok(())
    })
}
