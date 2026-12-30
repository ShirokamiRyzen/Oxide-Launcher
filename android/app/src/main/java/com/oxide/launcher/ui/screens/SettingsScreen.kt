package com.oxide.launcher.ui.screens

import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.oxide.launcher.bridge.OxideRepo
import com.oxide.launcher.bridge.StorageInitResult
import com.oxide.launcher.runtime.AndroidRenderer
import com.oxide.launcher.runtime.InstalledAndroidJre
import com.oxide.launcher.runtime.RuntimeManager
import com.oxide.launcher.ui.theme.BadgeChip
import com.oxide.launcher.ui.theme.OxideButtonShape
import com.oxide.launcher.ui.theme.OxideCard
import com.oxide.launcher.ui.theme.OxideGreen
import com.oxide.launcher.ui.theme.OxidePrimaryFg
import com.oxide.launcher.ui.theme.OxideRed
import com.oxide.launcher.ui.theme.StatusBadge
import com.oxide.launcher.ui.theme.ZincFg
import com.oxide.launcher.ui.theme.ZincMuted
import com.oxide.launcher.ui.theme.oxideFilterChipColors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import kotlin.math.roundToInt

@Composable
fun SettingsScreen(
    dataDir: String,
    storageStatus: StorageInitResult?,
    onReinitStorage: () -> Unit,
    onMessage: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var ramMb by remember { mutableFloatStateOf(2048f) }
    var maxDownloads by remember { mutableFloatStateOf(8f) }
    var jvmPreset by remember { mutableStateOf("OptimizedG1") }
    var customJvmArgs by remember { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }

    var selectedRenderer by remember { mutableStateOf(RuntimeManager.getSelectedRenderer(context)) }
    var renderScale by remember { mutableFloatStateOf(RuntimeManager.getRenderScale(context)) }
    var installedJres by remember { mutableStateOf<List<InstalledAndroidJre>>(emptyList()) }
    var importingJre by remember { mutableStateOf(false) }
    var downloadingMajor by remember { mutableStateOf<Int?>(null) }

    val jrePicker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        importingJre = true
        scope.launch {
            val fileName = context.contentResolver.query(uri, null, null, null, null)?.use { c ->
                val idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0 && c.moveToFirst()) c.getString(idx) else null
            } ?: "android-jre.tar.xz"
            val baseName = fileName
                .removeSuffix(".tar.xz")
                .removeSuffix(".tar.gz")
                .removeSuffix(".tgz")
                .removeSuffix(".txz")
                .removeSuffix(".xz")
                .removeSuffix(".zip")
            val tempFile = File(context.cacheDir, fileName)
            val copied = withContext(Dispatchers.IO) {
                runCatching {
                    context.contentResolver.openInputStream(uri)?.use { input ->
                        tempFile.outputStream().use { output -> input.copyTo(output) }
                    } ?: error("Failed to open selected file")
                }
            }
            copied.onSuccess {
                val destRoot = RuntimeManager.runtimesRoot(context).absolutePath
                OxideRepo.installAndroidJreArchive(tempFile.absolutePath, destRoot, baseName)
                    .onSuccess { jre ->
                        installedJres = RuntimeManager.listInstalledJres(context)
                        onMessage("Imported ${jre.name} (Java ${jre.majorVersion})")
                    }
                    .onFailure { onMessage("Import failed: ${it.message}") }
            }.onFailure {
                onMessage("Failed to read file: ${it.message}")
            }
            tempFile.delete()
            importingJre = false
        }
    }

    LaunchedEffect(dataDir) {
        installedJres = RuntimeManager.listInstalledJres(context)
        OxideRepo.getConfig(dataDir).onSuccess { cfg ->
            ramMb = cfg.defaultRamMb.toFloat().coerceIn(512f, 8192f)
            maxDownloads = cfg.maxConcurrentDownloads.toFloat().coerceIn(2f, 16f)
            jvmPreset = cfg.jvmPreset
            customJvmArgs = cfg.customJvmArgs
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Text("Settings", color = ZincFg, fontSize = 22.sp, fontWeight = FontWeight.Bold)

        OxideCard {
            Text("Storage & Core", color = OxideGreen, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(8.dp))
            InfoLine("Core Version", "v${storageStatus?.version ?: "..."}")
            Spacer(Modifier.height(6.dp))
            InfoLine("Data Directory", storageStatus?.dataDir ?: dataDir)
            Spacer(Modifier.height(6.dp))
            InfoLine("Internal Runtime Dir (exec)", storageStatus?.runtimeDir ?: "...")
            Spacer(Modifier.height(10.dp))
            OutlinedButton(onClick = onReinitStorage) {
                Text("Re-check / Initialize Storage", color = ZincFg)
            }
        }

        OxideCard {
            Text("Android Runtime & Renderer", color = OxideGreen, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(6.dp))
            Text("Renderer", color = ZincMuted, fontSize = 12.sp)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                AndroidRenderer.entries.forEach { r ->
                    FilterChip(
                        selected = selectedRenderer == r,
                        onClick = {
                            selectedRenderer = r
                            RuntimeManager.setSelectedRenderer(context, r)
                            onMessage("Renderer set to ${r.displayName}")
                        },
                        colors = oxideFilterChipColors(),
                        label = { Text(r.id.uppercase(), fontSize = 12.sp) },
                    )
                }
            }

            Spacer(Modifier.height(10.dp))
            Text("Render Scale (${(renderScale * 100).roundToInt()}%)", color = ZincMuted, fontSize = 12.sp)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf(0.50f, 0.65f, 0.70f, 0.85f, 1.00f).forEach { scale ->
                    val selected = kotlin.math.abs(renderScale - scale) < 0.02f
                    FilterChip(
                        selected = selected,
                        onClick = {
                            renderScale = scale
                            RuntimeManager.setRenderScale(context, scale)
                        },
                        colors = oxideFilterChipColors(),
                        label = { Text("${(scale * 100).roundToInt()}%", fontSize = 11.sp) },
                    )
                }
            }
            Text(
                "65%-70% gives huge FPS gains on MediaTek Dimensity / Mali GPUs.",
                color = ZincMuted,
                fontSize = 11.sp,
            )

            Spacer(Modifier.height(10.dp))
            Text("Download Android JRE (arm64)", color = ZincMuted, fontSize = 12.sp)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                listOf(25, 21, 17, 8).forEach { major ->
                    val isBusy = downloadingMajor == major
                    OutlinedButton(
                        enabled = !importingJre && downloadingMajor == null,
                        shape = OxideButtonShape,
                        contentPadding = PaddingValues(horizontal = 6.dp, vertical = 8.dp),
                        modifier = Modifier.weight(1f),
                        onClick = {
                            downloadingMajor = major
                            scope.launch {
                                val destRoot = RuntimeManager.runtimesRoot(context).absolutePath
                                OxideRepo.downloadAndroidJre(major, destRoot)
                                    .onSuccess { jre ->
                                        installedJres = RuntimeManager.listInstalledJres(context)
                                        onMessage("Installed ${jre.name} (Java ${jre.majorVersion})")
                                    }
                                    .onFailure { onMessage("Download failed: ${it.message}") }
                                downloadingMajor = null
                            }
                        },
                    ) {
                        if (isBusy) {
                            CircularProgressIndicator(modifier = Modifier.size(14.dp), strokeWidth = 2.dp, color = OxideGreen)
                        } else {
                            Text(
                                text = "Java $major",
                                color = ZincFg,
                                fontSize = 12.sp,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(10.dp))
            Text("Installed Android JREs (aarch64)", color = ZincMuted, fontSize = 12.sp)
            if (installedJres.isEmpty()) {
                Text(
                    "No Android JRE installed yet. Tap a Java version above or import .tar.xz / .tar.gz / .zip.",
                    color = ZincMuted,
                    fontSize = 12.sp,
                )
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    installedJres.forEach { jre ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(jre.name, color = ZincFg, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    BadgeChip("Java ${jre.majorVersion}")
                                    if (!jre.hasLibJli) {
                                        StatusBadge("Missing libjli.so", OxideRed)
                                    }
                                }
                            }
                            IconButton(
                                onClick = {
                                    RuntimeManager.deleteJre(jre)
                                    installedJres = RuntimeManager.listInstalledJres(context)
                                    onMessage("Deleted JRE ${jre.name}")
                                }
                            ) {
                                Icon(Icons.Default.Delete, contentDescription = "Delete JRE", tint = OxideRed, modifier = Modifier.size(18.dp))
                            }
                        }
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
            OutlinedButton(
                enabled = !importingJre && downloadingMajor == null,
                onClick = { jrePicker.launch(arrayOf("*/*")) },
            ) {
                if (importingJre) {
                    CircularProgressIndicator(modifier = Modifier.size(14.dp), strokeWidth = 2.dp, color = OxideGreen)
                    Spacer(Modifier.width(6.dp))
                    Text("Extracting JRE...", color = ZincFg)
                } else {
                    Text("Import JRE (.tar.xz / .tar.gz / .zip)", color = ZincFg)
                }
            }
        }

        OxideCard {
            Text("JVM & Downloads", color = ZincFg, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(10.dp))

            Text("Default Memory: ${ramMb.roundToInt()} MB", color = ZincFg, fontSize = 13.sp)
            Slider(
                value = ramMb,
                onValueChange = { ramMb = (it / 256f).roundToInt() * 256f },
                valueRange = 512f..8192f,
            )

            Text("Max Concurrent Downloads: ${maxDownloads.roundToInt()}", color = ZincFg, fontSize = 13.sp)
            Slider(
                value = maxDownloads,
                onValueChange = { maxDownloads = it.roundToInt().toFloat() },
                valueRange = 2f..16f,
            )

            Spacer(Modifier.height(6.dp))
            Text("JVM Preset", color = ZincMuted, fontSize = 12.sp)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(
                    "OptimizedG1" to "G1GC",
                    "LowLatencyZgc" to "ZGC",
                    "Default" to "Default",
                ).forEach { (key, label) ->
                    FilterChip(
                        selected = jvmPreset == key,
                        onClick = { jvmPreset = key },
                        colors = oxideFilterChipColors(),
                        label = { Text(label, fontSize = 12.sp) },
                    )
                }
            }

            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = customJvmArgs,
                onValueChange = { customJvmArgs = it },
                label = { Text("Custom JVM Arguments") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )

            Spacer(Modifier.height(12.dp))
            Button(
                enabled = !saving,
                onClick = {
                    saving = true
                    scope.launch {
                        OxideRepo.updateSettings(
                            dataDir = dataDir,
                            defaultRamMb = ramMb.roundToInt(),
                            maxDownloads = maxDownloads.roundToInt(),
                            jvmPreset = jvmPreset,
                            customJvmArgs = customJvmArgs,
                        )
                            .onSuccess { onMessage("Settings saved") }
                            .onFailure { onMessage("Error: ${it.message}") }
                        saving = false
                    }
                },
                colors = ButtonDefaults.buttonColors(containerColor = OxideGreen, contentColor = Color.Black),
            ) {
                Text(if (saving) "Saving..." else "Save Settings", fontWeight = FontWeight.SemiBold)
            }
        }
    }
}

@Composable
private fun InfoLine(label: String, value: String) {
    Column {
        Text(label, color = ZincMuted, fontSize = 11.sp)
        Text(value, color = ZincFg, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
    }
}
