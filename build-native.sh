#!/bin/bash
# Build the Rust core for arm64 and link the JNI shim into the APK's jniLibs.
set -e
cd "$(dirname "$0")"
# Use the sandbox toolchain when it is there; otherwise the ambient one (CI).
if [ -x /tmp/toolchain/cargo/bin/cargo ]; then
  export RUSTUP_HOME=/tmp/toolchain/rustup CARGO_HOME=/tmp/toolchain/cargo
  export PATH=/tmp/toolchain/cargo/bin:$PATH
fi
SDK="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-/tmp/toolchain/android-sdk}}"
NDK="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* 2>/dev/null | sort -V | tail -1)}"
if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then
  echo "No NDK found. Install one with: sdkmanager \"ndk;27.0.12077973\"" >&2
  exit 1
fi
echo "using NDK at $NDK"
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64
mkdir -p native/.cargo
cat > native/.cargo/config.toml <<EOF
[target.aarch64-linux-android]
linker = "$TC/bin/aarch64-linux-android26-clang"
EOF
(cd native && cargo build --release --target aarch64-linux-android --offline)
mkdir -p app/src/main/jniLibs/arm64-v8a
$TC/bin/aarch64-linux-android26-clang -shared -fPIC -O2 \
  -o app/src/main/jniLibs/arm64-v8a/libcurvelab.so \
  native/jni/jni_shim.c native/target/aarch64-linux-android/release/libcurvelab_core.a \
  -llog -ldl -lm
$TC/bin/llvm-strip --strip-unneeded app/src/main/jniLibs/arm64-v8a/libcurvelab.so
echo "native ready"
