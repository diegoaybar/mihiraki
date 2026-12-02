#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

: "${WASI_SDK_PATH:?Set WASI_SDK_PATH to a wasi-sdk folder (https://github.com/WebAssembly/wasi-sdk/releases)}"
export CC_wasm32_wasip1="$WASI_SDK_PATH/bin/clang"
export AR_wasm32_wasip1="$WASI_SDK_PATH/bin/llvm-ar"
export CFLAGS_wasm32_wasip1="--sysroot=$WASI_SDK_PATH/share/wasi-sysroot -O2"

cargo build -p mihiraki-web --target wasm32-wasip1 --profile web
cp target/wasm32-wasip1/web/mihiraki_web.wasm site/convert/mihiraki.wasm
ls -l site/convert/mihiraki.wasm
