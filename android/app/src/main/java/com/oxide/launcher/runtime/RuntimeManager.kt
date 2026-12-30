package com.oxide.launcher.runtime

import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.InputStream
import java.util.zip.ZipInputStream

enum class AndroidRenderer(
    val id: String,
    val displayName: String,
    val glLibName: String,
) {
    MOBILEGLUES("mobileglues", "MobileGLues (GLES 3.2)", "libmobileglues.so"),
    ANGLE("angle", "ANGLE (Vulkan via MobileGLues)", "libmobileglues.so"),
    GL4ES("gl4es", "GL4ES (NG-GL4ES)", "libng_gl4es.so"),
    ZINK("zink", "Zink (Vulkan -> OpenGL)", "libOSMesa_2300d.so");

    companion object {
        fun fromId(id: String?): AndroidRenderer =
            entries.find { it.id == id } ?: MOBILEGLUES
    }
}

data class InstalledAndroidJre(
    val name: String,
    val path: String,
    val majorVersion: Int,
    val hasLibJli: Boolean,
)

object RuntimeManager {
    private const val PREFS = "oxide_android_prefs"
    private const val KEY_RENDERER = "selected_renderer"
    private const val KEY_RENDER_SCALE = "render_scale"

    fun runtimesRoot(context: Context): File =
        File(context.filesDir, "runtimes").apply { mkdirs() }

    fun getSelectedRenderer(context: Context): AndroidRenderer {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        return AndroidRenderer.fromId(prefs.getString(KEY_RENDERER, AndroidRenderer.MOBILEGLUES.id))
    }

    fun setSelectedRenderer(context: Context, renderer: AndroidRenderer) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_RENDERER, renderer.id)
            .apply()
    }

    fun getRenderScale(context: Context): Float {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        return prefs.getFloat(KEY_RENDER_SCALE, 0.65f).coerceIn(0.45f, 1.0f)
    }

    fun setRenderScale(context: Context, scale: Float) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putFloat(KEY_RENDER_SCALE, scale.coerceIn(0.45f, 1.0f))
            .apply()
    }

    fun listInstalledJres(context: Context): List<InstalledAndroidJre> {
        val root = runtimesRoot(context)
        val dirs = root.listFiles()?.filter { it.isDirectory } ?: return emptyList()
        return dirs.map { dir ->
            val hasJli = listOf(
                File(dir, "lib/libjli.so"),
                File(dir, "lib/jli/libjli.so"),
                File(dir, "lib/aarch64/libjli.so"),
                File(dir, "lib/aarch64/jli/libjli.so"),
                File(dir, "jre/lib/aarch64/jli/libjli.so"),
            ).any { it.isFile }
            InstalledAndroidJre(
                name = dir.name,
                path = dir.absolutePath,
                majorVersion = parseMajorVersion(dir),
                hasLibJli = hasJli,
            )
        }.sortedByDescending { it.majorVersion }
    }

    fun findBestJre(context: Context, requiredMajor: Int): InstalledAndroidJre? {
        val valid = listInstalledJres(context).filter { it.hasLibJli }
        return valid.find { it.majorVersion == requiredMajor }
            ?: valid.filter { it.majorVersion >= requiredMajor }.minByOrNull { it.majorVersion }
            ?: valid.firstOrNull()
    }

    fun deleteJre(jre: InstalledAndroidJre): Boolean =
        File(jre.path).deleteRecursively()

    suspend fun importJreZip(
        context: Context,
        inputStream: InputStream,
        name: String,
    ): Result<InstalledAndroidJre> = withContext(Dispatchers.IO) {
        runCatching {
            val cleanName = name.replace(Regex("[^a-zA-Z0-9._-]"), "_")
                .ifBlank { "android-jre" }
            val tempDir = File(runtimesRoot(context), ".tmp_$cleanName")
            if (tempDir.exists()) tempDir.deleteRecursively()
            tempDir.mkdirs()

            ZipInputStream(inputStream).use { zis ->
                val canonicalTemp = tempDir.canonicalPath
                while (true) {
                    val entry = zis.nextEntry ?: break
                    val outFile = File(tempDir, entry.name)
                    if (!outFile.canonicalPath.startsWith(canonicalTemp + File.separator)) {
                        error("Unsafe zip entry: ${entry.name}")
                    }
                    if (entry.isDirectory) {
                        outFile.mkdirs()
                    } else {
                        outFile.parentFile?.mkdirs()
                        outFile.outputStream().use { zis.copyTo(it) }
                    }
                    zis.closeEntry()
                }
            }

            // Unwrap single top-level directory if present
            val topChildren = tempDir.listFiles()?.toList().orEmpty()
            val sourceRoot = if (topChildren.size == 1 && topChildren[0].isDirectory) {
                topChildren[0]
            } else {
                tempDir
            }

            val finalDir = File(runtimesRoot(context), cleanName)
            if (finalDir.exists()) finalDir.deleteRecursively()
            if (sourceRoot != tempDir) {
                if (!sourceRoot.renameTo(finalDir)) {
                    sourceRoot.copyRecursively(finalDir, overwrite = true)
                }
                tempDir.deleteRecursively()
            } else {
                if (!tempDir.renameTo(finalDir)) {
                    tempDir.copyRecursively(finalDir, overwrite = true)
                    tempDir.deleteRecursively()
                }
            }

            // Mark bin/* and *.so executable in internal storage
            finalDir.walkTopDown().forEach { f ->
                if (f.isFile && (f.parentFile?.name == "bin" || f.name.endsWith(".so"))) {
                    f.setExecutable(true, false)
                }
            }

            val hasJli = listOf(
                File(finalDir, "lib/libjli.so"),
                File(finalDir, "lib/jli/libjli.so"),
                File(finalDir, "lib/aarch64/libjli.so"),
                File(finalDir, "lib/aarch64/jli/libjli.so"),
                File(finalDir, "jre/lib/aarch64/jli/libjli.so"),
            ).any { it.isFile }

            InstalledAndroidJre(
                name = finalDir.name,
                path = finalDir.absolutePath,
                majorVersion = parseMajorVersion(finalDir),
                hasLibJli = hasJli,
            )
        }
    }

    private fun parseMajorVersion(dir: File): Int {
        val releaseFile = File(dir, "release")
        if (releaseFile.isFile) {
            val text = runCatching { releaseFile.readText() }.getOrNull().orEmpty()
            val match = Regex("""JAVA_VERSION="([^"]+)"""").find(text)
            val raw = match?.groupValues?.getOrNull(1)
            if (raw != null) {
                val parts = raw.split('.')
                val first = parts.getOrNull(0)?.toIntOrNull() ?: 0
                return if (first == 1) parts.getOrNull(1)?.toIntOrNull() ?: 8 else first
            }
        }
        val lower = dir.name.lowercase()
        return when {
            "25" in lower -> 25
            "21" in lower -> 21
            "17" in lower -> 17
            "8" in lower -> 8
            else -> 21
        }
    }
}
