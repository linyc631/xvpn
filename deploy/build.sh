#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
(cd web && npm ci --ignore-scripts --no-audit && npm run build)
target=x86_64-unknown-linux-musl
(cd backend && cargo test --locked && cargo zigbuild --target "$target" --release --locked)
mkdir -p bin
cp "backend/target/$target/release/xvpn" bin/xvpn
