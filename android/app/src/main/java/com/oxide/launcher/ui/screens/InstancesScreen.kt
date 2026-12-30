package com.oxide.launcher.ui.screens

import android.content.Intent
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Download
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExposedDropdownMenuBox
import androidx.compose.material3.ExposedDropdownMenuDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MenuAnchorType
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.ScrollableTabRow
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRowDefaults
import androidx.compose.material3.TabRowDefaults.tabIndicatorOffset
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.oxide.launcher.bridge.AndroidInstance
import com.oxide.launcher.bridge.DownloadProgressState
import com.oxide.launcher.bridge.InstalledContentItem
import com.oxide.launcher.bridge.McVersionItem
import com.oxide.launcher.bridge.ModrinthHitItem
import com.oxide.launcher.bridge.OxideRepo
import com.oxide.launcher.game.GameActivity
import com.oxide.launcher.runtime.RuntimeManager
import com.oxide.launcher.ui.components.ModIconThumbnail
import com.oxide.launcher.ui.theme.BadgeChip
import com.oxide.launcher.ui.theme.OxideBlue
import com.oxide.launcher.ui.theme.OxideButtonShape
import com.oxide.launcher.ui.theme.OxideCard
import com.oxide.launcher.ui.theme.OxideGreen
import com.oxide.launcher.ui.theme.OxidePrimaryFg
import com.oxide.launcher.ui.theme.OxideRed
import com.oxide.launcher.ui.theme.OxideSuccess
import com.oxide.launcher.ui.theme.StatusBadge
import com.oxide.launcher.ui.theme.ZincBg
import com.oxide.launcher.ui.theme.ZincBorder
import com.oxide.launcher.ui.theme.ZincCard
import com.oxide.launcher.ui.theme.ZincCardAlt
import com.oxide.launcher.ui.theme.ZincFg
import com.oxide.launcher.ui.theme.ZincMuted
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.io.File
import java.util.Locale

private data class UnifiedVersionOption(
    val mcVersion: String,
    val loader: String,
    val label: String,
)

private fun parseMcSemver(mcVersion: String): Triple<Int, Int, Int> {
    val parts = mcVersion.split('.').map { seg ->
        seg.takeWhile { it.isDigit() }.toIntOrNull() ?: 0
    }
    return Triple(
        parts.getOrElse(0) { 0 },
        parts.getOrElse(1) { 0 },
        parts.getOrElse(2) { 0 },
    )
}

private fun supportsLoader(mcVersion: String, loader: String): Boolean {
    if (loader == "Vanilla") return true
    val (major, minor, patch) = parseMcSemver(mcVersion)
    if (major >= 2) return true
    if (major == 1) {
        return when (loader) {
            "Fabric", "Quilt" -> minor >= 14
            "Forge" -> true
            "NeoForge" -> minor >= 21 || (minor == 20 && patch >= 2)
            else -> true
        }
    }
    return true
}

private fun buildUnifiedOptions(
    mcVersions: List<McVersionItem>,
    showSnapshots: Boolean,
    filter: String,
): List<UnifiedVersionOption> {
    val f = filter.trim().lowercase()
    val loaders = listOf("Vanilla", "Fabric", "Forge", "NeoForge", "Quilt")
    val out = ArrayList<UnifiedVersionOption>()
    for (v in mcVersions) {
        if (!showSnapshots && v.entryType != "release") continue
        for (loader in loaders) {
            if (!supportsLoader(v.id, loader)) continue
            val label = "${v.id} · $loader"
            if (f.isEmpty() || label.lowercase().contains(f)) {
                out.add(UnifiedVersionOption(v.id, loader, label))
            }
        }
    }
    return out
}

private fun formatDownloads(count: Long): String = when {
    count >= 1_000_000 -> String.format(Locale.US, "%.1fM", count / 1_000_000.0)
    count >= 1_000 -> String.format(Locale.US, "%.1fK", count / 1_000.0)
    else -> count.toString()
}

@Composable
fun InstancesScreen(
    dataDir: String,
    activeAccountId: String?,
    instances: List<AndroidInstance>,
    onRefresh: () -> Unit,
    onMessage: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var selectedInstanceId by remember { mutableStateOf<String?>(null) }
    var showCreateDialog by remember { mutableStateOf(false) }
    var deleteTarget by remember { mutableStateOf<AndroidInstance?>(null) }
    var busyLaunchOrDownload by remember { mutableStateOf(false) }
    var progressState by remember { mutableStateOf(DownloadProgressState()) }

    val selectedInst = selectedInstanceId?.let { id -> instances.find { it.id == id } }

    fun pollProgressWhileBusy(): kotlinx.coroutines.Job = scope.launch {
        while (true) {
            progressState = OxideRepo.getProgress()
            delay(150)
        }
    }

    fun downloadFiles(inst: AndroidInstance) {
        if (busyLaunchOrDownload) return
        busyLaunchOrDownload = true
        progressState = DownloadProgressState(active = true, stage = "Checking ${inst.mcVersion}...")
        val poller = pollProgressWhileBusy()
        scope.launch {
            OxideRepo.downloadInstanceFiles(dataDir, inst.id)
                .onSuccess { onMessage(it) }
                .onFailure { onMessage("Error: ${it.message}") }
            poller.cancel()
            progressState = DownloadProgressState()
            busyLaunchOrDownload = false
        }
    }

    fun launchGame(inst: AndroidInstance) {
        if (busyLaunchOrDownload) return
        busyLaunchOrDownload = true
        progressState = DownloadProgressState(active = true, stage = "Preparing ${inst.mcVersion}...")
        val poller = pollProgressWhileBusy()
        scope.launch {
            val dm = context.resources.displayMetrics
            val renderScale = RuntimeManager.getRenderScale(context)
            val rawWidth = maxOf(dm.widthPixels, dm.heightPixels)
            val rawHeight = minOf(dm.widthPixels, dm.heightPixels)
            val width = (rawWidth * renderScale).toInt().coerceAtLeast(640)
            val height = (rawHeight * renderScale).toInt().coerceAtLeast(360)
            val nativesDir = context.applicationInfo.nativeLibraryDir
            val renderer = RuntimeManager.getSelectedRenderer(context)
            val fallbackJre = RuntimeManager.findBestJre(context, 21)

            val specResult = OxideRepo.prepareLaunch(
                dataDir = dataDir,
                instanceId = inst.id,
                accountId = activeAccountId.orEmpty(),
                width = width,
                height = height,
                rendererLib = renderer.glLibName,
                androidNativesDir = nativesDir,
                javaMajor = fallbackJre?.majorVersion ?: 21,
            )

            poller.cancel()
            progressState = DownloadProgressState()
            busyLaunchOrDownload = false

            val spec = specResult.getOrElse { err ->
                onMessage("Launch failed: ${err.message}")
                return@launch
            }

            val matchedJre = RuntimeManager.findBestJre(context, spec.requiredJavaMajor)
            if (matchedJre == null) {
                onMessage("Missing Java ${spec.requiredJavaMajor} runtime. Install it in Settings.")
                return@launch
            }

            val intent = Intent(context, GameActivity::class.java).apply {
                putExtra(GameActivity.EXTRA_INSTANCE_NAME, inst.name)
                putExtra(GameActivity.EXTRA_DATA_DIR, dataDir)
                putExtra(GameActivity.EXTRA_JRE_HOME, matchedJre.path)
                putExtra(GameActivity.EXTRA_GAME_DIR, spec.gameDir)
                putExtra(GameActivity.EXTRA_NATIVES_DIR, nativesDir)
                putExtra(GameActivity.EXTRA_RENDERER_ID, renderer.id)
                putExtra(GameActivity.EXTRA_RENDERER_LIB, renderer.glLibName)
                putExtra(GameActivity.EXTRA_MAIN_CLASS, spec.mainClass)
                putExtra(GameActivity.EXTRA_JVM_ARGS, spec.jvmArgs.toTypedArray())
                putExtra(GameActivity.EXTRA_GAME_ARGS, spec.gameArgs.toTypedArray())
                putExtra(GameActivity.EXTRA_MC_VERSION, spec.mcVersion)
                putExtra(GameActivity.EXTRA_RENDER_SCALE, renderScale)
            }
            context.startActivity(intent)
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        if (busyLaunchOrDownload || progressState.active) {
            Surface(
                color = ZincCard,
                border = BorderStroke(1.dp, ZincBorder),
                shape = RoundedCornerShape(10.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 8.dp),
            ) {
                Column(modifier = Modifier.padding(12.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = progressState.stage.ifBlank { "Working..." },
                            color = ZincFg,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        if (progressState.total > 0) {
                            Spacer(Modifier.width(8.dp))
                            Text(
                                text = "${progressState.current}/${progressState.total}",
                                color = ZincMuted,
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Monospace,
                            )
                        }
                    }
                    Spacer(Modifier.height(6.dp))
                    if (progressState.total > 0) {
                        LinearProgressIndicator(
                            progress = { progressState.fraction.coerceIn(0f, 1f) },
                            color = OxideGreen,
                            trackColor = ZincCardAlt,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    } else {
                        LinearProgressIndicator(
                            color = OxideGreen,
                            trackColor = ZincCardAlt,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }

        if (selectedInst != null) {
            InstanceDetailView(
                dataDir = dataDir,
                inst = selectedInst,
                syncing = busyLaunchOrDownload,
                onDownloadFiles = { downloadFiles(selectedInst) },
                onBack = { selectedInstanceId = null },
                onPlay = { launchGame(selectedInst) },
                onDeleteRequest = { deleteTarget = selectedInst },
                onMessage = onMessage,
            )
        } else {
            Column(modifier = Modifier.fillMaxSize()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text("Instances", color = ZincFg, fontSize = 22.sp, fontWeight = FontWeight.Bold)
                    Text("${instances.size} configured", color = ZincMuted, fontSize = 12.sp)
                }
                Button(
                    onClick = { showCreateDialog = true },
                    shape = OxideButtonShape,
                    colors = ButtonDefaults.buttonColors(containerColor = OxideGreen, contentColor = OxidePrimaryFg),
                ) {
                    Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("New Instance", fontWeight = FontWeight.SemiBold)
                }
            }

            if (instances.isEmpty()) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(24.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    OxideCard {
                        Text(
                            "No instances yet. Tap '+ New Instance' to create one.",
                            color = ZincMuted,
                            fontSize = 13.sp,
                        )
                    }
                }
            } else {
                LazyColumn(
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(instances, key = { it.id }) { inst ->
                        OxideCard {
                            Column(modifier = Modifier.fillMaxWidth()) {
                                Text(
                                    text = inst.name,
                                    color = ZincFg,
                                    fontSize = 16.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                Spacer(Modifier.height(6.dp))
                                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    BadgeChip(inst.mcVersion, OxideBlue)
                                    BadgeChip(inst.loader, OxideGreen)
                                }
                                if (!inst.loaderVersion.isNullOrBlank()) {
                                    Spacer(Modifier.height(4.dp))
                                    Text(inst.loaderVersion, color = ZincMuted, fontSize = 11.sp)
                                }
                            }
                            Spacer(Modifier.height(10.dp))
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                OutlinedButton(
                                    onClick = { selectedInstanceId = inst.id },
                                    shape = OxideButtonShape,
                                    border = BorderStroke(1.dp, ZincBorder),
                                    modifier = Modifier.weight(1f),
                                ) {
                                    Text("Manage", color = ZincFg)
                                }
                                Button(
                                    onClick = { launchGame(inst) },
                                    shape = OxideButtonShape,
                                    modifier = Modifier.weight(1f),
                                    colors = ButtonDefaults.buttonColors(
                                        containerColor = OxideGreen,
                                        contentColor = OxidePrimaryFg,
                                    ),
                                ) {
                                    Icon(Icons.Default.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                                    Spacer(Modifier.width(4.dp))
                                    Text("Play", fontWeight = FontWeight.SemiBold)
                                }
                            }
                        }
                    }
                }
            }
        }
        }
    }

    if (showCreateDialog) {
        AddVersionDialog(
            dataDir = dataDir,
            onDismiss = { showCreateDialog = false },
            onCreated = { created ->
                showCreateDialog = false
                onMessage("Created '${created.name}'")
                onRefresh()
            },
            onError = { err -> onMessage("Error: $err") },
        )
    }

    deleteTarget?.let { target ->
        AlertDialog(
            onDismissRequest = { deleteTarget = null },
            containerColor = ZincCard,
            title = { Text("Delete Instance?", color = ZincFg) },
            text = { Text("Delete '${target.name}' and its files? Unused MC/loader files will also be cleaned up.", color = ZincMuted) },
            confirmButton = {
                TextButton(
                    onClick = {
                        val id = target.id
                        deleteTarget = null
                        if (selectedInstanceId == id) selectedInstanceId = null
                        scope.launch {
                            OxideRepo.deleteInstance(dataDir, id)
                                .onSuccess {
                                    onMessage("Deleted '${target.name}'")
                                    onRefresh()
                                }
                                .onFailure { onMessage("Error: ${it.message}") }
                        }
                    }
                ) {
                    Text("Delete", color = OxideRed)
                }
            },
            dismissButton = {
                TextButton(onClick = { deleteTarget = null }) { Text("Cancel", color = ZincMuted) }
            },
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AddVersionDialog(
    dataDir: String,
    onDismiss: () -> Unit,
    onCreated: (AndroidInstance) -> Unit,
    onError: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var filter by remember { mutableStateOf("") }
    var showSnapshots by remember { mutableStateOf(false) }
    var mcVersions by remember { mutableStateOf<List<McVersionItem>>(emptyList()) }
    var selected by remember { mutableStateOf<UnifiedVersionOption?>(null) }
    var dropdownOpen by remember { mutableStateOf(false) }
    var loading by remember { mutableStateOf(true) }
    var creating by remember { mutableStateOf(false) }

    LaunchedEffect(showSnapshots) {
        loading = true
        OxideRepo.fetchMcVersions(showSnapshots)
            .onSuccess { list ->
                mcVersions = list
                if (selected == null && list.isNotEmpty()) {
                    selected = UnifiedVersionOption(list.first().id, "Vanilla", "${list.first().id} · Vanilla")
                }
            }
            .onFailure { onError(it.message ?: "Failed to fetch MC versions") }
        loading = false
    }

    val options = remember(mcVersions, showSnapshots, filter) {
        buildUnifiedOptions(mcVersions, showSnapshots, filter)
    }

    LaunchedEffect(options) {
        if (options.isNotEmpty() && (selected == null || options.none { it.label == selected?.label })) {
            selected = options.first()
        }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = ZincCard,
        title = { Text("Add Version", color = ZincFg, fontWeight = FontWeight.SemiBold) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = filter,
                    onValueChange = { filter = it },
                    placeholder = { Text("Search e.g. 1.21.4 fabric...") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )

                Row(verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(
                        checked = showSnapshots,
                        onCheckedChange = { showSnapshots = it },
                    )
                    Text("Snapshots", fontSize = 13.sp, color = ZincMuted)
                }

                ExposedDropdownMenuBox(
                    expanded = dropdownOpen,
                    onExpandedChange = { if (!loading && options.isNotEmpty()) dropdownOpen = !dropdownOpen },
                ) {
                    OutlinedTextField(
                        value = when {
                            loading -> "Loading versions..."
                            selected != null -> selected!!.label
                            else -> "No matching version"
                        },
                        onValueChange = {},
                        readOnly = true,
                        label = { Text("Version") },
                        trailingIcon = { ExposedDropdownMenuDefaults.TrailingIcon(dropdownOpen) },
                        modifier = Modifier
                            .menuAnchor(MenuAnchorType.PrimaryNotEditable, enabled = !loading)
                            .fillMaxWidth(),
                    )
                    ExposedDropdownMenu(
                        expanded = dropdownOpen,
                        onDismissRequest = { dropdownOpen = false },
                        containerColor = ZincCardAlt,
                        modifier = Modifier.heightIn(max = 280.dp),
                    ) {
                        options.take(100).forEach { opt ->
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        text = opt.label,
                                        color = if (opt.label == selected?.label) OxideGreen else ZincFg,
                                        fontWeight = if (opt.label == selected?.label) FontWeight.SemiBold else FontWeight.Normal,
                                    )
                                },
                                onClick = {
                                    selected = opt
                                    dropdownOpen = false
                                },
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            Button(
                enabled = !creating && selected != null,
                shape = OxideButtonShape,
                onClick = {
                    val opt = selected ?: return@Button
                    creating = true
                    scope.launch {
                        OxideRepo.createInstance(
                            dataDir = dataDir,
                            name = "",
                            mcVersion = opt.mcVersion,
                            loader = opt.loader,
                            loaderVersion = "",
                        )
                            .onSuccess(onCreated)
                            .onFailure { onError(it.message ?: "Failed to create instance") }
                        creating = false
                    }
                },
                colors = ButtonDefaults.buttonColors(containerColor = OxideGreen, contentColor = OxidePrimaryFg),
            ) {
                Text(if (creating) "Adding..." else "Add", fontWeight = FontWeight.SemiBold)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = ZincMuted) }
        },
    )
}

@Composable
private fun InstanceDetailView(
    dataDir: String,
    inst: AndroidInstance,
    syncing: Boolean,
    onDownloadFiles: () -> Unit,
    onBack: () -> Unit,
    onPlay: () -> Unit,
    onDeleteRequest: () -> Unit,
    onMessage: (String) -> Unit,
) {
    val isVanilla = inst.loader.equals("Vanilla", ignoreCase = true)
    var subTab by remember { mutableIntStateOf(0) }

    val tabKeys = remember(isVanilla) {
        if (isVanilla) {
            listOf("resourcepack", "shader", "browse", "console")
        } else {
            listOf("mod", "resourcepack", "shader", "browse", "console")
        }
    }
    val tabTitles = remember(isVanilla) {
        if (isVanilla) {
            listOf("Resource Packs", "Shader Packs", "Browse", "Console")
        } else {
            listOf("Mods", "Resource Packs", "Shader Packs", "Browse", "Console")
        }
    }
    val safeTab = subTab.coerceIn(0, tabKeys.lastIndex)

    Column(modifier = Modifier.fillMaxSize()) {
        // Detail Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.weight(1f),
            ) {
                IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back", tint = ZincFg)
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = inst.name,
                        color = ZincFg,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.height(2.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        BadgeChip(inst.mcVersion, OxideBlue)
                        BadgeChip(inst.loader, OxideGreen)
                    }
                }
            }

            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(
                    enabled = !syncing,
                    onClick = onDownloadFiles,
                ) {
                    if (syncing) {
                        CircularProgressIndicator(modifier = Modifier.size(18.dp), strokeWidth = 2.dp, color = OxideGreen)
                    } else {
                        Icon(Icons.Default.Download, contentDescription = "Download Files", tint = ZincFg)
                    }
                }
                IconButton(onClick = onDeleteRequest) {
                    Icon(Icons.Default.Delete, contentDescription = "Delete Instance", tint = OxideRed)
                }
                Button(
                    onClick = onPlay,
                    shape = OxideButtonShape,
                    colors = ButtonDefaults.buttonColors(containerColor = OxideGreen, contentColor = OxidePrimaryFg),
                ) {
                    Icon(Icons.Default.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(2.dp))
                    Text("Play", fontWeight = FontWeight.SemiBold)
                }
            }
        }

        ScrollableTabRow(
            selectedTabIndex = safeTab,
            containerColor = ZincBg,
            contentColor = OxideGreen,
            edgePadding = 12.dp,
            indicator = { tabPositions ->
                TabRowDefaults.SecondaryIndicator(
                    modifier = Modifier.tabIndicatorOffset(tabPositions[safeTab]),
                    color = OxideGreen,
                )
            },
            divider = { HorizontalDivider(color = ZincBorder) },
        ) {
            tabTitles.forEachIndexed { idx, title ->
                Tab(
                    selected = safeTab == idx,
                    onClick = { subTab = idx },
                    selectedContentColor = OxideGreen,
                    unselectedContentColor = ZincMuted,
                    text = {
                        Text(
                            text = title,
                            fontSize = 13.sp,
                            fontWeight = if (safeTab == idx) FontWeight.SemiBold else FontWeight.Normal,
                        )
                    },
                )
            }
        }

        Spacer(Modifier.height(6.dp))

        val browseIdx = tabKeys.indexOf("browse")
        when (tabKeys[safeTab]) {
            "mod" -> InstanceContentTab(dataDir, inst, "mod", "Mods", { subTab = browseIdx }, onMessage)
            "resourcepack" -> InstanceContentTab(dataDir, inst, "resourcepack", "Resource Packs", { subTab = browseIdx }, onMessage)
            "shader" -> InstanceContentTab(dataDir, inst, "shader", "Shader Packs", { subTab = browseIdx }, onMessage)
            "browse" -> InstanceBrowseTab(dataDir, inst, onMessage)
            "console" -> InstanceConsoleTab(dataDir)
        }
    }
}

@Composable
private fun InstanceContentTab(
    dataDir: String,
    inst: AndroidInstance,
    kind: String,
    label: String,
    onOpenBrowse: () -> Unit,
    onMessage: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var items by remember { mutableStateOf<List<InstalledContentItem>>(emptyList()) }

    fun reload() {
        scope.launch {
            OxideRepo.listInstalledContent(dataDir, inst.id, kind)
                .onSuccess { items = it }
                .onFailure { onMessage("Error: ${it.message}") }
        }
    }

    LaunchedEffect(inst.id, kind) { reload() }

    Column(modifier = Modifier.fillMaxSize()) {
        if (items.isEmpty()) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(24.dp),
                contentAlignment = Alignment.Center,
            ) {
                OxideCard {
                    Text("No $label installed", color = ZincFg, fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
                    Spacer(Modifier.height(6.dp))
                    Text("Install $label directly from the Browse tab.", color = ZincMuted, fontSize = 13.sp)
                    Spacer(Modifier.height(10.dp))
                    Button(
                        onClick = onOpenBrowse,
                        shape = OxideButtonShape,
                        colors = ButtonDefaults.buttonColors(containerColor = OxideGreen, contentColor = OxidePrimaryFg),
                    ) {
                        Text("Open Browse", fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        } else {
            LazyColumn(
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(items, key = { it.path }) { item ->
                    OxideCard {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(item.name, color = ZincFg, fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
                                Spacer(Modifier.height(2.dp))
                                StatusBadge(
                                    text = if (item.enabled) "Enabled" else "Disabled",
                                    dotColor = if (item.enabled) OxideSuccess else ZincMuted,
                                )
                            }
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Switch(
                                    checked = item.enabled,
                                    onCheckedChange = {
                                        scope.launch {
                                            OxideRepo.toggleContent(item.path)
                                                .onSuccess { reload() }
                                                .onFailure { onMessage("Error: ${it.message}") }
                                        }
                                    },
                                )
                                IconButton(
                                    onClick = {
                                        scope.launch {
                                            OxideRepo.deleteContent(item.path)
                                                .onSuccess {
                                                    onMessage("Deleted ${item.filename}")
                                                    reload()
                                                }
                                                .onFailure { onMessage("Error: ${it.message}") }
                                        }
                                    }
                                ) {
                                    Icon(Icons.Default.Delete, contentDescription = "Delete", tint = OxideRed)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun InstanceBrowseTab(
    dataDir: String,
    inst: AndroidInstance,
    onMessage: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val isVanilla = inst.loader.equals("Vanilla", ignoreCase = true)
    val contentOptions = remember(isVanilla) {
        if (isVanilla) {
            listOf("resourcepack" to "Packs", "shader" to "Shaders")
        } else {
            listOf("mod" to "Mods", "resourcepack" to "Packs", "shader" to "Shaders")
        }
    }
    var contentType by remember(inst.id, isVanilla) {
        mutableStateOf(if (isVanilla) "resourcepack" else "mod")
    }
    var query by remember { mutableStateOf("") }
    var searching by remember { mutableStateOf(false) }
    var installingId by remember { mutableStateOf<String?>(null) }
    var results by remember { mutableStateOf<List<ModrinthHitItem>>(emptyList()) }

    fun runSearch() {
        scope.launch {
            searching = true
            OxideRepo.searchModrinth(
                kind = contentType,
                query = query,
                mcVersion = inst.mcVersion,
                loader = inst.loader,
            )
                .onSuccess { results = it }
                .onFailure { onMessage("Search error: ${it.message}") }
            searching = false
        }
    }

    LaunchedEffect(inst.id, contentType) { runSearch() }

    Column(modifier = Modifier.fillMaxSize()) {
        Column(modifier = Modifier.padding(horizontal = 16.dp)) {
            SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
                contentOptions.forEachIndexed { idx, (k, label) ->
                    SegmentedButton(
                        selected = contentType == k,
                        onClick = { contentType = k },
                        shape = SegmentedButtonDefaults.itemShape(idx, contentOptions.size),
                        colors = SegmentedButtonDefaults.colors(
                            activeContainerColor = OxideGreen.copy(alpha = 0.16f),
                            activeContentColor = OxideGreen,
                            inactiveContainerColor = ZincCard,
                            inactiveContentColor = ZincMuted,
                            activeBorderColor = OxideGreen,
                            inactiveBorderColor = ZincBorder,
                        ),
                        label = { Text(label, fontSize = 12.sp) },
                    )
                }
            }
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = { Text("Search Modrinth...") },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
                Button(
                    onClick = { runSearch() },
                    shape = OxideButtonShape,
                    colors = ButtonDefaults.buttonColors(containerColor = OxideGreen, contentColor = OxidePrimaryFg),
                ) {
                    Icon(Icons.Default.Search, contentDescription = "Search")
                }
            }
        }

        Spacer(Modifier.height(6.dp))

        if (searching) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator(color = OxideGreen)
            }
        } else {
            LazyColumn(
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(results, key = { it.projectId }) { hit ->
                    val isInstalling = installingId == hit.projectId
                    OxideCard {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            ModIconThumbnail(url = hit.iconUrl)
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = hit.title,
                                    color = ZincFg,
                                    fontWeight = FontWeight.SemiBold,
                                    fontSize = 15.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = "by ${hit.author} • ${formatDownloads(hit.downloads)}",
                                    color = ZincMuted,
                                    fontSize = 11.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Button(
                                onClick = {
                                    installingId = hit.projectId
                                    scope.launch {
                                        OxideRepo.installModrinth(dataDir, inst.id, contentType, hit.projectId)
                                            .onSuccess { files -> onMessage("Installed ${files.joinToString(", ")}") }
                                            .onFailure { onMessage("Install failed: ${it.message}") }
                                        installingId = null
                                    }
                                },
                                enabled = installingId == null,
                                shape = OxideButtonShape,
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
                                colors = ButtonDefaults.buttonColors(containerColor = OxideGreen, contentColor = OxidePrimaryFg),
                            ) {
                                if (isInstalling) {
                                    CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp, color = OxidePrimaryFg)
                                } else {
                                    Icon(Icons.Default.Download, contentDescription = null, modifier = Modifier.size(16.dp))
                                    Spacer(Modifier.width(4.dp))
                                    Text("Install", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                                }
                            }
                        }
                        if (hit.description.isNotBlank()) {
                            Spacer(Modifier.height(6.dp))
                            Text(
                                text = hit.description,
                                color = ZincMuted,
                                fontSize = 12.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun InstanceConsoleTab(dataDir: String) {
    val logFile = remember(dataDir) { File(dataDir, "logs/latest-android.log") }
    var text by remember {
        mutableStateOf(
            if (logFile.isFile) {
                runCatching { logFile.readLines().takeLast(120).joinToString("\n") }
                    .getOrDefault("")
            } else {
                "No Android game log yet."
            }
        )
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp, vertical = 6.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(
                shape = OxideButtonShape,
                onClick = {
                    text = if (logFile.isFile) {
                        runCatching { logFile.readLines().takeLast(120).joinToString("\n") }
                            .getOrDefault("")
                    } else {
                        "No Android game log yet."
                    }
                }
            ) {
                Text("Refresh", color = ZincFg)
            }
            OutlinedButton(
                shape = OxideButtonShape,
                onClick = {
                    if (logFile.isFile) logFile.writeText("")
                    text = ""
                }
            ) {
                Text("Clear", color = ZincFg)
            }
        }
        Spacer(Modifier.height(8.dp))
        Surface(
            color = ZincCardAlt,
            shape = RoundedCornerShape(10.dp),
            border = BorderStroke(1.dp, ZincBorder),
            modifier = Modifier.fillMaxSize(),
        ) {
            Text(
                text = text,
                color = ZincFg,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier
                    .padding(12.dp)
                    .verticalScroll(rememberScrollState()),
            )
        }
    }
}
