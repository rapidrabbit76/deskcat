#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p dist
cargo build --locked --release --manifest-path app/mac/Cargo.toml
install -m 755 app/mac/target/release/deskcat dist/deskcat
if [[ -f "$HOME/export-esp.sh" ]]; then source "$HOME/export-esp.sh"; fi
cd firmware
cargo +esp build --release --locked "$@"
release=target/xtensa-esp32s3-espidf/release
espflash save-image -S --chip esp32s3 --flash-mode dio --flash-size 16mb --merge --skip-padding \
    --bootloader "$release"/build/esp-idf-sys-*/out/build/bootloader/bootloader.bin \
    --partition-table "$release"/build/esp-idf-sys-*/out/build/partition_table/partition-table.bin \
    "$release/deskcat-fw" ../dist/deskcat-s3.bin
dd if=../dist/deskcat-s3.bin of=../dist/deskcat-app.bin bs=65536 skip=1 2>/dev/null
