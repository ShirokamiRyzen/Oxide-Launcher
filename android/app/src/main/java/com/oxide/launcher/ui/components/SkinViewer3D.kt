package com.oxide.launcher.ui.components

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.oxide.launcher.R
import com.oxide.launcher.ui.theme.BadgeChip
import com.oxide.launcher.ui.theme.OxideBlue
import com.oxide.launcher.ui.theme.OxideCard
import com.oxide.launcher.ui.theme.OxideRed
import com.oxide.launcher.ui.theme.ZincBorder
import com.oxide.launcher.ui.theme.ZincCardAlt
import com.oxide.launcher.ui.theme.ZincFg
import com.oxide.launcher.ui.theme.ZincMuted
import com.oxide.launcher.ui.theme.oxideFilterChipColors
import kotlinx.coroutines.delay
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

private enum class SkinAnim(val label: String) {
    Idle("Idle"),
    Walk("Walk"),
    Pause("Pause"),
}

@Composable
fun SkinViewerCard(
    username: String,
    skinPath: String?,
    capePath: String?,
    slim: Boolean,
    hasCustomCape: Boolean,
    canEditCape: Boolean,
    onUploadCape: () -> Unit,
    onClearCape: () -> Unit,
) {
    val context = LocalContext.current

    val skinBitmap = remember(skinPath) {
        val fromDisk = skinPath?.let { runCatching { BitmapFactory.decodeFile(it) }.getOrNull() }
        fromDisk ?: BitmapFactory.decodeResource(context.resources, R.drawable.skin_steve)
    }
    val capeBitmap = remember(capePath) {
        capePath?.let { runCatching { BitmapFactory.decodeFile(it) }.getOrNull() }
    }

    var yaw by remember { mutableFloatStateOf(0.45f) }
    var pitch by remember { mutableFloatStateOf(-0.16f) }
    var spin by remember { mutableStateOf(true) }
    var showLayers by remember { mutableStateOf(true) }
    var showCape by remember { mutableStateOf(true) }
    var anim by remember { mutableStateOf(SkinAnim.Idle) }
    var animTime by remember { mutableFloatStateOf(0f) }
    var frameTick by remember { mutableIntStateOf(0) }

    LaunchedEffect(spin, anim) {
        while (spin || anim != SkinAnim.Pause) {
            delay(33L)
            val dt = 0.033f
            if (spin) yaw += dt * 0.65f
            if (anim != SkinAnim.Pause) animTime += dt
            frameTick++
        }
    }

    val renderedBitmap = remember(
        skinBitmap, capeBitmap, slim, showLayers, showCape, yaw, pitch, anim, animTime, frameTick
    ) {
        renderScene(
            bufW = 220,
            bufH = 260,
            skin = skinBitmap,
            cape = capeBitmap,
            isSlim = slim,
            showLayers = showLayers,
            showCape = showCape,
            yaw = yaw,
            pitch = pitch,
            zoom = 1.0f,
            animMode = anim,
            animTime = animTime,
        )
    }

    OxideCard {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column {
                Text("Skin Preview", color = ZincFg, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                Text(username, color = ZincMuted, fontSize = 12.sp)
            }
            BadgeChip(if (slim) "Slim (3px)" else "Classic (4px)", OxideBlue)
        }

        Spacer(Modifier.height(10.dp))

        Surface(
            color = ZincCardAlt,
            shape = RoundedCornerShape(8.dp),
            border = BorderStroke(1.dp, ZincBorder),
            modifier = Modifier
                .fillMaxWidth()
                .height(230.dp)
                .pointerInput(Unit) {
                    detectDragGestures { change, dragAmount ->
                        change.consume()
                        spin = false
                        yaw += dragAmount.x * 0.012f
                        pitch = (pitch - dragAmount.y * 0.009f).coerceIn(-0.95f, 0.95f)
                    }
                },
        ) {
            Box(contentAlignment = Alignment.Center) {
                Image(
                    bitmap = renderedBitmap.asImageBitmap(),
                    contentDescription = "3D Skin Preview",
                    filterQuality = FilterQuality.None,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier.height(224.dp).width(190.dp),
                )
            }
        }

        Spacer(Modifier.height(8.dp))

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OutlinedButton(
                onClick = {
                    spin = false
                    yaw = 0.0f
                    pitch = -0.10f
                },
            ) {
                Text("Front", color = ZincFg, fontSize = 11.sp)
            }
            OutlinedButton(
                onClick = {
                    spin = false
                    yaw = Math.PI.toFloat()
                    pitch = -0.10f
                },
            ) {
                Text("Back", color = ZincFg, fontSize = 11.sp)
            }
            FilterChip(
                selected = spin,
                onClick = { spin = !spin },
                colors = oxideFilterChipColors(),
                label = { Text("Spin", fontSize = 11.sp) },
            )
            FilterChip(
                selected = showLayers,
                onClick = { showLayers = !showLayers },
                colors = oxideFilterChipColors(),
                label = { Text("Layers", fontSize = 11.sp) },
            )
            if (capeBitmap != null) {
                FilterChip(
                    selected = showCape,
                    onClick = { showCape = !showCape },
                    colors = oxideFilterChipColors(),
                    label = { Text("Cape", fontSize = 11.sp) },
                )
            }
            FilterChip(
                selected = anim != SkinAnim.Pause,
                onClick = {
                    anim = when (anim) {
                        SkinAnim.Idle -> SkinAnim.Walk
                        SkinAnim.Walk -> SkinAnim.Pause
                        SkinAnim.Pause -> SkinAnim.Idle
                    }
                },
                colors = oxideFilterChipColors(),
                label = { Text(anim.label, fontSize = 11.sp) },
            )
        }

        if (canEditCape) {
            Spacer(Modifier.height(6.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedButton(
                    onClick = onUploadCape,
                    modifier = Modifier.weight(1f),
                ) {
                    Text(
                        if (hasCustomCape) "Change Cape (.png)" else "Custom Cape (.png)",
                        color = ZincFg,
                        fontSize = 12.sp,
                    )
                }
                if (hasCustomCape) {
                    OutlinedButton(onClick = onClearCape) {
                        Text("Clear Cape", color = OxideRed, fontSize = 12.sp)
                    }
                }
            }
        }
    }
}

private data class Vec3(val x: Float, val y: Float, val z: Float) {
    operator fun plus(o: Vec3) = Vec3(x + o.x, y + o.y, z + o.z)
    operator fun minus(o: Vec3) = Vec3(x - o.x, y - o.y, z - o.z)
    operator fun times(s: Float) = Vec3(x * s, y * s, z * s)
    fun dot(o: Vec3) = x * o.x + y * o.y + z * o.z
    fun cross(o: Vec3) = Vec3(y * o.z - z * o.y, z * o.x - x * o.z, x * o.y - y * o.x)
    fun normalize(): Vec3 {
        val len = kotlin.math.sqrt(dot(this))
        return if (len > 1e-6f) this * (1f / len) else Vec3(0f, 0f, 1f)
    }

    fun rotateX(a: Float): Vec3 {
        val s = sin(a)
        val c = cos(a)
        return Vec3(x, y * c - z * s, y * s + z * c)
    }

    fun rotateY(a: Float): Vec3 {
        val s = sin(a)
        val c = cos(a)
        return Vec3(x * c + z * s, y, -x * s + z * c)
    }

    fun rotateZ(a: Float): Vec3 {
        val s = sin(a)
        val c = cos(a)
        return Vec3(x * c - y * s, x * s + y * c, z)
    }
}

private data class FaceUv(
    val u: Float,
    val v: Float,
    val w: Float,
    val h: Float,
    val flipU: Boolean = false,
)

private class BoxUv(
    val top: FaceUv,
    val bottom: FaceUv,
    val left: FaceUv,
    val front: FaceUv,
    val right: FaceUv,
    val back: FaceUv,
) {
    companion object {
        fun standard(ox: Float, oy: Float, w: Float, h: Float, d: Float) = BoxUv(
            top = FaceUv(ox + d, oy, w, d),
            bottom = FaceUv(ox + d + w, oy, w, d),
            left = FaceUv(ox, oy + d, d, h),
            front = FaceUv(ox + d, oy + d, w, h),
            right = FaceUv(ox + d + w, oy + d, d, h),
            back = FaceUv(ox + d + w + d, oy + d, w, h),
        )

        fun mirrored(ox: Float, oy: Float, w: Float, h: Float, d: Float) = BoxUv(
            top = FaceUv(ox + d, oy, w, d, flipU = true),
            bottom = FaceUv(ox + d + w, oy, w, d, flipU = true),
            left = FaceUv(ox + d + w, oy + d, d, h, flipU = true),
            front = FaceUv(ox + d, oy + d, w, h, flipU = true),
            right = FaceUv(ox, oy + d, d, h, flipU = true),
            back = FaceUv(ox + d + w + d, oy + d, w, h, flipU = true),
        )
    }
}

private class PartSpec(
    val size: Vec3,
    val center: Vec3,
    val pivot: Vec3,
    val localRot: Vec3,
    val uv: BoxUv,
    val tex: Bitmap,
    val texW: Float,
    val texH: Float,
    val alphaCutout: Boolean,
)

private data class Pose(
    val headYaw: Float,
    val headPitch: Float,
    val rightArmX: Float,
    val rightArmZ: Float,
    val leftArmX: Float,
    val leftArmZ: Float,
    val rightLegX: Float,
    val leftLegX: Float,
    val capeX: Float,
    val bobY: Float,
)

private fun computePose(mode: SkinAnim, t: Float): Pose = when (mode) {
    SkinAnim.Pause -> Pose(0f, 0f, 0f, -0.04f, 0f, 0.04f, 0f, 0f, 0.14f, 0f)
    SkinAnim.Idle -> {
        val breathe = sin(t * 2.1f)
        Pose(
            headYaw = sin(t * 0.7f) * 0.06f,
            headPitch = sin(t * 1.1f) * 0.03f,
            rightArmX = breathe * 0.04f,
            rightArmZ = -0.05f - breathe * 0.025f,
            leftArmX = -breathe * 0.04f,
            leftArmZ = 0.05f + breathe * 0.025f,
            rightLegX = 0f,
            leftLegX = 0f,
            capeX = 0.14f + sin(t * 1.8f) * 0.04f,
            bobY = breathe * 0.15f,
        )
    }
    SkinAnim.Walk -> {
        val s = sin(t * 5.2f)
        val c = sin(t * 10.4f)
        Pose(
            headYaw = s * 0.05f,
            headPitch = c * 0.03f,
            rightArmX = s * 0.62f,
            rightArmZ = -0.04f,
            leftArmX = -s * 0.62f,
            leftArmZ = 0.04f,
            rightLegX = -s * 0.58f,
            leftLegX = s * 0.58f,
            capeX = 0.28f + abs(s) * 0.10f,
            bobY = (1f - abs(c)) * 0.45f,
        )
    }
}

private class ScreenVert(
    val sx: Float,
    val sy: Float,
    val invZ: Float,
    val uOz: Float,
    val vOz: Float,
)

private fun renderScene(
    bufW: Int,
    bufH: Int,
    skin: Bitmap,
    cape: Bitmap?,
    isSlim: Boolean,
    showLayers: Boolean,
    showCape: Boolean,
    yaw: Float,
    pitch: Float,
    zoom: Float,
    animMode: SkinAnim,
    animTime: Float,
): Bitmap {
    val pixels = IntArray(bufW * bufH)
    val zbuf = FloatArray(bufW * bufH)

    // Subtle dark gradient backdrop + soft ground shadow matching desktop
    val cx = bufW * 0.5f
    val groundCy = bufH * 0.84f
    val shadowRx = max(16f, bufW * 0.20f * zoom)
    val shadowRy = max(6f, shadowRx * 0.26f)
    for (y in 0 until bufH) {
        val fy = y.toFloat() / max(1, bufH)
        val baseR = 11f + fy * 7f
        val baseG = 11f + fy * 7f
        val baseB = 15f + fy * 9f
        for (x in 0 until bufW) {
            val dx = (x - cx) / shadowRx
            val dy = (y - groundCy) / shadowRy
            val d2 = dx * dx + dy * dy
            val shadow = if (d2 < 1f) 1f - (1f - d2) * 0.42f else 1f
            val r = (baseR * shadow).toInt().coerceIn(0, 255)
            val g = (baseG * shadow).toInt().coerceIn(0, 255)
            val b = (baseB * shadow).toInt().coerceIn(0, 255)
            pixels[y * bufW + x] = (0xFF shl 24) or (r shl 16) or (g shl 8) or b
        }
    }

    val pose = computePose(animMode, animTime)
    val isLegacy = skin.height < skin.width
    val texH = if (isLegacy) 32f else 64f
    val armW = if (isSlim) 3f else 4f
    val armX = if (isSlim) 5.5f else 6f

    val parts = ArrayList<PartSpec>(14)
    // Head
    parts.add(PartSpec(Vec3(8f, 8f, 8f), Vec3(0f, 28f, 0f), Vec3(0f, 24f, 0f), Vec3(pose.headPitch, pose.headYaw, 0f), BoxUv.standard(0f, 0f, 8f, 8f, 8f), skin, 64f, texH, false))
    // Body
    parts.add(PartSpec(Vec3(8f, 12f, 4f), Vec3(0f, 18f, 0f), Vec3(0f, 24f, 0f), Vec3(0f, 0f, 0f), BoxUv.standard(16f, 16f, 8f, 12f, 4f), skin, 64f, texH, false))
    // Right Arm (-X)
    parts.add(PartSpec(Vec3(armW, 12f, 4f), Vec3(-armX, 18f, 0f), Vec3(-armX, 22f, 0f), Vec3(pose.rightArmX, 0f, pose.rightArmZ), BoxUv.standard(40f, 16f, armW, 12f, 4f), skin, 64f, texH, false))
    // Left Arm (+X)
    parts.add(
        PartSpec(
            Vec3(armW, 12f, 4f), Vec3(armX, 18f, 0f), Vec3(armX, 22f, 0f),
            Vec3(pose.leftArmX, 0f, pose.leftArmZ),
            if (isLegacy) BoxUv.mirrored(40f, 16f, armW, 12f, 4f) else BoxUv.standard(32f, 48f, armW, 12f, 4f),
            skin, 64f, texH, false,
        )
    )
    // Right Leg (-X)
    parts.add(PartSpec(Vec3(4f, 12f, 4f), Vec3(-2f, 6f, 0f), Vec3(-2f, 12f, 0f), Vec3(pose.rightLegX, 0f, 0f), BoxUv.standard(0f, 16f, 4f, 12f, 4f), skin, 64f, texH, false))
    // Left Leg (+X)
    parts.add(
        PartSpec(
            Vec3(4f, 12f, 4f), Vec3(2f, 6f, 0f), Vec3(2f, 12f, 0f),
            Vec3(pose.leftLegX, 0f, 0f),
            if (isLegacy) BoxUv.mirrored(0f, 16f, 4f, 12f, 4f) else BoxUv.standard(16f, 48f, 4f, 12f, 4f),
            skin, 64f, texH, false,
        )
    )

    if (showLayers) {
        // Hat
        parts.add(PartSpec(Vec3(9f, 9f, 9f), Vec3(0f, 28f, 0f), Vec3(0f, 24f, 0f), Vec3(pose.headPitch, pose.headYaw, 0f), BoxUv.standard(32f, 0f, 8f, 8f, 8f), skin, 64f, texH, true))
        if (!isLegacy) {
            // Jacket
            parts.add(PartSpec(Vec3(8.55f, 12.55f, 4.55f), Vec3(0f, 18f, 0f), Vec3(0f, 24f, 0f), Vec3(0f, 0f, 0f), BoxUv.standard(16f, 32f, 8f, 12f, 4f), skin, 64f, 64f, true))
            // Right Sleeve
            parts.add(PartSpec(Vec3(armW + 0.55f, 12.55f, 4.55f), Vec3(-armX, 18f, 0f), Vec3(-armX, 22f, 0f), Vec3(pose.rightArmX, 0f, pose.rightArmZ), BoxUv.standard(40f, 32f, armW, 12f, 4f), skin, 64f, 64f, true))
            // Left Sleeve
            parts.add(PartSpec(Vec3(armW + 0.55f, 12.55f, 4.55f), Vec3(armX, 18f, 0f), Vec3(armX, 22f, 0f), Vec3(pose.leftArmX, 0f, pose.leftArmZ), BoxUv.standard(48f, 48f, armW, 12f, 4f), skin, 64f, 64f, true))
            // Right Pants
            parts.add(PartSpec(Vec3(4.55f, 12.55f, 4.55f), Vec3(-2f, 6f, 0f), Vec3(-2f, 12f, 0f), Vec3(pose.rightLegX, 0f, 0f), BoxUv.standard(0f, 32f, 4f, 12f, 4f), skin, 64f, 64f, true))
            // Left Pants
            parts.add(PartSpec(Vec3(4.55f, 12.55f, 4.55f), Vec3(2f, 6f, 0f), Vec3(2f, 12f, 0f), Vec3(pose.leftLegX, 0f, 0f), BoxUv.standard(0f, 48f, 4f, 12f, 4f), skin, 64f, 64f, true))
        }
    }

    if (showCape && cape != null) {
        val cw = max(22, cape.width).toFloat()
        val ch = max(17, cape.height).toFloat()
        val scale = max(1f, cw / 64f)
        parts.add(
            PartSpec(
                size = Vec3(10f, 16f, 1f),
                center = Vec3(0f, 16f, -2.5f),
                pivot = Vec3(0f, 24f, -2f),
                localRot = Vec3(pose.capeX, 0f, 0f),
                uv = BoxUv(
                    top = FaceUv(1f, 0f, 10f, 1f),
                    bottom = FaceUv(11f, 0f, 10f, 1f),
                    left = FaceUv(0f, 1f, 1f, 16f),
                    front = FaceUv(12f, 1f, 10f, 16f),
                    right = FaceUv(11f, 1f, 1f, 16f),
                    back = FaceUv(1f, 1f, 10f, 16f),
                ),
                tex = cape,
                texW = cw / scale,
                texH = ch / scale,
                alphaCutout = false,
            )
        )
    }

    val camDist = 56f / zoom.coerceIn(0.5f, 2.2f)
    val focal = bufH * 1.18f
    val centerY = 16.2f
    val lightDir = Vec3(0.35f, 0.55f, 0.75f).normalize()

    for (part in parts) {
        val hx = part.size.x * 0.5f
        val hy = part.size.y * 0.5f
        val hz = part.size.z * 0.5f

        val faces = arrayOf(
            // Front (+Z)
            arrayOf(Vec3(-hx, hy, hz), Vec3(-hx, -hy, hz), Vec3(hx, -hy, hz), Vec3(hx, hy, hz)) to part.uv.front,
            // Back (-Z)
            arrayOf(Vec3(hx, hy, -hz), Vec3(hx, -hy, -hz), Vec3(-hx, -hy, -hz), Vec3(-hx, hy, -hz)) to part.uv.back,
            // Right (+X)
            arrayOf(Vec3(hx, hy, hz), Vec3(hx, -hy, hz), Vec3(hx, -hy, -hz), Vec3(hx, hy, -hz)) to part.uv.right,
            // Left (-X)
            arrayOf(Vec3(-hx, hy, -hz), Vec3(-hx, -hy, -hz), Vec3(-hx, -hy, hz), Vec3(-hx, hy, hz)) to part.uv.left,
            // Top (+Y)
            arrayOf(Vec3(-hx, hy, -hz), Vec3(-hx, hy, hz), Vec3(hx, hy, hz), Vec3(hx, hy, -hz)) to part.uv.top,
            // Bottom (-Y)
            arrayOf(Vec3(-hx, -hy, hz), Vec3(-hx, -hy, -hz), Vec3(hx, -hy, -hz), Vec3(hx, -hy, hz)) to part.uv.bottom,
        )

        for ((corners, fuv) in faces) {
            val world = Array(4) { i ->
                var p = corners[i] + part.center - part.pivot
                if (part.localRot.x != 0f) p = p.rotateX(part.localRot.x)
                if (part.localRot.y != 0f) p = p.rotateY(part.localRot.y)
                if (part.localRot.z != 0f) p = p.rotateZ(part.localRot.z)
                p = p + part.pivot
                p = Vec3(p.x, p.y + pose.bobY - centerY, p.z)
                p.rotateY(yaw).rotateX(pitch)
            }

            val normal = (world[1] - world[0]).cross(world[2] - world[0]).normalize()
            val faceCenter = (world[0] + world[2]) * 0.5f
            val toCam = Vec3(-faceCenter.x, -faceCenter.y, camDist - faceCenter.z)
            if (normal.dot(toCam) <= 0f) continue

            val shade = 0.64f + 0.36f * max(0f, normal.dot(lightDir))

            val u0: Float
            val u1: Float
            if (fuv.flipU) {
                u0 = (fuv.u + fuv.w) / part.texW
                u1 = fuv.u / part.texW
            } else {
                u0 = fuv.u / part.texW
                u1 = (fuv.u + fuv.w) / part.texW
            }
            val v0 = fuv.v / part.texH
            val v1 = (fuv.v + fuv.h) / part.texH
            val uvs = arrayOf(u0 to v0, u0 to v1, u1 to v1, u1 to v0)

            var behind = false
            val sv = Array(4) { i ->
                val depth = camDist - world[i].z
                if (depth <= 2f) {
                    behind = true
                }
                val invZ = 1f / max(0.1f, depth)
                ScreenVert(
                    sx = bufW * 0.5f + world[i].x * focal * invZ,
                    sy = bufH * 0.5f - world[i].y * focal * invZ,
                    invZ = invZ,
                    uOz = uvs[i].first * invZ,
                    vOz = uvs[i].second * invZ,
                )
            }
            if (behind) continue

            rasterizeTri(pixels, zbuf, bufW, bufH, sv[0], sv[1], sv[2], part.tex, shade, part.alphaCutout)
            rasterizeTri(pixels, zbuf, bufW, bufH, sv[0], sv[2], sv[3], part.tex, shade, part.alphaCutout)
        }
    }

    return Bitmap.createBitmap(pixels, bufW, bufH, Bitmap.Config.ARGB_8888)
}

private fun edgeFn(ax: Float, ay: Float, bx: Float, by: Float, px: Float, py: Float): Float =
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)

private fun rasterizeTri(
    pixels: IntArray,
    zbuf: FloatArray,
    bufW: Int,
    bufH: Int,
    v0: ScreenVert,
    v1: ScreenVert,
    v2: ScreenVert,
    tex: Bitmap,
    shade: Float,
    alphaCutout: Boolean,
) {
    val area = edgeFn(v0.sx, v0.sy, v1.sx, v1.sy, v2.sx, v2.sy)
    if (abs(area) < 1e-4f) return
    val invArea = 1f / area

    val minX = max(0, min(v0.sx, min(v1.sx, v2.sx)).toInt())
    val maxX = min(bufW - 1, max(v0.sx, max(v1.sx, v2.sx)).toInt() + 1)
    val minY = max(0, min(v0.sy, min(v1.sy, v2.sy)).toInt())
    val maxY = min(bufH - 1, max(v0.sy, max(v1.sy, v2.sy)).toInt() + 1)

    val tw = tex.width
    val th = tex.height

    for (y in minY..maxY) {
        val py = y + 0.5f
        for (x in minX..maxX) {
            val px = x + 0.5f
            val w0 = edgeFn(v1.sx, v1.sy, v2.sx, v2.sy, px, py) * invArea
            val w1 = edgeFn(v2.sx, v2.sy, v0.sx, v0.sy, px, py) * invArea
            val w2 = edgeFn(v0.sx, v0.sy, v1.sx, v1.sy, px, py) * invArea
            if (w0 < -0.001f || w1 < -0.001f || w2 < -0.001f) continue

            val invZ = w0 * v0.invZ + w1 * v1.invZ + w2 * v2.invZ
            if (invZ <= 0f) continue
            val idx = y * bufW + x
            if (invZ <= zbuf[idx]) continue

            val u = ((w0 * v0.uOz + w1 * v1.uOz + w2 * v2.uOz) / invZ).coerceIn(0f, 0.99999f)
            val v = ((w0 * v0.vOz + w1 * v1.vOz + w2 * v2.vOz) / invZ).coerceIn(0f, 0.99999f)
            val tx = (u * tw).toInt().coerceIn(0, tw - 1)
            val ty = (v * th).toInt().coerceIn(0, th - 1)

            val argb = tex.getPixel(tx, ty)
            val alpha = (argb ushr 24) and 0xFF
            if (alphaCutout && alpha < 20) continue
            if (!alphaCutout && alpha < 10) continue

            val r = (((argb ushr 16) and 0xFF) * shade).toInt().coerceIn(0, 255)
            val g = (((argb ushr 8) and 0xFF) * shade).toInt().coerceIn(0, 255)
            val b = ((argb and 0xFF) * shade).toInt().coerceIn(0, 255)

            if (alpha < 250) {
                val dst = pixels[idx]
                val a = alpha / 255f
                val invA = 1f - a
                val dr = (dst ushr 16) and 0xFF
                val dg = (dst ushr 8) and 0xFF
                val db = dst and 0xFF
                val outR = (r * a + dr * invA).toInt().coerceIn(0, 255)
                val outG = (g * a + dg * invA).toInt().coerceIn(0, 255)
                val outB = (b * a + db * invA).toInt().coerceIn(0, 255)
                pixels[idx] = (0xFF shl 24) or (outR shl 16) or (outG shl 8) or outB
            } else {
                pixels[idx] = (0xFF shl 24) or (r shl 16) or (g shl 8) or b
            }
            zbuf[idx] = invZ
        }
    }
}
