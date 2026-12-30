package com.oxide.launcher.ui.screens

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.oxide.launcher.R
import com.oxide.launcher.bridge.AccountTexturesResult
import com.oxide.launcher.bridge.AccountsState
import com.oxide.launcher.bridge.AndroidAccount
import com.oxide.launcher.bridge.DeviceCodeState
import com.oxide.launcher.bridge.OxideRepo
import com.oxide.launcher.ui.components.SkinViewerCard
import com.oxide.launcher.ui.theme.BadgeChip
import com.oxide.launcher.ui.theme.OxideAmber
import com.oxide.launcher.ui.theme.OxideBlue
import com.oxide.launcher.ui.theme.OxideBorderHover
import com.oxide.launcher.ui.theme.OxideCard
import com.oxide.launcher.ui.theme.OxideGreen
import com.oxide.launcher.ui.theme.OxidePrimaryFg
import com.oxide.launcher.ui.theme.OxideRed
import com.oxide.launcher.ui.theme.OxideSuccess
import com.oxide.launcher.ui.theme.StatusBadge
import com.oxide.launcher.ui.theme.ZincBorder
import com.oxide.launcher.ui.theme.ZincFg
import com.oxide.launcher.ui.theme.ZincMuted
import com.oxide.launcher.ui.theme.oxideFilterChipColors
import kotlinx.coroutines.launch
import java.io.File

private fun providerLabel(acc: AndroidAccount): String {
    return when (acc.provider) {
        "Official" -> "Microsoft"
        "Offline" -> "Offline"
        "Yggdrasil" -> {
            val lower = acc.apiUrl?.lowercase().orEmpty()
            when {
                "ely.by" in lower -> "Ely.by"
                "littleskin" in lower -> "LittleSkin"
                else -> "Yggdrasil"
            }
        }
        else -> acc.provider
    }
}

private fun customHostOnly(apiUrl: String?): String? {
    val raw = apiUrl?.trim().orEmpty()
    if (raw.isEmpty()) return null
    val lower = raw.lowercase()
    if ("ely.by" in lower || "littleskin" in lower) return null
    return raw.removePrefix("https://").removePrefix("http://").substringBefore('/')
}

@Composable
fun AccountsScreen(
    dataDir: String,
    accountsState: AccountsState,
    onAccountsChanged: (AccountsState) -> Unit,
    onMessage: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var showAddDialog by remember { mutableStateOf(false) }
    var previewAccountId by remember { mutableStateOf<String?>(null) }
    val texturesMap = remember { mutableStateMapOf<String, AccountTexturesResult>() }

    val activePreviewId = previewAccountId
        ?.takeIf { id -> accountsState.accounts.any { it.id == id } }
        ?: accountsState.activeAccountId
        ?: accountsState.accounts.firstOrNull()?.id

    LaunchedEffect(accountsState.accounts) {
        accountsState.accounts.forEach { acc ->
            if (acc.provider != "Offline" && !texturesMap.containsKey(acc.id)) {
                OxideRepo.fetchAccountTextures(dataDir, acc.id, forceRefresh = false)
                    .onSuccess { tex -> texturesMap[acc.id] = tex }
            }
        }
    }

    val previewAcc = accountsState.accounts.find { it.id == activePreviewId }
    val previewTex = previewAcc?.let { texturesMap[it.id] }
    val effectiveCapePath = previewAcc?.customCapePath ?: previewTex?.capePath

    val capePicker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        val acc = previewAcc ?: return@rememberLauncherForActivityResult
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            val skinsDir = File(dataDir, "meta/skins").apply { mkdirs() }
            val destFile = File(skinsDir, "${acc.id}_custom_cape.png")
            val copied = runCatching {
                context.contentResolver.openInputStream(uri)?.use { input ->
                    destFile.outputStream().use { output -> input.copyTo(output) }
                } ?: error("Cannot open cape PNG")
            }
            copied.onSuccess {
                OxideRepo.setCustomCape(dataDir, acc.id, destFile.absolutePath)
                    .onSuccess {
                        onAccountsChanged(it)
                        onMessage("Custom cape applied to ${acc.username}")
                    }
                    .onFailure { onMessage("Error: ${it.message}") }
            }.onFailure {
                onMessage("Failed to import cape: ${it.message}")
            }
        }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text("Accounts", color = ZincFg, fontSize = 22.sp, fontWeight = FontWeight.Bold)
                    Text("${accountsState.accounts.size} saved", color = ZincMuted, fontSize = 12.sp)
                }
                Button(
                    onClick = { showAddDialog = true },
                    colors = ButtonDefaults.buttonColors(containerColor = OxideGreen, contentColor = OxidePrimaryFg),
                ) {
                    Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Add Account", fontWeight = FontWeight.SemiBold)
                }
            }
        }

        // 3D Skin Viewer matching desktop
        item {
            SkinViewerCard(
                username = previewAcc?.username ?: "Steve",
                skinPath = previewTex?.skinPath,
                capePath = effectiveCapePath,
                slim = previewTex?.slim ?: false,
                hasCustomCape = previewAcc?.customCapePath != null,
                canEditCape = previewAcc != null,
                onUploadCape = { capePicker.launch(arrayOf("image/png")) },
                onClearCape = {
                    val acc = previewAcc ?: return@SkinViewerCard
                    scope.launch {
                        OxideRepo.setCustomCape(dataDir, acc.id, "")
                            .onSuccess {
                                onAccountsChanged(it)
                                onMessage("Cleared custom cape")
                            }
                            .onFailure { onMessage("Error: ${it.message}") }
                    }
                },
            )
        }

        if (accountsState.accounts.isEmpty()) {
            item {
                OxideCard {
                    Text("No accounts added yet.", color = ZincMuted, fontSize = 13.sp)
                }
            }
        } else {
            item {
                Text("Saved", color = ZincMuted, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            }

            items(accountsState.accounts, key = { it.id }) { acc ->
                val isActive = acc.id == accountsState.activeAccountId
                val isPreviewing = acc.id == activePreviewId
                val tex = texturesMap[acc.id]

                OxideCard(
                    borderColor = if (isActive) OxideBorderHover else ZincBorder,
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier.weight(1f),
                        ) {
                            AccountHeadIcon(headPath = tex?.headPath)
                            Spacer(Modifier.width(10.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Text(acc.username, color = ZincFg, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                                    val badgeColor = when (acc.provider) {
                                        "Official" -> OxideBlue
                                        "Yggdrasil" -> OxideAmber
                                        else -> ZincMuted
                                    }
                                    BadgeChip(providerLabel(acc), badgeColor)
                                    if (acc.customCapePath != null) {
                                        BadgeChip("Cape", OxideBlue)
                                    }
                                }
                                customHostOnly(acc.apiUrl)?.let { host ->
                                    Text(host, color = ZincMuted, fontSize = 11.sp)
                                }
                            }
                        }

                        if (isActive) {
                            StatusBadge("Active", OxideSuccess)
                        } else {
                            OutlinedButton(
                                onClick = {
                                    scope.launch {
                                        OxideRepo.setActiveAccount(dataDir, acc.id)
                                            .onSuccess {
                                                previewAccountId = acc.id
                                                onAccountsChanged(it)
                                                onMessage("Active: ${acc.username}")
                                            }
                                            .onFailure { onMessage("Error: ${it.message}") }
                                    }
                                },
                            ) {
                                Text("Use", color = ZincFg, fontSize = 12.sp)
                            }
                        }
                    }

                    Spacer(Modifier.height(10.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box {
                            if (accountsState.accounts.size > 1) {
                                if (isPreviewing) {
                                    BadgeChip("Viewing", OxideBlue)
                                } else {
                                    OutlinedButton(onClick = { previewAccountId = acc.id }) {
                                        Text("Preview", color = ZincFg, fontSize = 12.sp)
                                    }
                                }
                            }
                        }

                        Row(verticalAlignment = Alignment.CenterVertically) {
                            if (acc.provider != "Offline") {
                                IconButton(
                                    onClick = {
                                        scope.launch {
                                            OxideRepo.fetchAccountTextures(dataDir, acc.id, forceRefresh = true)
                                                .onSuccess { refreshed ->
                                                    texturesMap[acc.id] = refreshed
                                                    onMessage("Refreshed ${acc.username} skin")
                                                }
                                                .onFailure { onMessage("Refresh failed: ${it.message}") }
                                        }
                                    }
                                ) {
                                    Icon(Icons.Default.Refresh, contentDescription = "Refresh", tint = ZincMuted)
                                }
                            }
                            IconButton(
                                onClick = {
                                    scope.launch {
                                        OxideRepo.deleteAccount(dataDir, acc.id)
                                            .onSuccess {
                                                texturesMap.remove(acc.id)
                                                onAccountsChanged(it)
                                                onMessage("Removed ${acc.username}")
                                            }
                                            .onFailure { onMessage("Error: ${it.message}") }
                                    }
                                }
                            ) {
                                Icon(Icons.Default.Delete, contentDescription = "Remove", tint = OxideRed)
                            }
                        }
                    }
                }
            }
        }
    }

    if (showAddDialog) {
        AddAccountDialog(
            dataDir = dataDir,
            onDismiss = { showAddDialog = false },
            onAdded = { state ->
                showAddDialog = false
                onAccountsChanged(state)
                onMessage("Account added")
            },
            onError = { onMessage("Error: $it") },
        )
    }
}

@Composable
private fun AccountHeadIcon(headPath: String?) {
    val context = LocalContext.current
    val bmp = remember(headPath) {
        headPath?.let { runCatching { BitmapFactory.decodeFile(it) }.getOrNull() }
            ?: BitmapFactory.decodeResource(context.resources, R.drawable.head_steve)
    }
    Surface(
        shape = RoundedCornerShape(6.dp),
        border = BorderStroke(1.dp, ZincBorder),
    ) {
        Image(
            bitmap = bmp.asImageBitmap(),
            contentDescription = "Account Head",
            filterQuality = FilterQuality.None,
            modifier = Modifier
                .size(36.dp)
                .clip(RoundedCornerShape(6.dp)),
        )
    }
}

@Composable
private fun AddAccountDialog(
    dataDir: String,
    onDismiss: () -> Unit,
    onAdded: (AccountsState) -> Unit,
    onError: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var mode by remember { mutableStateOf("Microsoft") }

    var offlineUsername by remember { mutableStateOf("") }

    var yggPreset by remember { mutableStateOf("Ely.by") }
    var yggUrl by remember { mutableStateOf("https://authserver.ely.by/api/authlib-injector") }
    var yggUser by remember { mutableStateOf("") }
    var yggPass by remember { mutableStateOf("") }

    var msCode by remember { mutableStateOf<DeviceCodeState?>(null) }
    var busy by remember { mutableStateOf(false) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Add Account") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("Microsoft", "Third-Party", "Offline").forEach { m ->
                        FilterChip(
                            selected = mode == m,
                            onClick = { mode = m },
                            colors = oxideFilterChipColors(),
                            label = { Text(m, fontSize = 11.sp) },
                        )
                    }
                }

                when (mode) {
                    "Offline" -> {
                        OutlinedTextField(
                            value = offlineUsername,
                            onValueChange = { offlineUsername = it },
                            label = { Text("Username") },
                            placeholder = { Text("Player") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }

                    "Microsoft" -> {
                        if (msCode == null) {
                            Text(
                                "Sign in with your official Microsoft / Xbox Live account that owns Minecraft: Java Edition.",
                                color = ZincMuted,
                                fontSize = 13.sp,
                            )
                        } else {
                            val code = msCode!!
                            OxideCard {
                                Text("Enter this code in your browser:", color = ZincMuted, fontSize = 12.sp)
                                Text(
                                    text = code.userCode,
                                    color = OxideBlue,
                                    fontSize = 22.sp,
                                    fontWeight = FontWeight.Bold,
                                    fontFamily = FontFamily.Monospace,
                                )
                                Spacer(Modifier.height(6.dp))
                                OutlinedButton(
                                    onClick = {
                                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                                        cm.setPrimaryClip(ClipData.newPlainText("Oxide MS Code", code.userCode))
                                        context.startActivity(
                                            Intent(Intent.ACTION_VIEW, Uri.parse(code.verificationUri))
                                        )
                                    }
                                ) {
                                    Text("Copy Code & Open Browser", color = ZincFg)
                                }
                            }
                        }
                    }

                    "Third-Party" -> {
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            listOf(
                                "Ely.by" to "https://authserver.ely.by/api/authlib-injector",
                                "LittleSkin" to "https://littleskin.cn/api/yggdrasil",
                                "Custom" to "",
                            ).forEach { (label, url) ->
                                FilterChip(
                                    selected = yggPreset == label,
                                    onClick = {
                                        yggPreset = label
                                        yggUrl = url
                                    },
                                    colors = oxideFilterChipColors(),
                                    label = { Text(label, fontSize = 11.sp) },
                                )
                            }
                        }
                        // Hide URL input for built-in presets (Ely.by / LittleSkin), show only for Custom
                        if (yggPreset == "Custom") {
                            OutlinedTextField(
                                value = yggUrl,
                                onValueChange = { yggUrl = it },
                                label = { Text("Auth Server URL") },
                                placeholder = { Text("https://...") },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                        OutlinedTextField(
                            value = yggUser,
                            onValueChange = { yggUser = it },
                            label = { Text("Username or Email") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        OutlinedTextField(
                            value = yggPass,
                            onValueChange = { yggPass = it },
                            label = { Text("Password") },
                            visualTransformation = PasswordVisualTransformation(),
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        },
        confirmButton = {
            Button(
                enabled = !busy,
                onClick = {
                    busy = true
                    scope.launch {
                        when (mode) {
                            "Offline" -> {
                                OxideRepo.addOfflineAccount(dataDir, offlineUsername)
                                    .onSuccess(onAdded)
                                    .onFailure { onError(it.message ?: "Failed") }
                            }

                            "Third-Party" -> {
                                OxideRepo.loginYggdrasil(dataDir, yggUrl, yggUser, yggPass)
                                    .onSuccess(onAdded)
                                    .onFailure { onError(it.message ?: "Login failed") }
                            }

                            "Microsoft" -> {
                                if (msCode == null) {
                                    OxideRepo.requestMicrosoftDeviceCode()
                                        .onSuccess { info ->
                                            msCode = info
                                            busy = false
                                            scope.launch {
                                                OxideRepo.pollMicrosoftLogin(dataDir, info)
                                                    .onSuccess(onAdded)
                                                    .onFailure { onError(it.message ?: "Microsoft login failed") }
                                            }
                                        }
                                        .onFailure {
                                            onError(it.message ?: "Failed to start Microsoft login")
                                            busy = false
                                        }
                                    return@launch
                                }
                            }
                        }
                        busy = false
                    }
                },
                colors = ButtonDefaults.buttonColors(containerColor = OxideGreen, contentColor = OxidePrimaryFg),
            ) {
                if (busy) {
                    CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp, color = OxidePrimaryFg)
                } else {
                    Text(if (mode == "Microsoft" && msCode == null) "Sign in with Microsoft" else "Confirm")
                }
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel") }
        },
    )
}
