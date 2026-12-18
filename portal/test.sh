#!/bin/sh
# ทดสอบใน container Linux (ใช้ได้จาก macOS) · ผลบิลด์อยู่ใน ../.cache/
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$ROOT/.cache/cargo"
docker run --rm -v "$ROOT/portal:/src" -v "$ROOT/.cache:/cache" -w /src \
    -e CARGO_HOME=/cache/cargo -e CARGO_TARGET_DIR=/tmp/target rust:1 \
    sh -c 'apt-get update -qq >/dev/null 2>&1 && apt-get install -y -qq dbus >/dev/null 2>&1 && rustup component add clippy rustfmt >/dev/null 2>&1 && cargo fmt --check && cargo clippy --all-targets -- -D warnings && dbus-run-session -- cargo test'
