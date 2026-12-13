# AVE Launcher (`v1.1.4`)

A high-performance, cross-platform **Minecraft: Java Edition** launcher built in **Rust** and **Slint UI**, with automatic **AVE Boost** FPS optimization, version-compatible mod stack provisioning, custom 3D skins & capes, Microsoft OAuth + offline accounts, and a native **Android** Java runtime engine (`io.avelauncher`).

---

## Key Features

### 1. AVE Boost FPS Optimization Engine (`ave-performance`)
- **Automatic Hardware Tuning**: Detects CPU cores, system RAM, and GPU profile to compute optimal JVM arguments (G1GC / ZGC tuning, memory allocation, thread counts) and `options.txt` settings (`renderDistance`, `simulationDistance` clamped to valid ranges, `maxFps`, `enableVsync`, `rawMouseInput`, `entityShadows`, `graphicsMode`, `ao`, `renderClouds`, `particles`).
- **Optimization Profiles**: Switch between `MaximumPerformance`, `Balanced`, `Quality`, and `Custom` per instance or globally.
- **Native Hybrid Engine (`ave-hybrid-engine`)**: Bundled Fabric performance companion mod (`ave-hybrid-engine-0.3.0.jar`) automatically installed on Fabric/Quilt instances.

### 2. Automatic Version-Compatible Mod Stack (`ave-mods`)
Whenever you create a new instance (defaulting to **Fabric**) or launch an instance, AVE Launcher resolves and downloads **version-compatible** FPS optimization mods and their required dependencies directly from Modrinth for your exact Minecraft version (`1.20.x`, `1.21.x`, `1.21.11`, `26.x`, etc.):
- **Fabric / Quilt**: `fabric-api`, `sodium`, `lithium`, `ferrite-core`, `entityculling`, `immediatelyfast`, `krypton`, `modmenu` + `ave-hybrid-engine`.
- **NeoForge**: `sodium`, `lithium`, `ferrite-core`, `entityculling`, `immediatelyfast`, `modernfix`.
- **Forge**: `embeddium`, `ferrite-core`, `entityculling`, `immediatelyfast`, `modernfix`.
- **Mod Browser & Management**: Search Modrinth, filter by version/loader, install/toggle/remove `.jar` mods per instance, and import `.mrpack` / Modpacks.

### 3. Cross-Platform Native Support
- **Linux**: `.deb` package and portable `.tar.gz` with desktop entry, GameMode integration, and automatic Temurin Java provisioning (`Java 8 / 17 / 21+`).
- **Windows**: NSIS installer (`ave-launcher-setup-1.1.4.exe`) and portable `.exe` with high-performance GPU registry preference (`GpuPreference=2`) and automatic updates.
- **Android (`io.avelauncher`)**:
  - Runs Mojang Java Edition versions **natively inside AVE Launcher's own APK** (no external Pojav/Horizon app required).
  - Bundles Android-bionic OpenJDK `jre-8`, `jre-17`, and `jre-21`, `lwjgl-glfw-classes.jar`, `libgl4es_114.so`, `libpojavexec.so`, `liblwjgl*.so`, and `libopenal.so`.
  - Dedicated `AveGameActivity` (`sensorLandscape`, `:game` process) with fullscreen `SurfaceView` and an AVE on-screen touch HUD (`WASD`, `SNEAK`, `RUN`, `ATK`, `USE`, `INV`, `JUMP`, `ESC`, `CHAT`, `KB`, `F3`, `F5`, `Q`).

### 4. Accounts, Custom 3D Skins & Capes
- **Microsoft OAuth**: Browser-based sign-in with automatic token exchange and Xbox Live / Minecraft profile verification, plus offline player profiles.
- **3D Skin & Cape Studio**: Live 3D skin/cape preview, bundled default capes, custom skin/cape upload, local `AVE_Local_Skin_Pack.zip` resource pack generation (with `min_format`/`max_format` support for MC 1.20–1.21.11+), and `ave-cosmetics-agent.jar` + cosmetics relay sync.

### 5. Instances, Servers & Rich Presence
- **Instance Manager**: Side-by-side Vanilla, Fabric, NeoForge, Forge, Quilt, and OptiFine instances stored in SQLite (`ave-launcher.db`), with optional shared `options.txt` and `servers.dat`.
- **Mojang Manifest v2**: Live release & snapshot version browser, parallel SHA-1 verified `client.jar`, library, Fabric Loader, and asset downloads.
- **Multiplayer & Discord RPC**: Partner server sync, quick-join (`--quickPlayMultiplayer`), Discord Rich Presence status, and live telemetry/auto-update support.

---

## Workspace Architecture

| Crate | Responsibility |
| --- | --- |
| `crates/ave-platform` | OS detection, CPU/RAM/GPU hardware specs, data/cache/instance paths |
| `crates/ave-security` | Token/credential storage and integrity helpers |
| `crates/ave-storage` | SQLite persistence (`ave-launcher.db`) for settings, accounts, instances |
| `crates/ave-performance` | AVE Boost JVM & `options.txt` optimization engine |
| `crates/ave-graphics` | Renderer backend & GPU preference configuration |
| `crates/ave-versions` | Mojang Version Manifest v2, library rules, Java version resolution |
| `crates/ave-downloads` | Parallel async downloader with SHA-1 checksum verification |
| `crates/ave-auth` | Microsoft OAuth, Xbox Live, and Minecraft token flow |
| `crates/ave-java` | Temurin JRE discovery/provisioning and `JavaLaunchPlan` builder |
| `crates/ave-bedrock` | Bedrock helper integration |
| `crates/ave-mods` | Modrinth API v2 client with recursive dependency resolution |
| `crates/ave-instances` | Instance lifecycle, cloning, import/export |
| `crates/ave-core` | Core coordinator (`AveCore`), Discord RPC, launcher state |
| `crates/ave-ui` | Slint UI bindings, 3D skin renderer, launch pipeline, Android JNI bridge |

`ui/` contains the Slint UI definitions (`main.slint`, `themes/ave_theme.slint`, `components/ave_components.slint`).
`platforms/android/` contains the Android Gradle project (`AveMainActivity.kt`, `AveGameActivity.java`, JNI bridge, bundled JREs & native libraries).

---

## Building from Source

### Desktop (Linux / Windows)
```bash
cargo build --release -p ave-ui
```

### Android (`arm64-v8a` APK)
Requires `cargo-ndk`, Android NDK 27+, Android SDK platform 35, and Gradle:
```bash
cargo ndk -t arm64-v8a --platform 26 -o platforms/android/app/src/main/jniLibs build --release -p ave-ui
cd platforms/android
gradle assembleRelease
```

---

## License
Licensed under **GPL-3.0-or-later**.
