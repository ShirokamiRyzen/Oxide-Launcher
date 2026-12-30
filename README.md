<p align="center">
  <img src="assets/icons/oxide.png" width="96" alt="Oxide Launcher" />
</p>

<h1 align="center">Oxide Launcher</h1>

<p align="center">
  A fast, lightweight, pure-native Rust Minecraft launcher built with <code>eframe</code> / <code>egui</code> for Windows Desktop — plus an <strong>experimental</strong> native Android (<code>arm64-v8a</code>) port powered by the same Rust core.
</p>

---

## Workspace Architecture

- `crates/oxide-core` — Shared Rust core (Mojang/Fabric/Quilt/Forge/NeoForge installers, Modrinth client, Microsoft/Yggdrasil/Offline auth, skin/cape renderer, launch spec builder).
- `crates/oxide-desktop` — Windows Desktop launcher (`eframe` / `egui`).
- `crates/oxide-android-jni` — Android JNI bridge (`cdylib` `oxide_android`).
- `android/` — Android Jetpack Compose launcher + native C/JNI JVM/SDL3/GLFW runtime (`arm64-v8a`).

---

## Desktop Features (Windows x64)

- **Pure Native UI**: Minimalist Oxide Slate Dark interface with progress bars, toggle switches, sleek sliders, and confirmation modals before destructive actions.
- **Multi-Auth Support**:
  - **Microsoft Official**: OAuth2 Device Code sign-in with Xbox Live / XSTS / Minecraft Services & token refresh.
  - **Third-Party (Yggdrasil)**: Built-in presets for **Ely.by**, **LittleSkin**, and **Custom** auth servers with automatic `authlib-injector` download & injection.
  - **Offline**: Standard Minecraft UUID v3 offline accounts.
- **3D Skin & Cape Previewer**:
  - Pure-Rust perspective-correct Z-buffered 3D viewer directly in the Accounts page.
  - Supports **Classic (4px)** & **Slim (3px)** auto-detection, outer skin layers, Idle/Walk/Pause animations, spin toggle, front/back presets, and custom local PNG cape preview/injection.
- **Game & Mod Loader Support**:
  - **Vanilla**, **Fabric**, **Quilt**, **Forge**, and **NeoForge** with unified version selection and automatic latest-loader resolution.
  - Concurrent asset/library downloader with SHA-1 verification and automatic Forge/NeoForge processor execution.
- **Modrinth Content Manager (Mods, Resource Packs & Shader Packs)**:
  - Browse, search, and 1-click install **Mods**, **Resource Packs**, and **Shader Packs** with automatic required mod dependency resolution, clean Markdown/HTML project descriptions, and live install progress/toast feedback (Vanilla instances do not allow mods).
  - Enable/disable (`.jar`/`.zip` ↔ `.disabled`), check updates, and update all items.
  - **Copy & Update**: Duplicate an instance to a newer Minecraft version & loader and automatically migrate/update compatible mods, resource packs, and shader packs.
  - **Clean Instance Deletion**: Automatically removes unused Minecraft version and loader files when no remaining instance references them.
- **Java Runtime Manager**:
  - Download and manage **Eclipse Temurin** (Java 8, 17, 21, 25) and **Azul Zulu** (Java 8, 17, 21) JREs directly in the launcher, plus auto-detection of system Java.
- **Performance & Display Settings**:
  - Configurable JVM GC presets (Optimized G1GC, ZGC, Default), CPU priority boost, dedicated GPU preference, minimize-on-launch, memory/download sliders, and resolution presets.

---

## Android (`arm64-v8a`) — Experimental

> [!WARNING]
> **Experimental**: Android support is currently under active development. Crashes, graphical glitches, or loader/version incompatibilities may still occur depending on device GPU drivers and Minecraft version.

- **Data Directory**: `/storage/emulated/0/oxide-data` (instances, assets, libraries, mods, `config.json`, logs). Executable Android JRE runtimes are stored in app-private storage (`/data/user/0/com.oxide.launcher/files/runtimes`).
- **Supported Renderers**:
  - **MobileGLues** (GLES 3.2 -> OpenGL 4.0)
  - **ANGLE** (Vulkan/GLES via MobileGLues)
  - **GL4ES (NG-GL4ES)**
  - **Zink** (Vulkan -> OpenGL via Mesa OSMesa)
- **Controls & Performance**:
  - Native-like frosted vector touch controls (D-Pad with slide/double-tap Sprint, Sneak/Descend, Jump/Fly, Attack, Use, Inventory, Drop 1/Stack, interactive hotbar tap/long-press), drag-and-drop layout editor, camera drag look, and configurable **Render Scale** (`50%`–`100%`).
- **Android JREs**: 1-click download for Android `aarch64` Java 8 / 17 / 21 / 25 builds (or local `.tar.xz`/`.tar.gz`/`.zip` import) inside **Settings**.

---

## Build & Run

### Windows Desktop
```bash
# Run unit tests (core + desktop)
cargo test -p oxide-core -p oxide-desktop

# Build optimized release binary
cargo build --release -p oxide-desktop

# Run release binary
./target/release/oxide-launcher.exe
```

### Android (`arm64-v8a`, Experimental)
Requires Android SDK + NDK `28.2.13676358`, CMake `3.31.6`, Rust `aarch64-linux-android` target, and `cargo-ndk`:

```powershell
# Windows PowerShell (debug or signed release with android/.env)
powershell -ExecutionPolicy Bypass -File android/scripts/build-android.ps1
powershell -ExecutionPolicy Bypass -File android/scripts/build-android.ps1 -Release
```

```bash
# Linux / macOS
./android/scripts/build-android.sh
RELEASE=true ./android/scripts/build-android.sh
```

---

## License & Third-Party Attributions

Oxide Launcher is free software licensed under the **GNU General Public License v3.0 (GPL-3.0)** — see [LICENSE](LICENSE).

Full third-party notices, licenses, and upstream project credits for bundled Android native libraries, SDL3, MobileGlues, OpenJDK runtimes, and `authlib-injector` are listed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
