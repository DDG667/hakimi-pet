#!/usr/bin/env bash
# Build hakimi-pet Android APK (arm64-v8a).
# Usage: scripts/build-android.sh [debug|release]   (default: debug)
# Release requires release.keystore + release-keystore.properties in the repo root.
# Env overrides: ANDROID_HOME, ANDROID_NDK_HOME, JAVA_HOME.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

# --- Android SDK / NDK -------------------------------------------------------
if [[ -z "${ANDROID_HOME:-}" ]]; then
  for candidate in "$HOME/Android/Sdk" "/opt/android-sdk" "$HOME/Android/sdk"; do
    if [[ -d "$candidate/platforms" ]]; then
      ANDROID_HOME="$candidate"
      break
    fi
  done
fi
if [[ -z "${ANDROID_HOME:-}" || ! -d "$ANDROID_HOME" ]]; then
  echo "error: Android SDK not found. Set ANDROID_HOME." >&2
  exit 1
fi
export ANDROID_HOME

if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
  if [[ -d "$ANDROID_HOME/ndk" ]]; then
    latest_ndk="$(ls -1 "$ANDROID_HOME/ndk" | sort -V | tail -1)"
    ANDROID_NDK_HOME="$ANDROID_HOME/ndk/$latest_ndk"
  else
    echo "error: Android NDK not found under $ANDROID_HOME/ndk. Set ANDROID_NDK_HOME." >&2
    exit 1
  fi
fi
export ANDROID_NDK_HOME

HOST_TAG="linux-x86_64"
if [[ "$(uname -s)" == "Darwin" ]]; then
  HOST_TAG="darwin-x86_64"
fi
TOOLCHAIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST_TAG/bin"
if [[ ! -d "$TOOLCHAIN" ]]; then
  echo "error: NDK toolchain not found at $TOOLCHAIN" >&2
  exit 1
fi
API_LEVEL="${ANDROID_MIN_SDK:-26}"
CLANG="$TOOLCHAIN/aarch64-linux-android${API_LEVEL}-clang"
CLANGXX="$TOOLCHAIN/aarch64-linux-android${API_LEVEL}-clang++"
if [[ ! -x "$CLANG" ]]; then
  echo "error: NDK clang not found at $CLANG" >&2
  exit 1
fi

# --- JDK (Gradle 8.x needs JDK 17-24; pick an existing compatible one) ------
java_major() {
  local java_bin="$1/bin/java"
  [[ -x "$java_bin" ]] || return 1
  "$java_bin" -version 2>&1 | awk -F'"' '/version/ {print $2}' | awk -F. '{print $1}'
}
is_supported_jdk() {
  local home="$1"
  local major
  major="$(java_major "$home" 2>/dev/null || true)"
  [[ -n "$major" && "$major" -ge 17 && "$major" -le 24 ]]
}
if [[ -n "${JAVA_HOME:-}" ]] && is_supported_jdk "$JAVA_HOME"; then
  :
else
  for candidate in "$HOME/.local/share/hakimi-jdk21" "/usr/lib/jvm/java-21-openjdk" "/usr/lib/jvm/java-17-openjdk"; do
    if is_supported_jdk "$candidate"; then
      JAVA_HOME="$candidate"
      break
    fi
  done
fi
if ! is_supported_jdk "${JAVA_HOME:-}"; then
  JDK_DIR="$HOME/.local/share/hakimi-jdk21"
  if [[ ! -x "$JDK_DIR/bin/javac" ]]; then
    echo "Downloading Temurin JDK 21 to $JDK_DIR ..."
    mkdir -p "$JDK_DIR"
    tmp_tgz="$JDK_DIR/jdk21.tar.gz"
    curl -fSL -o "$tmp_tgz" \
      "https://api.adoptium.net/v3/binary/latest/21/ga/linux/x64/jdk/hotspot/normal/eclipse"
    tar -xzf "$tmp_tgz" --strip-components=1 -C "$JDK_DIR"
    rm -f "$tmp_tgz"
  fi
  JAVA_HOME="$JDK_DIR"
fi
export JAVA_HOME

# --- Rust cross-compile ------------------------------------------------------
export CC_aarch64_linux_android="$CLANG"
export CXX_aarch64_linux_android="$CLANGXX"
export AR_aarch64_linux_android="$TOOLCHAIN/llvm-ar"
export RANLIB_aarch64_linux_android="$TOOLCHAIN/llvm-ranlib"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CLANG"
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384"

echo "==> cargo build --lib --release --target aarch64-linux-android"
cargo build --lib --release --target aarch64-linux-android

SO_PATH="target/aarch64-linux-android/release/libhakimi_android.so"
JNI_DIR="android/app/src/main/jniLibs/arm64-v8a"
mkdir -p "$JNI_DIR"
cp "$SO_PATH" "$JNI_DIR/libhakimi_android.so"

# --- Gradle ------------------------------------------------------------------
BUILD_TYPE="${1:-debug}"
if [[ "$BUILD_TYPE" != "debug" && "$BUILD_TYPE" != "release" ]]; then
  echo "usage: $0 [debug|release]" >&2
  exit 1
fi
if [[ "$BUILD_TYPE" == "release" ]]; then
  if [[ ! -f "$ROOT/release.keystore" || ! -f "$ROOT/release-keystore.properties" ]]; then
    echo "error: release.keystore and release-keystore.properties must exist in $ROOT" >&2
    exit 1
  fi
fi

cd "$ROOT/android"
if [[ -x "./gradlew" ]]; then
  GRADLE="./gradlew"
else
  GRADLE="gradle"
fi
if [[ "$BUILD_TYPE" == "release" ]]; then
  echo "==> $GRADLE :app:assembleRelease"
  "$GRADLE" :app:assembleRelease --console=plain
  APK="$ROOT/android/app/build/outputs/apk/release/app-release.apk"
else
  echo "==> $GRADLE :app:assembleDebug"
  "$GRADLE" :app:assembleDebug --console=plain
  APK="$ROOT/android/app/build/outputs/apk/debug/app-debug.apk"
fi
echo
echo "APK built: $APK"
ls -lh "$APK"
