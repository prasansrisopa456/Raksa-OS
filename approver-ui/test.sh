#!/bin/sh
# ทดสอบหน้าต่างอนุมัติบนจอจำลอง (Xvfb) ใน container Linux · ผลบิลด์อยู่ในตัว container
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
docker run --rm -v "$ROOT/approver-ui:/src/approver-ui" -v "$ROOT/broker:/src/broker:ro" -w /src/approver-ui \
    -e CARGO_HOME=/tmp/c -e CARGO_TARGET_DIR=/tmp/target rust:1 \
    sh -c 'apt-get update -qq >/dev/null 2>&1 && apt-get install -y -qq libgtk-4-dev xvfb dbus fonts-noto >/dev/null 2>&1 \
        && rustup component add clippy rustfmt >/dev/null 2>&1 \
        && cargo fmt --check && cargo clippy --all-targets -- -D warnings \
        && GDK_BACKEND=x11 GSK_RENDERER=cairo GTK_A11Y=none xvfb-run -a dbus-run-session -- cargo test'
