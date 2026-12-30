#!/usr/bin/env bash
set -euo pipefail

RELEASE=false
if [[ "${1:-}" == "--release" ]]; then
  RELEASE=true
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
ANDROID_DIR="$REPO_ROOT/android"
JNI_LIBS_DIR="$ANDROID_DIR/app/src/main/jniLibs"

# Load local .env if present (without overwriting existing shell env vars)
for env_file in "$ANDROID_DIR/.env" "$REPO_ROOT/.env"; do
  if [[ -f "$env_file" ]]; then
    while IFS='=' read -r key val; do
      key="${key#"${key%%[![:space:]]*}"}"
      key="${key%"${key##*[![:space:]]}"}"
      [[ -z "$key" || "$key" == \#* ]] && continue
      val="${val%$'\r'}"
      val="${val#\"}" ; val="${val%\"}"
      val="${val#\'}" ; val="${val%\'}"
      if [[ -z "${!key+x}" ]]; then
        export "$key=$val"
      fi
    done < "$env_file"
    break
  fi
done

if ! rustup target list --installed | grep -q "^aarch64-linux-android$"; then
  echo "Missing Rust target 'aarch64-linux-android'. Run: rustup target add aarch64-linux-android" >&2
  exit 1
fi

if ! command -v cargo-ndk >/dev/null 2>&1; then
  echo "Missing 'cargo-ndk'. Run: cargo install cargo-ndk" >&2
  exit 1
fi

cd "$REPO_ROOT"
CARGO_ARGS=(ndk -t arm64-v8a -o "$JNI_LIBS_DIR" build)
if [[ "$RELEASE" == "true" ]]; then
  CARGO_ARGS+=(--release)
fi
CARGO_ARGS+=(-p oxide-android-jni)

echo "Building liboxide_android.so (arm64-v8a)..."
cargo "${CARGO_ARGS[@]}"

ARM64_LIBS_DIR="$JNI_LIBS_DIR/arm64-v8a"
mkdir -p "$ARM64_LIBS_DIR"
if [[ ! -f "$ARM64_LIBS_DIR/liblwjgl.so" ]]; then
  echo "Downloading LWJGL 3.4.3 Android arm64-v8a natives..."
  curl -fsSL -o /tmp/oxide-lwjgl-arm64.zip "https://github.com/FlameLaunchers/FlameLauncher-SDL3/releases/download/lwjgl-v3.4.3-1/lwjgl-android-arm64-v8a.zip"
  unzip -jo /tmp/oxide-lwjgl-arm64.zip "*.so" -d "$ARM64_LIBS_DIR"
  rm -f /tmp/oxide-lwjgl-arm64.zip
fi
if [[ ! -f "$ARM64_LIBS_DIR/libSDL3.so" ]]; then
  echo "Downloading SDL3 Android arm64-v8a..."
  curl -fsSL -o "$ARM64_LIBS_DIR/libSDL3.so" "https://github.com/FlameLaunchers/FlameLauncher-SDL3/releases/download/sdl3-v3.4.16-3/libSDL3-android-arm64-v8a.so"
fi
if [[ ! -f "$ARM64_LIBS_DIR/libmobileglues.so" ]]; then
  echo "Downloading MobileGLues 2.0.1.1 arm64-v8a..."
  curl -fsSL -o /tmp/oxide-mobileglues.apk "https://github.com/MobileGL-Dev/MobileGlues-release/releases/download/V2.0.1.1/MobileGlues_2.0.1.1.apk"
  unzip -jo /tmp/oxide-mobileglues.apk "lib/arm64-v8a/*.so" -d "$ARM64_LIBS_DIR"
  rm -f /tmp/oxide-mobileglues.apk
fi
if [[ ! -f "$ARM64_LIBS_DIR/libopenal.so" || ! -f "$ARM64_LIBS_DIR/libshaderc.so" || ! -f "$ARM64_LIBS_DIR/libzink_dri.so" ]]; then
  echo "Downloading OpenAL, FreeType, SPIRV-Cross, Shaderc, GL4ES, Zink & ANGLE arm64-v8a..."
  curl -fsSL -o /tmp/zalith-2.9.3-arm64.apk "https://github.com/ZalithLauncher/ZalithLauncher2/releases/download/2.9.3/ZalithLauncher-2.9.3-arm64-v8a.apk"
  unzip -jo /tmp/zalith-2.9.3-arm64.apk \
    "lib/arm64-v8a/libopenal.so" \
    "lib/arm64-v8a/libspirv-cross-c-shared.so" \
    "lib/arm64-v8a/libgl4es_114.so" \
    "lib/arm64-v8a/libng_gl4es.so" \
    "lib/arm64-v8a/libEGL_angle.so" \
    "lib/arm64-v8a/libGLESv2_angle.so" \
    "lib/arm64-v8a/libEGL_mesa.so" \
    "lib/arm64-v8a/libzink_dri.so" \
    "lib/arm64-v8a/libglapi.so" \
    "lib/arm64-v8a/libOSMesa_2300d.so" \
    "lib/arm64-v8a/libVkLayer_khronos_timeline_semaphore.so" \
    "assets/app_runtime/lwjgl/3.4.1/natives/arm64-v8a/libfreetype.so" \
    "assets/app_runtime/lwjgl/3.4.1/natives/arm64-v8a/libshaderc.so" \
    "assets/app_runtime/lwjgl/3.4.1/natives/arm64-v8a/liblwjgl_tinyfd.so" \
    "assets/app_runtime/lwjgl/3.4.1/natives/arm64-v8a/liblwjgl_nanovg.so" \
    "assets/app_runtime/lwjgl/3.4.1/natives/arm64-v8a/liblwjgl_spng.so" \
    -d "$ARM64_LIBS_DIR"
  rm -f /tmp/zalith-2.9.3-arm64.apk
fi

cd "$ANDROID_DIR"
chmod +x ./gradlew
if [[ "$RELEASE" == "true" ]]; then
  ./gradlew assembleRelease
  echo "Android APK built: $ANDROID_DIR/app/build/outputs/apk/release/app-release.apk"
else
  ./gradlew assembleDebug
  echo "Android APK built: $ANDROID_DIR/app/build/outputs/apk/debug/app-debug.apk"
fi
