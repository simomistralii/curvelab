#!/bin/bash
# Build the Rust core and link the JNI shim into the APK's jniLibs, once per ABI.
#
# 0.2.0 shipped arm64-v8a only: it would not install on a 32-bit phone and would
# not run in an emulator, so nothing but a recent arm64 device could open it.
# The three ABIs below cover current phones, older 32-bit ones, and the x86_64
# emulator that CI and a desktop use.
#
# Each library is linked with max-page-size=16384 so that its segments are laid
# out for a 16 KB page. Android 15 devices with 16 KB pages refuse to load a
# 4 KB-aligned library, and in this app that failure is silent: every screen
# falls back to "native core not available" with no way to tell why.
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
API=26

# rust target : android abi : ndk clang prefix
TARGETS="
aarch64-linux-android:arm64-v8a:aarch64-linux-android
armv7-linux-androideabi:armeabi-v7a:armv7a-linux-androideabi
x86_64-linux-android:x86_64:x86_64-linux-android
"

mkdir -p native/.cargo
{
  for row in $TARGETS; do
    rust_target="${row%%:*}"; rest="${row#*:}"; clang_prefix="${rest#*:}"
    echo "[target.$rust_target]"
    echo "linker = \"$TC/bin/$clang_prefix$API-clang\""
  done
} > native/.cargo/config.toml

for row in $TARGETS; do
  rust_target="${row%%:*}"; rest="${row#*:}"
  abi="${rest%%:*}"; clang_prefix="${rest#*:}"
  CC="$TC/bin/$clang_prefix$API-clang"
  if [ ! -x "$CC" ]; then
    echo "no compiler for $abi at $CC" >&2
    exit 1
  fi
  echo "== $abi ($rust_target)"
  (cd native && cargo build --release --target "$rust_target" --offline)
  mkdir -p "app/src/main/jniLibs/$abi"
  "$CC" -shared -fPIC -O2 \
    -Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384 \
    -o "app/src/main/jniLibs/$abi/libcurvelab.so" \
    native/jni/jni_shim.c "native/target/$rust_target/release/libcurvelab_core.a" \
    -llog -ldl -lm
  "$TC/bin/llvm-strip" --strip-unneeded "app/src/main/jniLibs/$abi/libcurvelab.so"
  # Fail the build rather than ship a library a 16 KB-page device cannot map.
  align=$("$TC/bin/llvm-readelf" -l "app/src/main/jniLibs/$abi/libcurvelab.so" \
    | awk '$1=="LOAD"{print $NF}' | sort -u)
  for a in $align; do
    if [ "$a" != "0x4000" ] && [ "$a" != "0x10000" ]; then
      echo "$abi: LOAD segment alignment is $a, expected 0x4000 or 0x10000" >&2
      exit 1
    fi
  done
  echo "   $abi aligned at $align"
done
echo "native ready"
