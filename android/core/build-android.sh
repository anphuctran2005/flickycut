#!/usr/bin/env bash
set -euo pipefail

# Builds FlickyCut's zero-dependency Rust core (`libflickycut_core.so`) for Android ABIs
# and copies the resulting shared libraries into `android/app/src/main/jniLibs/<abi>/`.
#
# Prerequisites:
#   - Rust toolchain via rustup
#   - Android NDK r27+ (`ANDROID_NDK_HOME` or `$ANDROID_HOME/ndk/<version>`)
#   - `cargo-ndk` (`cargo install cargo-ndk`)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MANIFEST_PATH="${SCRIPT_DIR}/Cargo.toml"
OUT_DIR="${SCRIPT_DIR}/../app/src/main/jniLibs"

TARGETS=(
  "aarch64-linux-android"
  "armv7-linux-androideabi"
  "x86_64-linux-android"
)

if ! command -v cargo-ndk >/dev/null 2>&1; then
  echo "error: cargo-ndk not found. Install it with: cargo install cargo-ndk" >&2
  exit 1
fi

echo "Ensuring Rust Android targets are installed..."
rustup target add "${TARGETS[@]}"

echo "Building libflickycut_core.so into ${OUT_DIR}..."
cargo ndk \
  -t arm64-v8a \
  -t armeabi-v7a \
  -t x86_64 \
  -o "${OUT_DIR}" \
  build --release --manifest-path "${MANIFEST_PATH}"

echo "Done. Built libraries:"
find "${OUT_DIR}" -name "libflickycut_core.so" -exec ls -lh {} +
