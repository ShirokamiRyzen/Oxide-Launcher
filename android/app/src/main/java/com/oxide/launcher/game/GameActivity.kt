package com.oxide.launcher.game

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.util.TypedValue
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.RelativeLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.oxide.launcher.runtime.RuntimeBridge
import org.libsdl.app.SDLActivity
import java.io.File
import kotlin.math.roundToInt

class GameActivity : SDLActivity() {
    companion object {
        const val EXTRA_INSTANCE_NAME = "extra_instance_name"
        const val EXTRA_DATA_DIR = "extra_data_dir"
        const val EXTRA_JRE_HOME = "extra_jre_home"
        const val EXTRA_GAME_DIR = "extra_game_dir"
        const val EXTRA_NATIVES_DIR = "extra_natives_dir"
        const val EXTRA_RENDERER_ID = "extra_renderer_id"
        const val EXTRA_RENDERER_LIB = "extra_renderer_lib"
        const val EXTRA_MAIN_CLASS = "extra_main_class"
        const val EXTRA_JVM_ARGS = "extra_jvm_args"
        const val EXTRA_GAME_ARGS = "extra_game_args"
        const val EXTRA_MC_VERSION = "extra_mc_version"
        const val EXTRA_RENDER_SCALE = "extra_render_scale"
    }

    private val uiHandler = Handler(Looper.getMainLooper())
    private lateinit var logFile: File
    private val rehideBarsRunnable = Runnable { applyImmersiveMode() }

    private lateinit var touchControls: TouchControlsView
    private lateinit var overlayRoot: FrameLayout
    private lateinit var topBar: LinearLayout
    private lateinit var editBanner: LinearLayout
    private lateinit var loadingBadge: LinearLayout
    private lateinit var logOverlay: LinearLayout
    private lateinit var logScrollView: ScrollView
    private lateinit var logTextView: TextView
    private lateinit var logStatusView: TextView

    private var inGameMode = false
    private var showLogs = false
    private var controlsEnabled = true
    private var kbOpen = false
    private var gameLoaded = false
    private var crashedOrExited = false
    private var startedAtMs = 0L

    private val pollRunnable = object : Runnable {
        override fun run() {
            if (isFinishing || isDestroyed) return
            pollLogFile()
            uiHandler.postDelayed(this, 400)
        }
    }

    override fun getLibraries(): Array<String> = arrayOf(
        "c++_shared",
        "SDL3",
        "oxide_runtime",
    )

    override fun getMainSharedObject(): String =
        "${applicationInfo.nativeLibraryDir}/liboxide_runtime.so"

    override fun getMainFunction(): String = "SDL_main"

    override fun onCreate(savedInstanceState: Bundle?) {
        val dataDir = intent.getStringExtra(EXTRA_DATA_DIR) ?: "/storage/emulated/0/oxide-data"
        val jreHome = intent.getStringExtra(EXTRA_JRE_HOME).orEmpty()
        val gameDir = intent.getStringExtra(EXTRA_GAME_DIR).orEmpty()
        val nativesDir = intent.getStringExtra(EXTRA_NATIVES_DIR) ?: applicationInfo.nativeLibraryDir
        val rendererId = intent.getStringExtra(EXTRA_RENDERER_ID) ?: "mobileglues"
        val rendererLib = intent.getStringExtra(EXTRA_RENDERER_LIB) ?: "libmobileglues.so"
        val mainClass = intent.getStringExtra(EXTRA_MAIN_CLASS).orEmpty()
        val jvmArgs = intent.getStringArrayExtra(EXTRA_JVM_ARGS) ?: emptyArray()
        val gameArgs = intent.getStringArrayExtra(EXTRA_GAME_ARGS) ?: emptyArray()
        val mcVersion = intent.getStringExtra(EXTRA_MC_VERSION).orEmpty()
        val instanceName = intent.getStringExtra(EXTRA_INSTANCE_NAME) ?: "Oxide Game"
        val renderScale = intent.getFloatExtra(EXTRA_RENDER_SCALE, 0.65f).coerceIn(0.45f, 1.0f)

        if (gameDir.isNotBlank()) {
            applyMobileOptionsDefaultsOnce(File(gameDir))
        }

        logFile = File(dataDir, "logs/latest-android.log").apply {
            parentFile?.mkdirs()
            writeText("")
        }

        RuntimeBridge.nativeSetLaunchConfig(
            jreHome = jreHome,
            gameDir = gameDir,
            nativesDir = nativesDir,
            rendererId = rendererId,
            rendererLib = rendererLib,
            logFilePath = logFile.absolutePath,
            jvmArgs = jvmArgs,
            mainClass = mainClass,
            gameArgs = gameArgs,
        )

        super.onCreate(savedInstanceState)

        applyImmersiveMode()
        ViewCompat.setOnApplyWindowInsetsListener(window.decorView) { view, insets ->
            if (hasWindowFocus() && insets.isVisible(WindowInsetsCompat.Type.systemBars())) {
                uiHandler.removeCallbacks(rehideBarsRunnable)
                uiHandler.postDelayed(rehideBarsRunnable, 1800L)
            }
            ViewCompat.onApplyWindowInsets(view, insets)
        }

        mSurface?.layoutParams = RelativeLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.MATCH_PARENT,
        )

        val dm = resources.displayMetrics
        val rawW = maxOf(dm.widthPixels, dm.heightPixels)
        val rawH = minOf(dm.widthPixels, dm.heightPixels)
        val scaledW = if (renderScale < 0.99f) {
            (rawW * renderScale).roundToInt().coerceAtLeast(640)
        } else {
            rawW
        }
        val scaledH = if (renderScale < 0.99f) {
            (rawH * renderScale).roundToInt().coerceAtLeast(360)
        } else {
            rawH
        }
        if (renderScale < 0.99f) {
            mSurface?.holder?.setFixedSize(scaledW, scaledH)
        }

        SDLActivity.mRelativeMouseListener = SDLActivity.RelativeMouseListener { enabled ->
            inGameMode = enabled
            if (!enabled && ::touchControls.isInitialized) {
                touchControls.releaseAllInputs()
            }
            updateOverlayVisibility()
        }

        startedAtMs = System.currentTimeMillis()
        attachOverlayUi(instanceName, mcVersion)
        val guiScale = if (gameDir.isNotBlank()) readGuiScaleFromOptions(File(gameDir)) else 0
        touchControls.setFramebufferMetrics(scaledW, scaledH, guiScale)
        uiHandler.post(pollRunnable)
    }

    override fun onResume() {
        super.onResume()
        applyImmersiveMode()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            applyImmersiveMode()
            uiHandler.removeCallbacks(rehideBarsRunnable)
            uiHandler.postDelayed(rehideBarsRunnable, 250L)
        }
    }

    override fun onDestroy() {
        SDLActivity.mRelativeMouseListener = null
        uiHandler.removeCallbacks(rehideBarsRunnable)
        uiHandler.removeCallbacks(pollRunnable)
        super.onDestroy()
    }

    private fun applyImmersiveMode() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
    }

    private fun readGuiScaleFromOptions(gameDir: File): Int {
        val optionsFile = File(gameDir, "options.txt")
        if (!optionsFile.isFile) return 0
        return runCatching {
            optionsFile.readLines()
                .firstOrNull { it.startsWith("guiScale:") }
                ?.substringAfter(':')
                ?.trim()
                ?.toIntOrNull()
                ?: 0
        }.getOrDefault(0)
    }

    private fun applyMobileOptionsDefaultsOnce(gameDir: File) {
        val marker = File(gameDir, ".oxide_mobile_opt_v1")
        if (marker.exists()) return
        runCatching {
            gameDir.mkdirs()
            val optionsFile = File(gameDir, "options.txt")
            val overrides = linkedMapOf(
                "renderDistance" to "6",
                "simulationDistance" to "5",
                "graphicsPreset" to "\"fast\"",
                "cutoutLeaves" to "false",
                "textureFiltering" to "0",
                "mipmapLevels" to "0",
                "biomeBlendRadius" to "0",
                "renderClouds" to "\"fast\"",
                "entityShadows" to "false",
                "improvedFog" to "false",
                "enableVsync" to "false",
                "maxFps" to "120",
                "particles" to "1",
            )
            val lines = if (optionsFile.isFile) optionsFile.readLines().toMutableList() else mutableListOf()
            val seen = HashSet<String>()
            for (i in lines.indices) {
                val key = lines[i].substringBefore(':')
                val newVal = overrides[key]
                if (newVal != null) {
                    lines[i] = "$key:$newVal"
                    seen.add(key)
                }
            }
            for ((k, v) in overrides) {
                if (k !in seen) lines.add("$k:$v")
            }
            optionsFile.writeText(lines.joinToString("\n") + "\n")
            marker.writeText("1")
        }
    }

    private fun attachOverlayUi(instanceName: String, mcVersion: String) {
        val root = mLayout ?: return
        overlayRoot = FrameLayout(this).apply {
            isFocusable = false
            isFocusableInTouchMode = false
        }

        // 1. Native-like context-aware touch controls (auto-hidden in menus)
        touchControls = TouchControlsView(this)
        overlayRoot.addView(
            touchControls,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )

        // 2. On-demand / crash log overlay (added BEFORE topBar so topBar stays clickable)
        logOverlay = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            visibility = View.GONE
            isClickable = true
            isFocusable = false
            setBackgroundColor(Color.parseColor("#EB16191D"))
            setPadding(dp(16), dp(52), dp(16), dp(16))
        }
        val logHeader = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        logStatusView = TextView(this).apply {
            text = instanceName
            setTextColor(Color.parseColor("#D47744"))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            setTypeface(null, Typeface.BOLD)
        }
        logHeader.addView(
            logStatusView,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
        )
        logHeader.addView(
            makeTopPill("Close", widthDp = 64) {
                showLogs = false
                crashedOrExited = false
                updateOverlayVisibility()
            },
        )
        logOverlay.addView(logHeader)

        logTextView = TextView(this).apply {
            text = "Waiting for output..."
            setTextColor(Color.parseColor("#D8DEE9"))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
            typeface = Typeface.MONOSPACE
            setPadding(dp(10), dp(10), dp(10), dp(10))
        }
        logScrollView = ScrollView(this).apply {
            background = GradientDrawable().apply {
                setColor(Color.parseColor("#1D2127"))
                cornerRadius = dp(8).toFloat()
                setStroke(dp(1), Color.parseColor("#303742"))
            }
            addView(logTextView)
        }
        val scrollLp = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            0,
            1f,
        ).apply { topMargin = dp(8) }
        logOverlay.addView(logScrollView, scrollLp)

        overlayRoot.addView(
            logOverlay,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )

        // 3. Minimal centered loading badge while MC initializes
        loadingBadge = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(dp(20), dp(14), dp(20), dp(14))
            isFocusable = false
            background = GradientDrawable().apply {
                setColor(Color.parseColor("#CC1D2127"))
                cornerRadius = dp(10).toFloat()
                setStroke(dp(1), Color.parseColor("#303742"))
            }
        }
        loadingBadge.addView(
            TextView(this).apply {
                text = if (mcVersion.isNotBlank()) "Starting Minecraft $mcVersion..." else "Starting Minecraft..."
                setTextColor(Color.parseColor("#E6EAF0"))
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
                setTypeface(null, Typeface.BOLD)
            },
        )
        overlayRoot.addView(
            loadingBadge,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.CENTER,
            ),
        )

        // 4. Edit Mode Banner (shown only while dragging/resizing controls)
        editBanner = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            visibility = View.GONE
            elevation = dp(10).toFloat()
            setPadding(dp(12), dp(6), dp(12), dp(6))
            isFocusable = false
            background = GradientDrawable().apply {
                setColor(Color.parseColor("#E616191D"))
                cornerRadius = dp(10).toFloat()
                setStroke(dp(1), Color.parseColor("#D47744"))
            }
        }
        editBanner.addView(
            TextView(this).apply {
                text = "Drag buttons"
                setTextColor(Color.parseColor("#E6EAF0"))
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
                setTypeface(null, Typeface.BOLD)
                setPadding(0, 0, dp(8), 0)
            },
        )
        editBanner.addView(makeTopPill("S", widthDp = 34) { touchControls.setControlScale(0.82f) })
        editBanner.addView(spaceView(4))
        editBanner.addView(makeTopPill("M", widthDp = 34) { touchControls.setControlScale(1.0f) })
        editBanner.addView(spaceView(4))
        editBanner.addView(makeTopPill("L", widthDp = 34) { touchControls.setControlScale(1.22f) })
        editBanner.addView(spaceView(8))
        editBanner.addView(makeTopPill("Reset", widthDp = 54) {
            touchControls.resetLayout()
            resetTopBarPosition()
        })
        editBanner.addView(spaceView(6))
        editBanner.addView(makeTopPill("Done", widthDp = 54, accent = true) {
            touchControls.editMode = false
            updateOverlayVisibility()
        })
        overlayRoot.addView(
            editBanner,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.CENTER,
            ),
        )

        // 5. Movable top utility bar: ESC | F3 | Chat | Menu
        val layoutPrefs = getSharedPreferences("oxide_control_layout", Context.MODE_PRIVATE)
        var barDownRawX = 0f
        var barDownRawY = 0f
        var barStartX = 0f
        var barStartY = 0f

        topBar = object : LinearLayout(this) {
            override fun onInterceptTouchEvent(ev: MotionEvent): Boolean {
                return ::touchControls.isInitialized && touchControls.editMode
            }

            @SuppressLint("ClickableViewAccessibility")
            override fun onTouchEvent(event: MotionEvent): Boolean {
                if (!::touchControls.isInitialized || !touchControls.editMode) {
                    return super.onTouchEvent(event)
                }
                when (event.actionMasked) {
                    MotionEvent.ACTION_DOWN -> {
                        barDownRawX = event.rawX
                        barDownRawY = event.rawY
                        barStartX = x
                        barStartY = y
                        return true
                    }
                    MotionEvent.ACTION_MOVE -> {
                        val maxX = (overlayRoot.width - width).coerceAtLeast(0).toFloat()
                        val maxY = (overlayRoot.height - height).coerceAtLeast(0).toFloat()
                        x = (barStartX + (event.rawX - barDownRawX)).coerceIn(0f, maxX)
                        y = (barStartY + (event.rawY - barDownRawY)).coerceIn(0f, maxY)
                        return true
                    }
                    MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                        val w = overlayRoot.width.coerceAtLeast(1).toFloat()
                        val h = overlayRoot.height.coerceAtLeast(1).toFloat()
                        layoutPrefs.edit()
                            .putFloat("topbar_x_frac", (x / w).coerceIn(0f, 0.95f))
                            .putFloat("topbar_y_frac", (y / h).coerceIn(0f, 0.92f))
                            .apply()
                        return true
                    }
                }
                return true
            }
        }.apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            elevation = dp(8).toFloat()
            setPadding(dp(8), dp(6), dp(8), dp(6))
            isFocusable = false
            isFocusableInTouchMode = false
        }
        topBar.addView(makeKeyTapButton("ESC", KeyEvent.KEYCODE_ESCAPE, 46))
        topBar.addView(spaceView(5))
        topBar.addView(makeKeyTapButton("F3", KeyEvent.KEYCODE_F3, 38))
        topBar.addView(spaceView(5))
        topBar.addView(makeKeyTapButton("F5", KeyEvent.KEYCODE_F5, 38))
        topBar.addView(spaceView(5))
        topBar.addView(makeTopPill("Chat", widthDp = 46) {
            if (inGameMode) {
                tapSdlKey(KeyEvent.KEYCODE_T)
                uiHandler.postDelayed({ showSoftKeyboard() }, 80)
            } else {
                toggleSoftKeyboard()
            }
        })
        topBar.addView(spaceView(5))
        topBar.addView(makeTopPill("KB", widthDp = 38) { toggleSoftKeyboard() })
        topBar.addView(spaceView(5))
        val menuBtn = makeTopPill("Menu", widthDp = 50) {}
        menuBtn.setOnClickListener { anchor ->
            showGameMenu(anchor)
            mSurface?.requestFocus()
        }
        topBar.addView(menuBtn)

        overlayRoot.addView(
            topBar,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.TOP or Gravity.START,
            ),
        )
        overlayRoot.post { applyTopBarSavedPosition() }

        root.addView(
            overlayRoot,
            RelativeLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )
        updateOverlayVisibility()
    }

    private fun showGameMenu(anchor: View) {
        val popup = PopupMenu(this, anchor)
        popup.menu.add(0, 1, 0, if (controlsEnabled) "Hide Controls" else "Show Controls")
        popup.menu.add(0, 2, 1, "Edit Control Layout")
        popup.menu.add(0, 3, 2, "Toggle F3 Debug")
        popup.menu.add(0, 4, 3, if (kbOpen) "Hide Keyboard" else "Show Keyboard")
        popup.menu.add(0, 5, 4, if (showLogs) "Hide Logs" else "Show Logs")
        popup.menu.add(0, 6, 5, "Exit Game")
        popup.setOnMenuItemClickListener { item ->
            when (item.itemId) {
                1 -> {
                    controlsEnabled = !controlsEnabled
                    if (!controlsEnabled) touchControls.releaseAllInputs()
                    updateOverlayVisibility()
                }
                2 -> {
                    controlsEnabled = true
                    touchControls.editMode = true
                    updateOverlayVisibility()
                }
                3 -> tapSdlKey(KeyEvent.KEYCODE_F3)
                4 -> toggleSoftKeyboard()
                5 -> {
                    showLogs = !showLogs
                    if (!showLogs) crashedOrExited = false
                    updateOverlayVisibility()
                }
                6 -> exitGameProcess()
            }
            mSurface?.requestFocus()
            true
        }
        popup.show()
    }

    private fun makeTopPill(
        label: String,
        widthDp: Int = 46,
        accent: Boolean = false,
        onClick: () -> Unit,
    ): Button {
        return Button(this).apply {
            text = label
            isAllCaps = false
            isFocusable = false
            isFocusableInTouchMode = false
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
            setTypeface(null, Typeface.BOLD)
            setTextColor(Color.parseColor(if (accent) "#16191D" else "#E6EAF0"))
            val w = dp(widthDp)
            val h = dp(32)
            minWidth = w
            minimumWidth = w
            minHeight = h
            minimumHeight = h
            layoutParams = LinearLayout.LayoutParams(w, h)
            setPadding(dp(6), dp(2), dp(6), dp(2))
            background = GradientDrawable().apply {
                setColor(Color.parseColor(if (accent) "#D47744" else "#6614181E"))
                cornerRadius = dp(16).toFloat()
                setStroke(dp(1), Color.parseColor(if (accent) "#D47744" else "#4DE6EAF0"))
            }
            setOnClickListener {
                onClick()
                mSurface?.requestFocus()
            }
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun makeKeyTapButton(label: String, keyCode: Int, widthDp: Int): Button {
        return makeTopPill(label, widthDp = widthDp) {}.apply {
            setOnTouchListener { _, event ->
                when (event.actionMasked) {
                    MotionEvent.ACTION_DOWN -> {
                        SDLActivity.onNativeKeyDown(keyCode)
                        true
                    }
                    MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                        SDLActivity.onNativeKeyUp(keyCode)
                        mSurface?.requestFocus()
                        true
                    }
                    else -> false
                }
            }
        }
    }

    private fun tapSdlKey(keyCode: Int) {
        SDLActivity.onNativeKeyDown(keyCode)
        uiHandler.postDelayed({ SDLActivity.onNativeKeyUp(keyCode) }, 50)
    }

    private fun showSoftKeyboard() {
        kbOpen = true
        SDLActivity.showTextInput(0, 0, 0, 1, 1)
    }

    private fun hideSoftKeyboard() {
        kbOpen = false
        val imm = getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager
        val token = mTextEdit?.windowToken ?: mSurface?.windowToken ?: window.decorView.windowToken
        imm?.hideSoftInputFromWindow(token, 0)
        mSurface?.requestFocus()
    }

    private fun toggleSoftKeyboard() {
        if (kbOpen) hideSoftKeyboard() else showSoftKeyboard()
    }

    private fun spaceView(dpWidth: Int): View = View(this).apply {
        layoutParams = LinearLayout.LayoutParams(dp(dpWidth), 1)
    }

    private fun pollLogFile() {
        if (!logFile.isFile) return
        val lines = runCatching { logFile.readLines() }.getOrDefault(emptyList())
        if (lines.isNotEmpty()) {
            if (!gameLoaded && lines.any {
                    "Sound engine started" in it ||
                        "OpenAL initialized" in it ||
                        "Created: " in it
                }
            ) {
                gameLoaded = true
                updateOverlayVisibility()
            }
            if (!crashedOrExited && lines.any { "[OxideRuntime] JVM exited" in it }) {
                crashedOrExited = true
                showLogs = true
                logStatusView.text = "Minecraft exited unexpectedly — check log below"
                logStatusView.setTextColor(Color.parseColor("#EF4444"))
                updateOverlayVisibility()
            }
            if (showLogs || crashedOrExited) {
                logTextView.text = lines.takeLast(140).joinToString("\n")
                logScrollView.post { logScrollView.fullScroll(View.FOCUS_DOWN) }
            }
        }
        if (!gameLoaded && (System.currentTimeMillis() - startedAtMs) > 15_000L) {
            gameLoaded = true
            updateOverlayVisibility()
        }
    }

    private fun applyTopBarSavedPosition() {
        if (!::overlayRoot.isInitialized || !::topBar.isInitialized) return
        val w = overlayRoot.width
        val h = overlayRoot.height
        if (w <= 0 || h <= 0) return
        val prefs = getSharedPreferences("oxide_control_layout", Context.MODE_PRIVATE)
        val xFrac = prefs.getFloat("topbar_x_frac", 0.72f)
        val yFrac = prefs.getFloat("topbar_y_frac", 0.02f)
        val maxX = (w - topBar.width).coerceAtLeast(0).toFloat()
        val maxY = (h - topBar.height).coerceAtLeast(0).toFloat()
        topBar.x = (xFrac * w).coerceIn(0f, maxX)
        topBar.y = (yFrac * h).coerceIn(0f, maxY)
    }

    private fun resetTopBarPosition() {
        getSharedPreferences("oxide_control_layout", Context.MODE_PRIVATE)
            .edit()
            .remove("topbar_x_frac")
            .remove("topbar_y_frac")
            .apply()
        applyTopBarSavedPosition()
    }

    private fun updateOverlayVisibility() {
        val logVisible = showLogs || crashedOrExited
        val editing = ::touchControls.isInitialized && touchControls.editMode
        loadingBadge.visibility = if (!gameLoaded && !logVisible) View.VISIBLE else View.GONE
        logOverlay.visibility = if (logVisible) View.VISIBLE else View.GONE
        editBanner.visibility = if (editing && !logVisible) View.VISIBLE else View.GONE
        topBar.visibility = if (logVisible) View.GONE else View.VISIBLE
        topBar.background = if (editing) {
            GradientDrawable().apply {
                setColor(Color.parseColor("#8816191D"))
                cornerRadius = dp(12).toFloat()
                setStroke(dp(1), Color.parseColor("#D47744"))
            }
        } else {
            null
        }
        if (::touchControls.isInitialized) {
            val showPad = !logVisible && (editing || (controlsEnabled && inGameMode))
            touchControls.visibility = if (showPad) View.VISIBLE else View.GONE
        }
    }

    private fun exitGameProcess() {
        finish()
        Process.killProcess(Process.myPid())
    }

    private fun dp(v: Int): Int =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v.toFloat(), resources.displayMetrics).toInt()
}
