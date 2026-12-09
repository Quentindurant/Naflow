#!/bin/bash
# Installe les outils de développement de Naflow sous Linux (Debian/Ubuntu, root) :
# Vulkan logiciel pour les tests GPU headless, cibles Rust Android/iOS/Windows/macOS,
# Android SDK + NDK (dans /opt/android-sdk, ou NAFLOW_SDK_DIR) et cargo-apk.
# Idempotent : ce qui est déjà installé est sauté. Ne fait jamais échouer l.appelant.
# Usage : sudo scripts/install-deps-linux.sh   (≈ 30 s pour le SDK, +2 min pour cargo-apk)
export PATH="/root/.cargo/bin:$PATH"
SDK="${NAFLOW_SDK_DIR:-/opt/android-sdk}"
NDK_VER=27.2.12479018
log() { echo "[naflow-setup] $*"; }
apt-get install -y --no-install-recommends mesa-vulkan-drivers libxkbcommon-dev >/dev/null 2>&1 \
  || { apt-get update >/dev/null 2>&1 && apt-get install -y --no-install-recommends mesa-vulkan-drivers libxkbcommon-dev >/dev/null 2>&1; } \
  || log "échec : Vulkan logiciel"
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android \
  aarch64-apple-ios aarch64-apple-ios-sim aarch64-apple-darwin x86_64-pc-windows-msvc >/dev/null 2>&1 \
  || log "échec : cibles Rust"
if [ ! -d "$SDK/ndk/$NDK_VER" ]; then
  ( mkdir -p "$SDK" && cd "$SDK" \
    && curl -sSfL -o cmdtools.zip https://dl.google.com/android/repository/commandlinetools-linux-11076708_latest.zip \
    && rm -rf tmp cmdline-tools/latest && unzip -q -o cmdtools.zip -d tmp && mkdir -p cmdline-tools \
    && mv tmp/cmdline-tools cmdline-tools/latest && rm -rf tmp cmdtools.zip \
    && (yes | ANDROID_HOME="$SDK" cmdline-tools/latest/bin/sdkmanager --licenses >/dev/null 2>&1; true) \
    && ANDROID_HOME="$SDK" cmdline-tools/latest/bin/sdkmanager "platforms;android-34" "build-tools;34.0.0" \
       "platform-tools" "ndk;$NDK_VER" >/dev/null ) || log "échec : SDK/NDK Android"
fi
command -v cargo-apk >/dev/null 2>&1 || cargo install cargo-apk --locked >/dev/null 2>&1 || log "échec : cargo-apk"
log "terminé"
exit 0
