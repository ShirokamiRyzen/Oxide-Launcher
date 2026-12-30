package com.oxide.launcher.game

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import android.util.TypedValue
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import org.libsdl.app.SDLActivity
import kotlin.math.hypot
import kotlin.math.roundToInt

/**
 * Native-like translucent Bedrock touch controls with:
 * - Context-aware dynamic states (Walk/Sprint, Sneak/Descend, Jump/Fly)
 * - Multi-touch passthrough on empty areas for camera drag look
 * - Custom drag-and-drop positioning & S/M/L sizing persisted to SharedPreferences
 */
class TouchControlsView(context: Context) : View(context) {
    companion object {
        private const val PREFS = "oxide_control_layout"
        private const val KEY_SCALE = "control_scale"
        private const val ID_DPAD = "dpad"
        private const val ID_JUMP = "jump"
        private const val ID_ATK = "atk"
        private const val ID_USE = "use"
        private const val ID_INV = "inv"
        private const val ID_DROP = "drop"
    }

    private data class WidgetSpec(
        val id: String,
        val defaultXFrac: Float,
        val defaultYFrac: Float,
        val baseRadiusDp: Float,
        var xFrac: Float = defaultXFrac,
        var yFrac: Float = defaultYFrac,
    )

    private val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    private val widgets = listOf(
        WidgetSpec(ID_DPAD, 0.14f, 0.72f, 76f),
        WidgetSpec(ID_JUMP, 0.89f, 0.79f, 30f),
        WidgetSpec(ID_ATK, 0.80f, 0.62f, 28f),
        WidgetSpec(ID_USE, 0.90f, 0.56f, 28f),
        WidgetSpec(ID_INV, 0.77f, 0.82f, 23f),
        WidgetSpec(ID_DROP, 0.70f, 0.67f, 21f),
    )

    private var fbWidth = 1560
    private var fbHeight = 702
    private var configuredGuiScale = 0

    var editMode: Boolean = false
        set(value) {
            field = value
            if (value) releaseAllInputs()
            invalidate()
        }

    var controlScale: Float = prefs.getFloat(KEY_SCALE, 1.0f).coerceIn(0.75f, 1.35f)
        private set

    // Active pointer tracking (supports simultaneous D-Pad + camera drag + action buttons)
    private val uiHandler = Handler(Looper.getMainLooper())
    private val pointerToWidget = HashMap<Int, String>()
    private var dpadPointerId = -1
    private var camPointerId = -1
    private var lastCamX = 0f
    private var lastCamY = 0f
    private var downCamX = 0f
    private var downCamY = 0f
    private var camDownTimeMs = 0L
    private var camDragged = false
    private var camHoldMining = false
    private var hotbarPointerId = -1
    private var hotbarSlot = -1
    private var hotbarStackDropped = false
    private var dropStackDropped = false
    private val cameraSensitivity = 1.6f
    private var dragWidgetId: String? = null
    private var dragPointerId = -1
    private var dragOffsetX = 0f
    private var dragOffsetY = 0f

    // Dynamic gameplay states
    private var moveW = false
    private var moveA = false
    private var moveS = false
    private var moveD = false
    private var isSprinting = false
    private var isSneaking = false
    private var isFlying = false
    private var jumpHeld = false
    private var atkHeld = false
    private var useHeld = false
    private var invHeld = false
    private var dropHeld = false

    private var lastUpTapMs = 0L
    private var lastJumpTapMs = 0L

    private val camHoldRunnable = Runnable {
        if (camPointerId != -1 && !camDragged && !camHoldMining) {
            camHoldMining = true
            atkHeld = true
            SDLActivity.onNativeMouse(currentMouseMask(), MotionEvent.ACTION_DOWN, 0f, 0f, true)
            invalidate()
        }
    }

    private val hotbarHoldRunnable = Runnable {
        if (hotbarPointerId != -1 && hotbarSlot in 0..8 && !hotbarStackDropped) {
            hotbarStackDropped = true
            selectHotbarSlot(hotbarSlot)
            uiHandler.postDelayed({ dropStack() }, 25)
        }
    }

    private val dropHoldRunnable = Runnable {
        if (dropHeld && !dropStackDropped) {
            dropStackDropped = true
            dropStack()
            invalidate()
        }
    }

    // Paints
    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }
    private val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = dp(1.5f)
    }
    private val iconPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = dp(2.2f)
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val editDashPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = dp(2f)
        color = Color.parseColor("#D47744")
        pathEffect = DashPathEffect(floatArrayOf(dp(6f), dp(4f)), 0f)
    }
    private val badgeTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = sp(9f)
        textAlign = Paint.Align.CENTER
        isFakeBoldText = true
    }
    private val tmpPath = Path()
    private val tmpRect = RectF()

    init {
        isFocusable = false
        isFocusableInTouchMode = false
        loadLayout()
    }

    fun setControlScale(scale: Float) {
        controlScale = scale.coerceIn(0.75f, 1.35f)
        prefs.edit().putFloat(KEY_SCALE, controlScale).apply()
        invalidate()
    }

    fun resetLayout() {
        val editor = prefs.edit()
        for (w in widgets) {
            w.xFrac = w.defaultXFrac
            w.yFrac = w.defaultYFrac
            editor.remove("x_${w.id}").remove("y_${w.id}")
        }
        controlScale = 1.0f
        editor.putFloat(KEY_SCALE, 1.0f).apply()
        invalidate()
    }

    private fun loadLayout() {
        for (w in widgets) {
            w.xFrac = prefs.getFloat("x_${w.id}", w.defaultXFrac).coerceIn(0.05f, 0.95f)
            w.yFrac = prefs.getFloat("y_${w.id}", w.defaultYFrac).coerceIn(0.10f, 0.94f)
        }
    }

    private fun saveWidgetPos(w: WidgetSpec) {
        prefs.edit()
            .putFloat("x_${w.id}", w.xFrac)
            .putFloat("y_${w.id}", w.yFrac)
            .apply()
    }

    private fun centerX(w: WidgetSpec): Float = w.xFrac * width.coerceAtLeast(1)
    private fun centerY(w: WidgetSpec): Float = w.yFrac * height.coerceAtLeast(1)
    private fun radiusPx(w: WidgetSpec): Float = dp(w.baseRadiusDp) * controlScale

    private fun currentMouseMask(): Int =
        (if (atkHeld) MotionEvent.BUTTON_PRIMARY else 0) or
            (if (useHeld) MotionEvent.BUTTON_SECONDARY else 0)

    fun releaseAllInputs() {
        uiHandler.removeCallbacks(camHoldRunnable)
        uiHandler.removeCallbacks(hotbarHoldRunnable)
        uiHandler.removeCallbacks(dropHoldRunnable)
        setMoveKeys(w = false, a = false, s = false, d = false, sprint = false)
        if (isSneaking) {
            isSneaking = false
            SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_SHIFT_LEFT)
        }
        if (jumpHeld) {
            jumpHeld = false
            SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_SPACE)
        }
        if (atkHeld || camHoldMining) {
            atkHeld = false
            camHoldMining = false
            SDLActivity.onNativeMouse(currentMouseMask(), MotionEvent.ACTION_UP, 0f, 0f, true)
        }
        if (useHeld) {
            useHeld = false
            SDLActivity.onNativeMouse(currentMouseMask(), MotionEvent.ACTION_UP, 0f, 0f, true)
        }
        if (invHeld) {
            invHeld = false
            SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_E)
        }
        dropHeld = false
        dropStackDropped = false
        pointerToWidget.clear()
        dpadPointerId = -1
        camPointerId = -1
        camDragged = false
        hotbarPointerId = -1
        hotbarSlot = -1
        hotbarStackDropped = false
        invalidate()
    }

    private fun tapKey(keyCode: Int) {
        SDLActivity.onNativeKeyDown(keyCode)
        uiHandler.postDelayed({ SDLActivity.onNativeKeyUp(keyCode) }, 40)
    }

    private fun selectHotbarSlot(slot: Int) {
        if (slot in 0..8) {
            tapKey(KeyEvent.KEYCODE_1 + slot)
        }
    }

    private fun dropStack() {
        SDLActivity.onNativeKeyDown(KeyEvent.KEYCODE_CTRL_LEFT)
        SDLActivity.onNativeKeyDown(KeyEvent.KEYCODE_Q)
        uiHandler.postDelayed({
            SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_Q)
            SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_CTRL_LEFT)
        }, 45)
    }

    fun setFramebufferMetrics(fbW: Int, fbH: Int, guiScale: Int) {
        fbWidth = fbW.coerceAtLeast(320)
        fbHeight = fbH.coerceAtLeast(240)
        configuredGuiScale = guiScale.coerceAtLeast(0)
        invalidate()
    }

    private fun computeMcGuiScale(): Int {
        var i = 1
        while (i != configuredGuiScale &&
            i < fbWidth &&
            i < fbHeight &&
            fbWidth / (i + 1) >= 320 &&
            fbHeight / (i + 1) >= 240
        ) {
            i++
        }
        return i
    }

    private fun hotbarRect(): RectF {
        val scale = computeMcGuiScale()
        val hbWidth = width * ((182f * scale) / fbWidth.toFloat()).coerceIn(0.15f, 0.90f)
        val hbHeight = height * ((22f * scale) / fbHeight.toFloat()).coerceIn(0.05f, 0.20f)
        val left = (width - hbWidth) * 0.5f
        val top = (height - hbHeight - dp(6f)).coerceAtLeast(0f)
        return RectF(left, top, left + hbWidth, height.toFloat())
    }

    private fun hitTestHotbarSlot(x: Float, y: Float): Int {
        if (width <= 0 || height <= 0) return -1
        val rect = hotbarRect()
        if (x < rect.left || x > rect.right || y < rect.top) return -1
        val slot = (((x - rect.left) / rect.width()) * 9f).toInt()
        return slot.coerceIn(0, 8)
    }

    private fun setMoveKeys(w: Boolean, a: Boolean, s: Boolean, d: Boolean, sprint: Boolean) {
        if (w != moveW) {
            moveW = w
            if (w) SDLActivity.onNativeKeyDown(KeyEvent.KEYCODE_W) else SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_W)
        }
        if (a != moveA) {
            moveA = a
            if (a) SDLActivity.onNativeKeyDown(KeyEvent.KEYCODE_A) else SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_A)
        }
        if (s != moveS) {
            moveS = s
            if (s) SDLActivity.onNativeKeyDown(KeyEvent.KEYCODE_S) else SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_S)
        }
        if (d != moveD) {
            moveD = d
            if (d) SDLActivity.onNativeKeyDown(KeyEvent.KEYCODE_D) else SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_D)
        }
        if (sprint != isSprinting) {
            isSprinting = sprint
            if (sprint) SDLActivity.onNativeKeyDown(KeyEvent.KEYCODE_CTRL_LEFT) else SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_CTRL_LEFT)
        }
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        if (width <= 0 || height <= 0) return

        for (w in widgets) {
            val cx = centerX(w)
            val cy = centerY(w)
            val r = radiusPx(w)
            when (w.id) {
                ID_DPAD -> drawDpad(canvas, cx, cy, r)
                ID_JUMP -> drawCircleButton(canvas, cx, cy, r, active = jumpHeld || isFlying, accent = isFlying) {
                    drawJumpIcon(canvas, cx, cy, r * 0.45f, isFlying)
                }
                ID_ATK -> drawCircleButton(canvas, cx, cy, r, active = atkHeld, accent = atkHeld) {
                    drawAttackIcon(canvas, cx, cy, r * 0.44f)
                }
                ID_USE -> drawCircleButton(canvas, cx, cy, r, active = useHeld, accent = false) {
                    drawUseIcon(canvas, cx, cy, r * 0.44f)
                }
                ID_INV -> drawCircleButton(canvas, cx, cy, r, active = invHeld, accent = false) {
                    drawInvIcon(canvas, cx, cy, r * 0.42f)
                }
                ID_DROP -> drawCircleButton(canvas, cx, cy, r, active = dropHeld, accent = dropStackDropped) {
                    drawDropIcon(canvas, cx, cy, r * 0.44f)
                }
            }
            if (editMode) {
                canvas.drawCircle(cx, cy, r + dp(4f), editDashPaint)
            }
        }
        if (editMode) {
            canvas.drawRect(hotbarRect(), editDashPaint)
        }
    }

    private fun drawCircleButton(
        canvas: Canvas,
        cx: Float,
        cy: Float,
        r: Float,
        active: Boolean,
        accent: Boolean,
        drawIcon: () -> Unit,
    ) {
        val drawR = if (active && !editMode) r * 0.93f else r
        fillPaint.color = when {
            active && accent -> Color.parseColor("#66D47744")
            active -> Color.parseColor("#554EC8B8")
            else -> Color.parseColor("#5214181E")
        }
        borderPaint.color = when {
            active && accent -> Color.parseColor("#D47744")
            active -> Color.parseColor("#4EC8B8")
            else -> Color.parseColor("#4DE6EAF0")
        }
        iconPaint.color = when {
            active && accent -> Color.parseColor("#F5B895")
            active -> Color.parseColor("#4EC8B8")
            else -> Color.parseColor("#E6EAF0")
        }
        canvas.drawCircle(cx, cy, drawR, fillPaint)
        canvas.drawCircle(cx, cy, drawR, borderPaint)
        drawIcon()
    }

    private fun drawDpad(canvas: Canvas, cx: Float, cy: Float, r: Float) {
        val padSize = r * 0.44f
        val offset = r * 0.62f

        // Up (W / Sprint double-chevron)
        drawDpadCell(canvas, cx, cy - offset, padSize, moveW, accent = isSprinting) {
            drawChevronUp(canvas, cx, cy - offset, padSize * 0.36f, double = isSprinting)
        }
        // Down (S)
        drawDpadCell(canvas, cx, cy + offset, padSize, moveS, accent = false) {
            drawChevronDown(canvas, cx, cy + offset, padSize * 0.36f)
        }
        // Left (A)
        drawDpadCell(canvas, cx - offset, cy, padSize, moveA, accent = false) {
            drawChevronLeft(canvas, cx - offset, cy, padSize * 0.36f)
        }
        // Right (D)
        drawDpadCell(canvas, cx + offset, cy, padSize, moveD, accent = false) {
            drawChevronRight(canvas, cx + offset, cy, padSize * 0.36f)
        }

        // Center Sneak / Descend circle
        val centerR = r * 0.27f
        drawCircleButton(canvas, cx, cy, centerR, active = isSneaking, accent = false) {
            if (isFlying) {
                drawChevronDown(canvas, cx, cy, centerR * 0.46f)
            } else {
                // Crouch / Sneak diamond icon
                tmpPath.reset()
                val s = centerR * 0.42f
                tmpPath.moveTo(cx, cy - s)
                tmpPath.lineTo(cx + s, cy)
                tmpPath.lineTo(cx, cy + s)
                tmpPath.lineTo(cx - s, cy)
                tmpPath.close()
                canvas.drawPath(tmpPath, iconPaint)
            }
        }
    }

    private fun drawDpadCell(
        canvas: Canvas,
        cx: Float,
        cy: Float,
        half: Float,
        active: Boolean,
        accent: Boolean,
        drawIcon: () -> Unit,
    ) {
        val h = if (active && !editMode) half * 0.92f else half
        tmpRect.set(cx - h, cy - h, cx + h, cy + h)
        fillPaint.color = when {
            active && accent -> Color.parseColor("#66D47744")
            active -> Color.parseColor("#554EC8B8")
            else -> Color.parseColor("#4D14181E")
        }
        borderPaint.color = when {
            active && accent -> Color.parseColor("#D47744")
            active -> Color.parseColor("#4EC8B8")
            else -> Color.parseColor("#45E6EAF0")
        }
        iconPaint.color = when {
            active && accent -> Color.parseColor("#F5B895")
            active -> Color.parseColor("#4EC8B8")
            else -> Color.parseColor("#E6EAF0")
        }
        val corner = dp(9f)
        canvas.drawRoundRect(tmpRect, corner, corner, fillPaint)
        canvas.drawRoundRect(tmpRect, corner, corner, borderPaint)
        drawIcon()
    }

    private fun drawChevronUp(canvas: Canvas, cx: Float, cy: Float, s: Float, double: Boolean) {
        tmpPath.reset()
        if (double) {
            tmpPath.moveTo(cx - s, cy + s * 0.1f)
            tmpPath.lineTo(cx, cy - s * 0.75f)
            tmpPath.lineTo(cx + s, cy + s * 0.1f)
            tmpPath.moveTo(cx - s, cy + s * 0.85f)
            tmpPath.lineTo(cx, cy)
            tmpPath.lineTo(cx + s, cy + s * 0.85f)
        } else {
            tmpPath.moveTo(cx - s, cy + s * 0.45f)
            tmpPath.lineTo(cx, cy - s * 0.55f)
            tmpPath.lineTo(cx + s, cy + s * 0.45f)
        }
        canvas.drawPath(tmpPath, iconPaint)
    }

    private fun drawChevronDown(canvas: Canvas, cx: Float, cy: Float, s: Float) {
        tmpPath.reset()
        tmpPath.moveTo(cx - s, cy - s * 0.45f)
        tmpPath.lineTo(cx, cy + s * 0.55f)
        tmpPath.lineTo(cx + s, cy - s * 0.45f)
        canvas.drawPath(tmpPath, iconPaint)
    }

    private fun drawChevronLeft(canvas: Canvas, cx: Float, cy: Float, s: Float) {
        tmpPath.reset()
        tmpPath.moveTo(cx + s * 0.45f, cy - s)
        tmpPath.lineTo(cx - s * 0.55f, cy)
        tmpPath.lineTo(cx + s * 0.45f, cy + s)
        canvas.drawPath(tmpPath, iconPaint)
    }

    private fun drawChevronRight(canvas: Canvas, cx: Float, cy: Float, s: Float) {
        tmpPath.reset()
        tmpPath.moveTo(cx - s * 0.45f, cy - s)
        tmpPath.lineTo(cx + s * 0.55f, cy)
        tmpPath.lineTo(cx - s * 0.45f, cy + s)
        canvas.drawPath(tmpPath, iconPaint)
    }

    private fun drawJumpIcon(canvas: Canvas, cx: Float, cy: Float, s: Float, flying: Boolean) {
        drawChevronUp(canvas, cx, cy, s, double = flying)
        if (flying) {
            badgeTextPaint.color = Color.parseColor("#F5B895")
            canvas.drawText("FLY", cx, cy + s * 1.45f, badgeTextPaint)
        }
    }

    private fun drawAttackIcon(canvas: Canvas, cx: Float, cy: Float, s: Float) {
        // Stylized sword diagonal
        canvas.drawLine(cx - s * 0.7f, cy + s * 0.7f, cx + s * 0.7f, cy - s * 0.7f, iconPaint)
        canvas.drawLine(cx - s * 0.55f, cy + s * 0.05f, cx - s * 0.05f, cy + s * 0.55f, iconPaint)
    }

    private fun drawUseIcon(canvas: Canvas, cx: Float, cy: Float, s: Float) {
        // Isometric cube / interact block icon
        tmpPath.reset()
        tmpPath.moveTo(cx, cy - s * 0.8f)
        tmpPath.lineTo(cx + s * 0.75f, cy - s * 0.35f)
        tmpPath.lineTo(cx + s * 0.75f, cy + s * 0.45f)
        tmpPath.lineTo(cx, cy + s * 0.85f)
        tmpPath.lineTo(cx - s * 0.75f, cy + s * 0.45f)
        tmpPath.lineTo(cx - s * 0.75f, cy - s * 0.35f)
        tmpPath.close()
        tmpPath.moveTo(cx - s * 0.75f, cy - s * 0.35f)
        tmpPath.lineTo(cx, cy + s * 0.05f)
        tmpPath.lineTo(cx + s * 0.75f, cy - s * 0.35f)
        tmpPath.moveTo(cx, cy + s * 0.05f)
        tmpPath.lineTo(cx, cy + s * 0.85f)
        canvas.drawPath(tmpPath, iconPaint)
    }

    private fun drawInvIcon(canvas: Canvas, cx: Float, cy: Float, s: Float) {
        // 3x3 inventory dots
        val dotR = dp(1.9f)
        fillPaint.color = iconPaint.color
        for (row in -1..1) {
            for (col in -1..1) {
                canvas.drawCircle(cx + col * s * 0.65f, cy + row * s * 0.65f, dotR, fillPaint)
            }
        }
    }

    private fun drawDropIcon(canvas: Canvas, cx: Float, cy: Float, s: Float) {
        // Downward arrow into tray (drop 1 on tap, stack on hold)
        canvas.drawLine(cx, cy - s * 0.75f, cx, cy + s * 0.25f, iconPaint)
        tmpPath.reset()
        tmpPath.moveTo(cx - s * 0.42f, cy - s * 0.12f)
        tmpPath.lineTo(cx, cy + s * 0.30f)
        tmpPath.lineTo(cx + s * 0.42f, cy - s * 0.12f)
        tmpPath.moveTo(cx - s * 0.72f, cy + s * 0.45f)
        tmpPath.lineTo(cx - s * 0.72f, cy + s * 0.75f)
        tmpPath.lineTo(cx + s * 0.72f, cy + s * 0.75f)
        tmpPath.lineTo(cx + s * 0.72f, cy + s * 0.45f)
        canvas.drawPath(tmpPath, iconPaint)
    }

    private fun hitTestWidget(x: Float, y: Float): WidgetSpec? {
        for (w in widgets.asReversed()) {
            val r = radiusPx(w) * if (w.id == ID_DPAD) 1.15f else 1.1f
            if (hypot((x - centerX(w)).toDouble(), (y - centerY(w)).toDouble()) <= r) {
                return w
            }
        }
        return null
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (editMode) {
            return handleEditTouch(event)
        }
        val action = event.actionMasked
        val idx = event.actionIndex
        val pid = event.getPointerId(idx)

        when (action) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val x = event.getX(idx)
                val y = event.getY(idx)
                val hit = hitTestWidget(x, y)
                if (hit == null) {
                    val slot = hitTestHotbarSlot(x, y)
                    if (slot != -1 && hotbarPointerId == -1) {
                        hotbarPointerId = pid
                        hotbarSlot = slot
                        hotbarStackDropped = false
                        uiHandler.removeCallbacks(hotbarHoldRunnable)
                        uiHandler.postDelayed(hotbarHoldRunnable, 380L)
                        return true
                    }
                    if (camPointerId == -1) {
                        camPointerId = pid
                        lastCamX = x
                        lastCamY = y
                        downCamX = x
                        downCamY = y
                        camDownTimeMs = System.currentTimeMillis()
                        camDragged = false
                        camHoldMining = false
                        uiHandler.removeCallbacks(camHoldRunnable)
                        uiHandler.postDelayed(camHoldRunnable, 260L)
                        return true
                    }
                    return pointerToWidget.isNotEmpty() || hotbarPointerId != -1
                }
                pointerToWidget[pid] = hit.id
                when (hit.id) {
                    ID_DPAD -> {
                        dpadPointerId = pid
                        handleDpadTouch(x, y, isInitialDown = true)
                    }
                    ID_JUMP -> {
                        val now = System.currentTimeMillis()
                        if (now - lastJumpTapMs < 280L) {
                            isFlying = !isFlying
                            lastJumpTapMs = 0L
                        } else {
                            lastJumpTapMs = now
                        }
                        jumpHeld = true
                        SDLActivity.onNativeKeyDown(KeyEvent.KEYCODE_SPACE)
                    }
                    ID_ATK -> {
                        atkHeld = true
                        SDLActivity.onNativeMouse(
                            currentMouseMask(),
                            MotionEvent.ACTION_DOWN,
                            0f,
                            0f,
                            true,
                        )
                    }
                    ID_USE -> {
                        useHeld = true
                        SDLActivity.onNativeMouse(
                            currentMouseMask(),
                            MotionEvent.ACTION_DOWN,
                            0f,
                            0f,
                            true,
                        )
                    }
                    ID_INV -> {
                        invHeld = true
                        SDLActivity.onNativeKeyDown(KeyEvent.KEYCODE_E)
                    }
                    ID_DROP -> {
                        dropHeld = true
                        dropStackDropped = false
                        uiHandler.removeCallbacks(dropHoldRunnable)
                        uiHandler.postDelayed(dropHoldRunnable, 380L)
                    }
                }
                invalidate()
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                var dpadUpdated = false
                if (dpadPointerId != -1) {
                    val pIdx = event.findPointerIndex(dpadPointerId)
                    if (pIdx >= 0) {
                        handleDpadTouch(event.getX(pIdx), event.getY(pIdx), isInitialDown = false)
                        dpadUpdated = true
                    }
                }
                if (camPointerId != -1) {
                    val cIdx = event.findPointerIndex(camPointerId)
                    if (cIdx >= 0) {
                        val curX = event.getX(cIdx)
                        val curY = event.getY(cIdx)
                        if (!camDragged) {
                            val totalDist = hypot((curX - downCamX).toDouble(), (curY - downCamY).toDouble()).toFloat()
                            if (totalDist > dp(10f)) {
                                camDragged = true
                                uiHandler.removeCallbacks(camHoldRunnable)
                            }
                        }
                        val dx = curX - lastCamX
                        val dy = curY - lastCamY
                        lastCamX = curX
                        lastCamY = curY
                        if (kotlin.math.abs(dx) > 0.01f || kotlin.math.abs(dy) > 0.01f) {
                            SDLActivity.onNativeMouse(
                                currentMouseMask(),
                                MotionEvent.ACTION_MOVE,
                                dx * cameraSensitivity,
                                dy * cameraSensitivity,
                                true,
                            )
                        }
                    }
                }
                if (dpadUpdated) invalidate()
                return dpadUpdated || camPointerId != -1 || hotbarPointerId != -1 || pointerToWidget.isNotEmpty()
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                if (pid == hotbarPointerId) {
                    uiHandler.removeCallbacks(hotbarHoldRunnable)
                    if (!hotbarStackDropped && hotbarSlot in 0..8) {
                        selectHotbarSlot(hotbarSlot)
                    }
                    hotbarPointerId = -1
                    hotbarSlot = -1
                    hotbarStackDropped = false
                    return true
                }
                if (pid == camPointerId) {
                    uiHandler.removeCallbacks(camHoldRunnable)
                    val elapsed = System.currentTimeMillis() - camDownTimeMs
                    if (camHoldMining) {
                        camHoldMining = false
                        atkHeld = false
                        SDLActivity.onNativeMouse(
                            currentMouseMask(),
                            MotionEvent.ACTION_UP,
                            0f,
                            0f,
                            true,
                        )
                        invalidate()
                    } else if (!camDragged && elapsed < 260L) {
                        // Quick tap on empty screen -> punch / attack
                        val mask = currentMouseMask() or MotionEvent.BUTTON_PRIMARY
                        SDLActivity.onNativeMouse(mask, MotionEvent.ACTION_DOWN, 0f, 0f, true)
                        uiHandler.postDelayed({
                            SDLActivity.onNativeMouse(currentMouseMask(), MotionEvent.ACTION_UP, 0f, 0f, true)
                        }, 45)
                    }
                    camPointerId = -1
                    camDragged = false
                    return true
                }
                val widgetId = pointerToWidget.remove(pid) ?: return false
                when (widgetId) {
                    ID_DPAD -> {
                        if (pid == dpadPointerId) {
                            dpadPointerId = -1
                            setMoveKeys(w = false, a = false, s = false, d = false, sprint = false)
                            if (isFlying && isSneaking) {
                                isSneaking = false
                                SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_SHIFT_LEFT)
                            }
                        }
                    }
                    ID_JUMP -> {
                        jumpHeld = false
                        SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_SPACE)
                    }
                    ID_ATK -> {
                        atkHeld = false
                        SDLActivity.onNativeMouse(
                            currentMouseMask(),
                            MotionEvent.ACTION_UP,
                            0f,
                            0f,
                            true,
                        )
                    }
                    ID_USE -> {
                        useHeld = false
                        SDLActivity.onNativeMouse(
                            currentMouseMask(),
                            MotionEvent.ACTION_UP,
                            0f,
                            0f,
                            true,
                        )
                    }
                    ID_INV -> {
                        invHeld = false
                        SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_E)
                    }
                    ID_DROP -> {
                        uiHandler.removeCallbacks(dropHoldRunnable)
                        if (!dropStackDropped) {
                            tapKey(KeyEvent.KEYCODE_Q)
                        }
                        dropHeld = false
                        dropStackDropped = false
                    }
                }
                invalidate()
                return true
            }
            MotionEvent.ACTION_CANCEL -> {
                releaseAllInputs()
                return true
            }
        }
        return false
    }

    private fun handleDpadTouch(x: Float, y: Float, isInitialDown: Boolean) {
        val dpad = widgets.first { it.id == ID_DPAD }
        val cx = centerX(dpad)
        val cy = centerY(dpad)
        val r = radiusPx(dpad)
        val dx = x - cx
        val dy = y - cy
        val dist = hypot(dx.toDouble(), dy.toDouble()).toFloat()

        // Center sneak/descend zone
        if (dist <= r * 0.30f) {
            setMoveKeys(w = false, a = false, s = false, d = false, sprint = false)
            if (isInitialDown) {
                if (isFlying) {
                    if (!isSneaking) {
                        isSneaking = true
                        SDLActivity.onNativeKeyDown(KeyEvent.KEYCODE_SHIFT_LEFT)
                    }
                } else {
                    isSneaking = !isSneaking
                    if (isSneaking) {
                        SDLActivity.onNativeKeyDown(KeyEvent.KEYCODE_SHIFT_LEFT)
                    } else {
                        SDLActivity.onNativeKeyUp(KeyEvent.KEYCODE_SHIFT_LEFT)
                    }
                }
            }
            return
        }

        val threshold = r * 0.25f
        val up = dy < -threshold
        val down = dy > threshold
        val left = dx < -threshold
        val right = dx > threshold

        var sprint = isSprinting
        if (up) {
            if (isInitialDown) {
                val now = System.currentTimeMillis()
                sprint = (now - lastUpTapMs) < 280L
                lastUpTapMs = if (sprint) 0L else now
            } else if (dy < -r * 0.92f) {
                sprint = true
            }
        } else {
            sprint = false
        }

        setMoveKeys(
            w = up,
            a = left && !up && !down || (left && kotlin.math.abs(dx) > r * 0.35f),
            s = down,
            d = right && !up && !down || (right && kotlin.math.abs(dx) > r * 0.35f),
            sprint = sprint,
        )
    }

    private fun handleEditTouch(event: MotionEvent): Boolean {
        val action = event.actionMasked
        val idx = event.actionIndex
        val pid = event.getPointerId(idx)
        when (action) {
            MotionEvent.ACTION_DOWN -> {
                val x = event.getX(idx)
                val y = event.getY(idx)
                val hit = hitTestWidget(x, y) ?: return false
                dragWidgetId = hit.id
                dragPointerId = pid
                dragOffsetX = centerX(hit) - x
                dragOffsetY = centerY(hit) - y
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val id = dragWidgetId ?: return false
                val pIdx = event.findPointerIndex(dragPointerId)
                if (pIdx < 0) return false
                val w = widgets.firstOrNull { it.id == id } ?: return false
                val newX = (event.getX(pIdx) + dragOffsetX) / width.coerceAtLeast(1)
                val newY = (event.getY(pIdx) + dragOffsetY) / height.coerceAtLeast(1)
                w.xFrac = newX.coerceIn(0.06f, 0.94f)
                w.yFrac = newY.coerceIn(0.12f, 0.92f)
                invalidate()
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                val id = dragWidgetId ?: return false
                widgets.firstOrNull { it.id == id }?.let { saveWidgetPos(it) }
                dragWidgetId = null
                dragPointerId = -1
                return true
            }
        }
        return false
    }

    private fun dp(v: Float): Float =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, resources.displayMetrics)

    private fun sp(v: Float): Float =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, v, resources.displayMetrics)
}
