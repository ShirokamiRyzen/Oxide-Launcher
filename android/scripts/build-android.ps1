param(
    [switch]$Release
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$AndroidDir = Join-Path $RepoRoot "android"
$JniLibsDir = Join-Path $AndroidDir "app\src\main\jniLibs"

# Load local .env if present (without overwriting existing shell env vars)
foreach ($envFile in @((Join-Path $AndroidDir ".env"), (Join-Path $RepoRoot ".env"))) {
    if (Test-Path $envFile) {
        Get-Content $envFile | ForEach-Object {
            $line = $_.Trim()
            if ($line -and -not $line.StartsWith("#") -and $line.Contains("=")) {
                $parts = $line.Split("=", 2)
                $key = $parts[0].Trim()
                $val = $parts[1].Trim().Trim('"').Trim("'")
                if (-not (Test-Path "Env:$key")) {
                    Set-Item -Path "Env:$key" -Value $val
                }
            }
        }
        break
    }
}

# Locate Android SDK
$sdkCandidates = @(
    $env:ANDROID_HOME,
    $env:ANDROID_SDK_ROOT,
    "E:\Android\SDK",
    (Join-Path $env:LOCALAPPDATA "Android\Sdk")
) | Where-Object { $_ -and (Test-Path $_) }

$AndroidSdk = $sdkCandidates | Select-Object -First 1
if (-not $AndroidSdk) {
    throw "Android SDK not found. Set ANDROID_HOME or install Android SDK."
}
$env:ANDROID_HOME = $AndroidSdk

# Locate latest NDK if ANDROID_NDK_HOME is not set
if (-not $env:ANDROID_NDK_HOME -or -not (Test-Path $env:ANDROID_NDK_HOME)) {
    $ndkRoot = Join-Path $AndroidSdk "ndk"
    if (-not (Test-Path $ndkRoot)) {
        throw "Android NDK not found under $ndkRoot."
    }
    $latestNdk = Get-ChildItem $ndkRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
    if (-not $latestNdk) {
        throw "No NDK versions found under $ndkRoot."
    }
    $env:ANDROID_NDK_HOME = $latestNdk.FullName
}

# Locate JDK if JAVA_HOME is not set
if (-not $env:JAVA_HOME -or -not (Test-Path $env:JAVA_HOME)) {
    $jbr = "C:\Program Files\Android\Android Studio\jbr"
    if (Test-Path $jbr) {
        $env:JAVA_HOME = $jbr
    }
}

# Check Rust target & cargo-ndk
$installedTargets = rustup target list --installed
if ($installedTargets -notcontains "aarch64-linux-android") {
    throw "Missing Rust target 'aarch64-linux-android'. Run: rustup target add aarch64-linux-android"
}
if (-not (Get-Command cargo-ndk -ErrorAction SilentlyContinue)) {
    throw "Missing 'cargo-ndk'. Run: cargo install cargo-ndk"
}

Write-Host "Using ANDROID_HOME: $env:ANDROID_HOME"
Write-Host "Using ANDROID_NDK_HOME: $env:ANDROID_NDK_HOME"

Push-Location $RepoRoot
try {
    $cargoArgs = @("ndk", "-t", "arm64-v8a", "-o", $JniLibsDir, "build")
    if ($Release) {
        $cargoArgs += "--release"
    }
    $cargoArgs += @("-p", "oxide-android-jni")

    Write-Host "Building liboxide_android.so (arm64-v8a)..."
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    # Bundle Android arm64 LWJGL 3.4.3 + SDL3 + MobileGLues native libraries
    $arm64LibsDir = Join-Path $JniLibsDir "arm64-v8a"
    New-Item -ItemType Directory -Force -Path $arm64LibsDir | Out-Null
    Add-Type -AssemblyName System.IO.Compression.FileSystem

    $lwjglMarker = Join-Path $arm64LibsDir "liblwjgl.so"
    if (-not (Test-Path $lwjglMarker)) {
        Write-Host "Downloading LWJGL 3.4.3 Android arm64-v8a natives..."
        $lwjglZip = Join-Path $env:TEMP "oxide-lwjgl-arm64.zip"
        Invoke-WebRequest -Uri "https://github.com/FlameLaunchers/FlameLauncher-SDL3/releases/download/lwjgl-v3.4.3-1/lwjgl-android-arm64-v8a.zip" -OutFile $lwjglZip
        $zip = [System.IO.Compression.ZipFile]::OpenRead($lwjglZip)
        foreach ($entry in $zip.Entries) {
            if ($entry.Name -like "*.so") {
                $dest = Join-Path $arm64LibsDir $entry.Name
                [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $dest, $true)
            }
        }
        $zip.Dispose()
        Remove-Item $lwjglZip -Force -ErrorAction SilentlyContinue
    }

    $sdlPath = Join-Path $arm64LibsDir "libSDL3.so"
    if (-not (Test-Path $sdlPath)) {
        Write-Host "Downloading SDL3 Android arm64-v8a..."
        Invoke-WebRequest -Uri "https://github.com/FlameLaunchers/FlameLauncher-SDL3/releases/download/sdl3-v3.4.16-3/libSDL3-android-arm64-v8a.so" -OutFile $sdlPath
    }

    $mgMarker = Join-Path $arm64LibsDir "libmobileglues.so"
    if (-not (Test-Path $mgMarker)) {
        Write-Host "Downloading MobileGLues 2.0.1.1 arm64-v8a..."
        $mgApk = Join-Path $env:TEMP "oxide-mobileglues.apk"
        Invoke-WebRequest -Uri "https://github.com/MobileGL-Dev/MobileGlues-release/releases/download/V2.0.1.1/MobileGlues_2.0.1.1.apk" -OutFile $mgApk
        $zip = [System.IO.Compression.ZipFile]::OpenRead($mgApk)
        foreach ($entry in $zip.Entries) {
            if ($entry.FullName -like "lib/arm64-v8a/*.so") {
                $dest = Join-Path $arm64LibsDir $entry.Name
                [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $dest, $true)
            }
        }
        $zip.Dispose()
        Remove-Item $mgApk -Force -ErrorAction SilentlyContinue
    }

    # Bundle OpenAL, FreeType, SPIRV-Cross, Shaderc, GL4ES, Zink & ANGLE (from ZalithLauncher GPL-3.0 arm64-v8a release)
    $openalMarker = Join-Path $arm64LibsDir "libopenal.so"
    $shadercMarker = Join-Path $arm64LibsDir "libshaderc.so"
    $zinkMarker = Join-Path $arm64LibsDir "libzink_dri.so"
    if (-not (Test-Path $openalMarker) -or -not (Test-Path $shadercMarker) -or -not (Test-Path $zinkMarker)) {
        $zalithApk = Join-Path $env:TEMP "zalith-2.9.3-arm64.apk"
        if (-not (Test-Path $zalithApk)) {
            Write-Host "Downloading ZalithLauncher 2.9.3 arm64-v8a native bundle..."
            & curl.exe -fsSL -o $zalithApk "https://github.com/ZalithLauncher/ZalithLauncher2/releases/download/2.9.3/ZalithLauncher-2.9.3-arm64-v8a.apk"
            if ($LASTEXITCODE -ne 0) { throw "Failed to download ZalithLauncher native bundle" }
        }
        $z = [System.IO.Compression.ZipFile]::OpenRead($zalithApk)
        $fromLib = @(
            "libopenal.so", "libspirv-cross-c-shared.so",
            "libgl4es_114.so", "libng_gl4es.so",
            "libEGL_angle.so", "libGLESv2_angle.so",
            "libEGL_mesa.so", "libzink_dri.so", "libglapi.so", "libOSMesa_2300d.so", "libVkLayer_khronos_timeline_semaphore.so"
        )
        $fromLwjgl = @("libfreetype.so", "libshaderc.so", "liblwjgl_tinyfd.so", "liblwjgl_nanovg.so", "liblwjgl_spng.so")
        foreach ($entry in $z.Entries) {
            if ($entry.FullName -like "lib/arm64-v8a/*.so" -and ($fromLib -contains $entry.Name)) {
                [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $arm64LibsDir $entry.Name), $true)
            } elseif ($entry.FullName -like "assets/app_runtime/lwjgl/3.4.1/natives/arm64-v8a/*.so" -and ($fromLwjgl -contains $entry.Name)) {
                [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $arm64LibsDir $entry.Name), $true)
            }
        }
        $z.Dispose()
    }
} finally {
    Pop-Location
}

Push-Location $AndroidDir
try {
    $gradleTask = if ($Release) { "assembleRelease" } else { "assembleDebug" }
    Write-Host "Running gradlew.bat $gradleTask..."
    & .\gradlew.bat $gradleTask
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}

$apkPath = if ($Release) {
    Join-Path $AndroidDir "app\build\outputs\apk\release\app-release.apk"
} else {
    Join-Path $AndroidDir "app\build\outputs\apk\debug\app-debug.apk"
}
Write-Host "Android APK built: $apkPath" -ForegroundColor Green
