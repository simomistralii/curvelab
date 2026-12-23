#!/bin/bash
# Rebuild the Android + Rust toolchain from nothing. No root needed.
# Everything lands in /tmp/toolchain, which does not survive a rebuild of this
# machine; this script does, so run it first if /tmp/toolchain is missing.
set -e
mkdir -p /tmp/dl /tmp/toolchain && cd /tmp/dl
[ -d /tmp/toolchain/jdk17 ] || {
  curl -sSL -o jdk17.tar.gz "https://api.adoptium.net/v3/binary/latest/17/ga/linux/x64/jdk/hotspot/normal/eclipse"
  tar xzf jdk17.tar.gz -C /tmp/toolchain && mv /tmp/toolchain/jdk-17* /tmp/toolchain/jdk17
}
[ -d /tmp/toolchain/gradle ] || {
  curl -sSL -o gradle.zip "https://services.gradle.org/distributions/gradle-8.9-bin.zip"
  unzip -q gradle.zip -d /tmp/toolchain && mv /tmp/toolchain/gradle-8.9 /tmp/toolchain/gradle
}
[ -d /tmp/toolchain/android-sdk/platforms ] || {
  curl -sSL -o cmdline-tools.zip "https://dl.google.com/android/repository/commandlinetools-linux-11076708_latest.zip"
  mkdir -p /tmp/toolchain/android-sdk/cmdline-tools
  unzip -q cmdline-tools.zip -d /tmp/toolchain/android-sdk/cmdline-tools
  mv /tmp/toolchain/android-sdk/cmdline-tools/cmdline-tools /tmp/toolchain/android-sdk/cmdline-tools/latest
  export JAVA_HOME=/tmp/toolchain/jdk17
  export JAVA_OPTS="-Xmx600m"
  yes | /tmp/toolchain/android-sdk/cmdline-tools/latest/bin/sdkmanager --sdk_root=/tmp/toolchain/android-sdk --licenses >/dev/null
  /tmp/toolchain/android-sdk/cmdline-tools/latest/bin/sdkmanager --sdk_root=/tmp/toolchain/android-sdk \
    --install "platform-tools" "platforms;android-34" "build-tools;34.0.0" "ndk;27.0.12077973"
}
[ -d /tmp/toolchain/cargo/bin ] || {
  curl -sSL -o rustup-init "https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init"
  chmod +x rustup-init
  RUSTUP_HOME=/tmp/toolchain/rustup CARGO_HOME=/tmp/toolchain/cargo \
    ./rustup-init -y --no-modify-path --default-toolchain stable --profile minimal
  RUSTUP_HOME=/tmp/toolchain/rustup CARGO_HOME=/tmp/toolchain/cargo PATH=/tmp/toolchain/cargo/bin:$PATH \
    rustup target add aarch64-linux-android
}
echo "toolchain ready"
