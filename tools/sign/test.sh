#!/bin/sh
# ทดสอบและบิลด์ raksa-sign ใน container · Go ตรึงด้วย digest
set -eu
DIR=$(cd "$(dirname "$0")" && pwd)
docker run --rm -v "$DIR:/src:ro" -w /src -e GOTOOLCHAIN=local \
    golang:1.27@sha256:69a66737734b5ce5a8fd0d5f4a6f2cfa052d4c5771d9617947b0603680551deb \
    sh -ec 'test -z "$(gofmt -l .)" || { gofmt -d .; exit 1; }; go vet ./... && go test ./...'
