# Third-Party Licenses & Attributions

Oxide Launcher is licensed under the **GNU General Public License v3.0 (GPL-3.0)** (`LICENSE`).
The Android (`arm64-v8a`) experimental runtime bundles or downloads the following third-party open-source components, which remain under their respective licenses:

| Component | Purpose | License | Upstream |
| :--- | :--- | :--- | :--- |
| **ZalithLauncher 2** | Bundled Android native libraries (`libopenal.so`, `libspirv-cross-c-shared.so`, `libgl4es_114.so`, `libng_gl4es.so`, `libEGL_angle.so`, `libGLESv2_angle.so`, `libEGL_mesa.so`, `libzink_dri.so`, `libglapi.so`, `libOSMesa_2300d.so`, `libVkLayer_khronos_timeline_semaphore.so`, `libfreetype.so`, `libshaderc.so`, `liblwjgl_tinyfd.so`, `liblwjgl_nanovg.so`, `liblwjgl_spng.so`) | **GPL-3.0** | https://github.com/ZalithLauncher/ZalithLauncher2 |
| **FlameLauncher-SDL3** | Android `arm64-v8a` LWJGL 3.4.3 natives & `libSDL3.so` build | **GPL-3.0** / **BSD-3-Clause** (LWJGL) | https://github.com/FlameLaunchers/FlameLauncher-SDL3 |
| **SDL3 (`libsdl-org/SDL`)** | Android Java/JNI bridge (`org.libsdl.app.*`, `release-3.4.16`) & window/input layer | **zlib License** | https://github.com/libsdl-org/SDL |
| **MobileGlues** | OpenGL ES 3.2 -> OpenGL 4.0 translation layer (`libmobileglues.so`) | **LGPL-2.1** | https://github.com/MobileGL-Dev/MobileGlues-release |
| **AngelAuraMC OpenJDK Builds** | Optional Android `aarch64` Java 8 / 17 / 21 / 25 JRE downloads | **GPL-2.0 with Classpath Exception** | https://github.com/AngelAuraMC/angelauramc-openjdk-build |
| **Java Native Access (JNA)** | Android Bionic `libjnidispatch.so` (`net.java.dev.jna:jna:5.15.0`) | **Apache-2.0** / **LGPL-2.1** | https://github.com/java-native-access/jna |
| **authlib-injector** | Yggdrasil & custom cape authentication agent | **GPL-3.0** | https://github.com/yushijinhun/authlib-injector |
| **Mesa (Zink / OSMesa)** | Vulkan-to-OpenGL translation (`libzink_dri.so`, `libOSMesa_2300d.so`, `libEGL_mesa.so`, `libglapi.so`) | **MIT** | https://www.mesa3d.org/ |
| **ANGLE** | OpenGL ES on Vulkan (`libEGL_angle.so`, `libGLESv2_angle.so`) | **BSD-3-Clause** | https://chromium.googlesource.com/angle/angle |
| **GL4ES / NG-GL4ES** | OpenGL -> OpenGL ES translation (`libgl4es_114.so`, `libng_gl4es.so`) | **MIT** | https://github.com/ptitSeb/gl4es |
| **OpenAL Soft** | 3D positional audio (`libopenal.so`) | **LGPL-2.0+** | https://github.com/kcat/openal-soft |
| **FreeType** | Font rasterization (`libfreetype.so`) | **FTL / GPL-2.0** | https://freetype.org/ |

In accordance with **GPL-3.0** and **LGPL-2.1**, complete source code for Oxide Launcher (including the custom `glfw_sdl3_shim.c` and `oxide_runtime.c` native glue) is available in this repository, and all upstream sources are linked above.
