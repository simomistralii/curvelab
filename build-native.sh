#!/bin/bash
# Build the Rust core for arm64 and link the JNI shim into the APK's jniLibs.
set -e
cd "$(dirname "$0")"
export RUSTUP_HOME=/tmp/toolchain/rustup CARGO_HOME=/tmp/toolchain/cargo
export PATH=/tmp/toolchain/cargo/bin:$PATH
NDK=/tmp/toolchain/android-sdk/ndk/27.0.12077973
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
