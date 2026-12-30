package com.oxide.launcher

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.lifecycle.lifecycleScope
import com.oxide.launcher.bridge.AccountsState
import com.oxide.launcher.bridge.AndroidInstance
import com.oxide.launcher.bridge.OxideBridge
import com.oxide.launcher.bridge.OxideRepo
import com.oxide.launcher.bridge.StorageInitResult
import com.oxide.launcher.ui.screens.AccountsScreen
import com.oxide.launcher.ui.screens.InstancesScreen
import com.oxide.launcher.ui.screens.SettingsScreen
import com.oxide.launcher.ui.theme.OxideCard
import com.oxide.launcher.ui.theme.OxideGreen
import com.oxide.launcher.ui.theme.OxidePrimaryFg
import com.oxide.launcher.ui.theme.OxideSidebarBg
import com.oxide.launcher.ui.theme.OxideTheme
import com.oxide.launcher.ui.theme.ZincBg
import com.oxide.launcher.ui.theme.ZincFg
import com.oxide.launcher.ui.theme.ZincMuted
import com.oxide.launcher.ui.theme.oxideNavBarItemColors
import kotlinx.coroutines.launch
import java.io.File

class MainActivity : ComponentActivity() {
    private var hasStoragePermission by mutableStateOf(false)
    private var dataDir by mutableStateOf("/storage/emulated/0/oxide-data")
    private var storageStatus by mutableStateOf<StorageInitResult?>(null)
    private var instances by mutableStateOf<List<AndroidInstance>>(emptyList())
    private var accountsState by mutableStateOf(AccountsState(null, emptyList()))
    private var initError by mutableStateOf<String?>(null)

    private val legacyStorageLauncher = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions()
    ) {
        refreshAll()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        refreshAll()

        setContent {
            OxideTheme {
                if (!hasStoragePermission) {
                    PermissionGateScreen(
                        dataDir = dataDir,
                        error = initError,
                        onGrantPermission = { requestStorageAccess() },
                    )
                } else {
                    OxideMainScaffold(
                        dataDir = dataDir,
                        storageStatus = storageStatus,
                        instances = instances,
                        accountsState = accountsState,
                        onRefresh = { refreshAll() },
                        onAccountsChanged = { accountsState = it },
                    )
                }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        refreshAll()
    }

    private fun checkStoragePermission(): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            val read = ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.READ_EXTERNAL_STORAGE
            ) == PackageManager.PERMISSION_GRANTED
            val write = if (Build.VERSION.SDK_INT <= Build.VERSION_CODES.P) {
                ContextCompat.checkSelfPermission(
                    this,
                    Manifest.permission.WRITE_EXTERNAL_STORAGE
                ) == PackageManager.PERMISSION_GRANTED
            } else {
                true
            }
            read && write
        }
    }

    private fun requestStorageAccess() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val intent = Intent(
                Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                Uri.parse("package:$packageName")
            )
            startActivity(intent)
        } else {
            legacyStorageLauncher.launch(
                arrayOf(
                    Manifest.permission.READ_EXTERNAL_STORAGE,
                    Manifest.permission.WRITE_EXTERNAL_STORAGE,
                )
            )
        }
    }

    private fun refreshAll() {
        val defaultDir = runCatching { OxideBridge.nativeDefaultDataDir() }
            .getOrDefault("/storage/emulated/0/oxide-data")
        dataDir = defaultDir
        val internalRuntimeDir = File(filesDir, "runtimes").absolutePath

        hasStoragePermission = checkStoragePermission()
        if (!hasStoragePermission) return

        lifecycleScope.launch {
            OxideRepo.initStorage(defaultDir, internalRuntimeDir)
                .onSuccess { res ->
                    storageStatus = res
                    initError = null
                }
                .onFailure { err ->
                    initError = err.message
                }

            OxideRepo.listInstances(defaultDir)
                .onSuccess { instances = it }

            OxideRepo.listAccounts(defaultDir)
                .onSuccess { accountsState = it }
        }
    }
}

@Composable
private fun PermissionGateScreen(
    dataDir: String,
    error: String?,
    onGrantPermission: () -> Unit,
) {
    Box(
        modifier = Modifier
            .fillMaxSize()
            .padding(20.dp),
        contentAlignment = Alignment.Center,
    ) {
        OxideCard {
            Text("Oxide Launcher", color = ZincFg, fontSize = 22.sp, fontWeight = FontWeight.Bold)
            Spacer(Modifier.height(6.dp))
            Text("All Files Access Required", color = OxideGreen, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(8.dp))
            Text(
                text = "Oxide stores Minecraft instances, mods, assets, and config.json in $dataDir so they stay accessible.",
                color = ZincMuted,
                fontSize = 13.sp,
            )
            if (error != null) {
                Spacer(Modifier.height(8.dp))
                Text(error, color = Color(0xFFEF4444), fontSize = 12.sp)
            }
            Spacer(Modifier.height(14.dp))
            Button(
                onClick = onGrantPermission,
                colors = ButtonDefaults.buttonColors(containerColor = OxideGreen, contentColor = OxidePrimaryFg),
            ) {
                Text("Grant Storage Access", fontWeight = FontWeight.SemiBold)
            }
        }
    }
}

@Composable
private fun OxideMainScaffold(
    dataDir: String,
    storageStatus: StorageInitResult?,
    instances: List<AndroidInstance>,
    accountsState: AccountsState,
    onRefresh: () -> Unit,
    onAccountsChanged: (AccountsState) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    var selectedTab by remember { mutableIntStateOf(0) }

    fun showMessage(msg: String) {
        scope.launch {
            snackbarHostState.showSnackbar(msg)
        }
    }

    Scaffold(
        containerColor = ZincBg,
        snackbarHost = { SnackbarHost(snackbarHostState) },
        bottomBar = {
            NavigationBar(containerColor = OxideSidebarBg) {
                val navColors = oxideNavBarItemColors()
                NavigationBarItem(
                    selected = selectedTab == 0,
                    onClick = { selectedTab = 0 },
                    colors = navColors,
                    icon = { Icon(Icons.Default.Folder, contentDescription = "Instances") },
                    label = { Text("Instances") },
                )
                NavigationBarItem(
                    selected = selectedTab == 1,
                    onClick = { selectedTab = 1 },
                    colors = navColors,
                    icon = { Icon(Icons.Default.Person, contentDescription = "Accounts") },
                    label = { Text("Accounts") },
                )
                NavigationBarItem(
                    selected = selectedTab == 2,
                    onClick = { selectedTab = 2 },
                    colors = navColors,
                    icon = { Icon(Icons.Default.Settings, contentDescription = "Settings") },
                    label = { Text("Settings") },
                )
            }
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
            verticalArrangement = Arrangement.Top,
        ) {
            when (selectedTab) {
                0 -> InstancesScreen(
                    dataDir = dataDir,
                    activeAccountId = accountsState.activeAccountId,
                    instances = instances,
                    onRefresh = onRefresh,
                    onMessage = ::showMessage,
                )

                1 -> AccountsScreen(
                    dataDir = dataDir,
                    accountsState = accountsState,
                    onAccountsChanged = onAccountsChanged,
                    onMessage = ::showMessage,
                )

                2 -> SettingsScreen(
                    dataDir = dataDir,
                    storageStatus = storageStatus,
                    onReinitStorage = {
                        onRefresh()
                        showMessage("Storage re-checked")
                    },
                    onMessage = ::showMessage,
                )
            }
        }
    }
}
