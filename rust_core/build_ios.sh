#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
OUT_FW="${ROOT_DIR}/Frameworks/JokerCore.xcframework"

cd "${SCRIPT_DIR}"

TARGET_DIR="${CARGO_TARGET_DIR:-${SCRIPT_DIR}/target}"

echo "==> Running Rust unit tests..."
cargo test --release

echo "==> Building release static libraries for iOS targets..."
cargo build --release --target aarch64-apple-ios
cargo build --release --target aarch64-apple-ios-sim
cargo build --release --target x86_64-apple-ios

SIM_FAT_DIR="${TARGET_DIR}/ios-sim-fat"
mkdir -p "${SIM_FAT_DIR}"

echo "==> Creating universal simulator static library..."
lipo -create \
    "${TARGET_DIR}/aarch64-apple-ios-sim/release/libjoker_core.a" \
    "${TARGET_DIR}/x86_64-apple-ios/release/libjoker_core.a" \
    -output "${SIM_FAT_DIR}/libjoker_core.a"

echo "==> Packaging JokerCore.xcframework..."
rm -rf "${OUT_FW}"
mkdir -p "${ROOT_DIR}/Frameworks"

xcodebuild -create-xcframework \
    -library "${TARGET_DIR}/aarch64-apple-ios/release/libjoker_core.a" \
    -headers "${SCRIPT_DIR}/include" \
    -library "${SIM_FAT_DIR}/libjoker_core.a" \
    -headers "${SCRIPT_DIR}/include" \
    -output "${OUT_FW}"

echo "==> Auditing compiled arm64 binary for plaintext secret leaks..."
LEAKS=$(strings "${TARGET_DIR}/aarch64-apple-ios/release/libjoker_core.a" | grep -E "jokk?ergems\.com|6842202381|privacy-policy|support\.html|com\.studio\.jokergems|JKR-GEMS|Jewel Match Board" || true)
if [ -n "${LEAKS}" ]; then
    echo "ERROR: Found leaked plaintext strings in binary:"
    echo "${LEAKS}"
    exit 1
else
    echo "PASS: Zero plaintext URLs, IDs, or salt strings found in libjoker_core.a!"
fi

echo "==> JokerCore.xcframework built at ${OUT_FW}"
