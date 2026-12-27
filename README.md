<p align="center">
  <img src="assets/icons/oxide.png" width="96" alt="Oxide Launcher" />
</p>

<h1 align="center">Oxide Launcher</h1>

<p align="center">
  A fast, lightweight, pure-native Rust Minecraft launcher built with <code>eframe</code> / <code>egui</code> — zero webview, zero terminal clutter.
</p>

---

## Features

- **Pure Native UI**: Minimalist Zinc Dark interface inspired by shadcn/ui with Windows 11-style progress bars, toggle switches, sleek sliders, and confirmation modals before destructive actions.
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
  - Browse, search, and 1-click install **Mods**, **Resource Packs**, and **Shader Packs** with automatic required mod dependency resolution, clean Markdown/HTML project descriptions, and live install progress/toast feedback.
  - Enable/disable (`.jar`/`.zip` ↔ `.disabled`), check updates, and update all items.
  - **Copy & Update**: Duplicate an instance to a newer Minecraft version & loader and automatically migrate/update compatible mods, resource packs, and shader packs.
  - **Clean Instance Deletion**: Automatically removes unused Minecraft version and loader files when no remaining instance references them.
- **Java Runtime Manager**:
  - Download and manage **Eclipse Temurin** (Java 8, 17, 21, 25) and **Azul Zulu** (Java 8, 17, 21) JREs directly in the launcher, plus auto-detection of system Java.
- **Performance & Display Settings**:
  - Configurable JVM GC presets (Optimized G1GC, ZGC, Default), CPU priority boost, dedicated GPU preference, minimize-on-launch, memory/download sliders, and resolution presets.

## Build & Run

### Prerequisites
- [Rust](https://rustup.rs/) toolchain (`x86_64-pc-windows-gnu` with MinGW-w64 `windres`, or `x86_64-pc-windows-msvc` with VS Build Tools)

### Commands
```bash
# Run unit tests
cargo test

# Build optimized release binary
cargo build --release

# Run release binary
./target/release/oxide-launcher.exe
```
