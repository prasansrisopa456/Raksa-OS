#!/bin/sh
# ทดสอบและบิลด์ raksa-sign ใน container · Rust ตรึงด้วย digest และใช้เวอร์ชันตาม Cargo.lock
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$ROOT/.cache/cargo"
docker run --rm -v "$ROOT/tools/sign:/src:ro" -v "$ROOT/.cache:/cache" -w /src \
    -e CARGO_HOME=/cache/cargo -e CARGO_TARGET_DIR=/cache/target-sign \
    rust:1@sha256:df62ac7989cb1de3fe91497ed50fdb5148534baafcb75bdabef0a5f7b965f7a2 \
    sh -ec 'rustup component add clippy rustfmt >/dev/null 2>&1; cargo fmt --check; cargo clippy --locked --all-targets -- -D warnings; cargo test --locked; cargo build --locked --release'
