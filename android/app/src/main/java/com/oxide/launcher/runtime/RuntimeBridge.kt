package com.oxide.launcher.runtime

import android.view.Surface

object RuntimeBridge {
    init {
        runCatching { System.loadLibrary("c++_shared") }
        runCatching { System.loadLibrary("SDL3") }
        System.loadLibrary("oxide_runtime")
    }

    external fun nativeSetSurface(surface: Surface)
    external fun nativeClearSurface()
    external fun nativeSendKeyEvent(key: Int, scancode: Int, action: Int, mods: Int)
    external fun nativeSendMouseButton(button: Int, action: Int)
    external fun nativeSendCursorPos(x: Double, y: Double)
    external fun nativeSendScroll(dx: Double, dy: Double)
    external fun nativeGetQueuedInputCount(): Int
    external fun nativeSetLaunchConfig(
        jreHome: String,
        gameDir: String,
        nativesDir: String,
        rendererId: String,
        rendererLib: String,
        logFilePath: String,
        jvmArgs: Array<String>,
        mainClass: String,
        gameArgs: Array<String>,
    )
}
