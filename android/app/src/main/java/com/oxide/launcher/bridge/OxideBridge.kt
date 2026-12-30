package com.oxide.launcher.bridge

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

data class StorageInitResult(
    val version: String,
    val dataDir: String,
    val runtimeDir: String,
    val accountsCount: Int,
    val instancesCount: Int,
)

data class AndroidInstance(
    val id: String,
    val name: String,
    val mcVersion: String,
    val loader: String,
    val loaderVersion: String?,
    val ramMb: Int?,
    val createdAt: String,
)

data class AndroidAccount(
    val id: String,
    val username: String,
    val uuid: String,
    val provider: String,
    val apiUrl: String? = null,
    val customCapePath: String? = null,
)

data class AccountsState(
    val activeAccountId: String?,
    val accounts: List<AndroidAccount>,
)

data class AndroidConfig(
    val dataDir: String,
    val runtimeDir: String?,
    val defaultRamMb: Int,
    val maxConcurrentDownloads: Int,
    val jvmPreset: String,
    val customJvmArgs: String,
)

data class McVersionItem(
    val id: String,
    val entryType: String,
)

data class ModrinthHitItem(
    val projectId: String,
    val slug: String,
    val title: String,
    val description: String,
    val downloads: Long,
    val author: String,
    val iconUrl: String? = null,
)

data class InstalledContentItem(
    val filename: String,
    val path: String,
    val enabled: Boolean,
    val name: String,
)

data class DeviceCodeState(
    val deviceCode: String,
    val userCode: String,
    val verificationUri: String,
    val expiresIn: Long,
    val interval: Long,
)

data class AndroidLaunchSpec(
    val mainClass: String,
    val jvmArgs: List<String>,
    val gameArgs: List<String>,
    val gameDir: String,
    val nativesDir: String,
    val mcVersion: String,
    val requiredJavaMajor: Int,
)

data class AccountTexturesResult(
    val headPath: String?,
    val skinPath: String?,
    val capePath: String?,
    val slim: Boolean,
)

data class InstalledJreResult(
    val name: String,
    val path: String,
    val majorVersion: Int,
    val hasLibJli: Boolean,
)

data class DownloadProgressState(
    val active: Boolean = false,
    val stage: String = "",
    val current: Long = 0,
    val total: Long = 0,
    val fraction: Float = 0f,
)

object OxideBridge {
    init {
        System.loadLibrary("oxide_android")
    }

    external fun nativeVersion(): String
    external fun nativeDefaultDataDir(): String
    external fun nativeInitStorage(dataDir: String, internalRuntimeDir: String): String
    external fun nativeGetConfig(dataDir: String): String
    external fun nativeUpdateSettings(
        dataDir: String,
        defaultRamMb: Int,
        maxDownloads: Int,
        jvmPreset: String,
        customJvmArgs: String,
    ): String

    external fun nativeListAccounts(dataDir: String): String
    external fun nativeAddOfflineAccount(dataDir: String, username: String): String
    external fun nativeLoginYggdrasil(
        dataDir: String,
        apiUrl: String,
        username: String,
        password: String,
    ): String

    external fun nativeRequestMicrosoftDeviceCode(): String
    external fun nativePollMicrosoftLogin(
        dataDir: String,
        deviceCode: String,
        userCode: String,
        verificationUri: String,
        expiresIn: Long,
        interval: Long,
    ): String

    external fun nativeSetActiveAccount(dataDir: String, accountId: String): String
    external fun nativeDeleteAccount(dataDir: String, accountId: String): String
    external fun nativeSetCustomCape(
        dataDir: String,
        accountId: String,
        capePath: String,
    ): String
    external fun nativeFetchAccountTextures(
        dataDir: String,
        accountId: String,
        forceRefresh: Boolean,
    ): String

    external fun nativeListInstances(dataDir: String): String
    external fun nativeGetProgress(): String
    external fun nativeFetchMcVersions(includeSnapshots: Boolean): String
    external fun nativeFetchLoaderVersions(loader: String, mcVersion: String): String
    external fun nativeCreateInstance(
        dataDir: String,
        name: String,
        mcVersion: String,
        loader: String,
        loaderVersion: String,
    ): String

    external fun nativeDeleteInstance(dataDir: String, instanceId: String): String
    external fun nativeDownloadInstanceFiles(dataDir: String, instanceId: String): String

    external fun nativeSearchModrinth(
        kind: String,
        query: String,
        mcVersion: String,
        loader: String,
        offset: Int,
        limit: Int,
    ): String

    external fun nativeInstallModrinth(
        dataDir: String,
        instanceId: String,
        kind: String,
        projectId: String,
    ): String

    external fun nativeListInstalledContent(
        dataDir: String,
        instanceId: String,
        kind: String,
    ): String

    external fun nativeToggleContent(filePath: String): String
    external fun nativeDeleteContent(filePath: String): String

    external fun nativePrepareLaunch(
        dataDir: String,
        instanceId: String,
        accountId: String,
        width: Int,
        height: Int,
        rendererLib: String,
        androidNativesDir: String,
        javaMajor: Int,
    ): String

    external fun nativeInstallAndroidJreArchive(
        archivePath: String,
        destRoot: String,
        name: String,
    ): String

    external fun nativeDownloadAndroidJre(
        major: Int,
        destRoot: String,
    ): String
}

object OxideRepo {
    private fun unwrapObject(raw: String): Result<JSONObject> = runCatching {
        val root = JSONObject(raw)
        if (!root.optBoolean("ok", false)) {
            error(root.optString("error", "Unknown error"))
        }
        root.getJSONObject("data")
    }

    private fun unwrapArray(raw: String): Result<JSONArray> = runCatching {
        val root = JSONObject(raw)
        if (!root.optBoolean("ok", false)) {
            error(root.optString("error", "Unknown error"))
        }
        root.getJSONArray("data")
    }

    private fun unwrapMessage(raw: String): Result<String> = runCatching {
        val root = JSONObject(raw)
        if (!root.optBoolean("ok", false)) {
            error(root.optString("error", "Unknown error"))
        }
        val data = root.opt("data")
        when (data) {
            is JSONObject -> data.optString("message", "Done")
            else -> data?.toString() ?: "Done"
        }
    }

    suspend fun initStorage(dataDir: String, runtimeDir: String): Result<StorageInitResult> =
        withContext(Dispatchers.IO) {
            unwrapObject(OxideBridge.nativeInitStorage(dataDir, runtimeDir)).map { d ->
                StorageInitResult(
                    version = d.optString("version", "0.3.0"),
                    dataDir = d.optString("data_dir", dataDir),
                    runtimeDir = d.optString("runtime_dir", runtimeDir),
                    accountsCount = d.optInt("accounts_count", 0),
                    instancesCount = d.optInt("instances_count", 0),
                )
            }
        }

    suspend fun getConfig(dataDir: String): Result<AndroidConfig> =
        withContext(Dispatchers.IO) {
            unwrapObject(OxideBridge.nativeGetConfig(dataDir)).map { d ->
                AndroidConfig(
                    dataDir = d.optString("data_dir", dataDir),
                    runtimeDir = d.optString("runtime_dir").takeIf { it.isNotBlank() && it != "null" },
                    defaultRamMb = d.optInt("default_ram_mb", 2048),
                    maxConcurrentDownloads = d.optInt("max_concurrent_downloads", 8),
                    jvmPreset = d.optString("jvm_preset", "OptimizedG1"),
                    customJvmArgs = d.optString("custom_jvm_args", ""),
                )
            }
        }

    suspend fun updateSettings(
        dataDir: String,
        defaultRamMb: Int,
        maxDownloads: Int,
        jvmPreset: String,
        customJvmArgs: String,
    ): Result<AndroidConfig> = withContext(Dispatchers.IO) {
        unwrapObject(
            OxideBridge.nativeUpdateSettings(
                dataDir,
                defaultRamMb,
                maxDownloads,
                jvmPreset,
                customJvmArgs,
            )
        ).map { d ->
            AndroidConfig(
                dataDir = d.optString("data_dir", dataDir),
                runtimeDir = d.optString("runtime_dir").takeIf { it.isNotBlank() && it != "null" },
                defaultRamMb = d.optInt("default_ram_mb", defaultRamMb),
                maxConcurrentDownloads = d.optInt("max_concurrent_downloads", maxDownloads),
                jvmPreset = d.optString("jvm_preset", jvmPreset),
                customJvmArgs = d.optString("custom_jvm_args", customJvmArgs),
            )
        }
    }

    suspend fun listInstances(dataDir: String): Result<List<AndroidInstance>> =
        withContext(Dispatchers.IO) {
            unwrapArray(OxideBridge.nativeListInstances(dataDir)).map { arr ->
                buildList {
                    for (i in 0 until arr.length()) {
                        val o = arr.getJSONObject(i)
                        add(
                            AndroidInstance(
                                id = o.optString("id"),
                                name = o.optString("name"),
                                mcVersion = o.optString("mc_version"),
                                loader = o.optString("loader", "Vanilla"),
                                loaderVersion = o.optString("loader_version")
                                    .takeIf { it.isNotBlank() && it != "null" },
                                ramMb = if (o.isNull("ram_mb")) null else o.optInt("ram_mb"),
                                createdAt = o.optString("created_at", ""),
                            )
                        )
                    }
                }
            }
        }

    suspend fun fetchMcVersions(includeSnapshots: Boolean): Result<List<McVersionItem>> =
        withContext(Dispatchers.IO) {
            unwrapArray(OxideBridge.nativeFetchMcVersions(includeSnapshots)).map { arr ->
                buildList {
                    for (i in 0 until arr.length()) {
                        val o = arr.getJSONObject(i)
                        add(
                            McVersionItem(
                                id = o.optString("id"),
                                entryType = o.optString("type", "release"),
                            )
                        )
                    }
                }
            }
        }

    suspend fun fetchLoaderVersions(loader: String, mcVersion: String): Result<List<String>> =
        withContext(Dispatchers.IO) {
            unwrapArray(OxideBridge.nativeFetchLoaderVersions(loader, mcVersion)).map { arr ->
                buildList {
                    for (i in 0 until arr.length()) {
                        add(arr.getString(i))
                    }
                }
            }
        }

    suspend fun createInstance(
        dataDir: String,
        name: String,
        mcVersion: String,
        loader: String,
        loaderVersion: String,
    ): Result<AndroidInstance> = withContext(Dispatchers.IO) {
        unwrapObject(
            OxideBridge.nativeCreateInstance(dataDir, name, mcVersion, loader, loaderVersion)
        ).map { o ->
            AndroidInstance(
                id = o.optString("id"),
                name = o.optString("name"),
                mcVersion = o.optString("mc_version"),
                loader = o.optString("loader", "Vanilla"),
                loaderVersion = o.optString("loader_version")
                    .takeIf { it.isNotBlank() && it != "null" },
                ramMb = if (o.isNull("ram_mb")) null else o.optInt("ram_mb"),
                createdAt = o.optString("created_at", ""),
            )
        }
    }

    suspend fun deleteInstance(dataDir: String, instanceId: String): Result<Unit> =
        withContext(Dispatchers.IO) {
            unwrapMessage(OxideBridge.nativeDeleteInstance(dataDir, instanceId)).map { Unit }
        }

    suspend fun downloadInstanceFiles(dataDir: String, instanceId: String): Result<String> =
        withContext(Dispatchers.IO) {
            unwrapMessage(OxideBridge.nativeDownloadInstanceFiles(dataDir, instanceId))
        }

    private fun parseAccounts(d: JSONObject): AccountsState {
        val activeId = d.optString("active_account_id").takeIf { it.isNotBlank() && it != "null" }
        val arr = d.optJSONArray("accounts") ?: JSONArray()
        val list = buildList {
            for (i in 0 until arr.length()) {
                val o = arr.getJSONObject(i)
                val kindVal = o.opt("kind")
                var provider = "Offline"
                var apiUrl: String? = null
                when (kindVal) {
                    is String -> provider = kindVal
                    is JSONObject -> {
                        when {
                            kindVal.has("Official") -> provider = "Official"
                            kindVal.has("Yggdrasil") -> {
                                provider = "Yggdrasil"
                                apiUrl = kindVal.getJSONObject("Yggdrasil").optString("api_url")
                            }
                        }
                    }
                }
                add(
                    AndroidAccount(
                        id = o.optString("id"),
                        username = o.optString("username"),
                        uuid = o.optString("uuid"),
                        provider = provider,
                        apiUrl = apiUrl,
                        customCapePath = o.optString("custom_cape_path")
                            .takeIf { it.isNotBlank() && it != "null" },
                    )
                )
            }
        }
        return AccountsState(activeAccountId = activeId, accounts = list)
    }

    suspend fun listAccounts(dataDir: String): Result<AccountsState> =
        withContext(Dispatchers.IO) {
            unwrapObject(OxideBridge.nativeListAccounts(dataDir)).map(::parseAccounts)
        }

    suspend fun addOfflineAccount(dataDir: String, username: String): Result<AccountsState> =
        withContext(Dispatchers.IO) {
            unwrapObject(OxideBridge.nativeAddOfflineAccount(dataDir, username)).map(::parseAccounts)
        }

    suspend fun loginYggdrasil(
        dataDir: String,
        apiUrl: String,
        username: String,
        password: String,
    ): Result<AccountsState> = withContext(Dispatchers.IO) {
        unwrapObject(OxideBridge.nativeLoginYggdrasil(dataDir, apiUrl, username, password))
            .map(::parseAccounts)
    }

    suspend fun requestMicrosoftDeviceCode(): Result<DeviceCodeState> =
        withContext(Dispatchers.IO) {
            unwrapObject(OxideBridge.nativeRequestMicrosoftDeviceCode()).map { d ->
                DeviceCodeState(
                    deviceCode = d.getString("device_code"),
                    userCode = d.getString("user_code"),
                    verificationUri = d.getString("verification_uri"),
                    expiresIn = d.optLong("expires_in", 900),
                    interval = d.optLong("interval", 5),
                )
            }
        }

    suspend fun pollMicrosoftLogin(dataDir: String, code: DeviceCodeState): Result<AccountsState> =
        withContext(Dispatchers.IO) {
            unwrapObject(
                OxideBridge.nativePollMicrosoftLogin(
                    dataDir,
                    code.deviceCode,
                    code.userCode,
                    code.verificationUri,
                    code.expiresIn,
                    code.interval,
                )
            ).map(::parseAccounts)
        }

    suspend fun setActiveAccount(dataDir: String, accountId: String): Result<AccountsState> =
        withContext(Dispatchers.IO) {
            unwrapObject(OxideBridge.nativeSetActiveAccount(dataDir, accountId))
                .map(::parseAccounts)
        }

    suspend fun deleteAccount(dataDir: String, accountId: String): Result<AccountsState> =
        withContext(Dispatchers.IO) {
            unwrapObject(OxideBridge.nativeDeleteAccount(dataDir, accountId))
                .map(::parseAccounts)
        }

    suspend fun setCustomCape(
        dataDir: String,
        accountId: String,
        capePath: String,
    ): Result<AccountsState> = withContext(Dispatchers.IO) {
        unwrapObject(OxideBridge.nativeSetCustomCape(dataDir, accountId, capePath))
            .map(::parseAccounts)
    }

    suspend fun fetchAccountTextures(
        dataDir: String,
        accountId: String,
        forceRefresh: Boolean = false,
    ): Result<AccountTexturesResult> = withContext(Dispatchers.IO) {
        unwrapObject(OxideBridge.nativeFetchAccountTextures(dataDir, accountId, forceRefresh))
            .map { d ->
                AccountTexturesResult(
                    headPath = d.optString("head_path").takeIf { it.isNotBlank() && it != "null" },
                    skinPath = d.optString("skin_path").takeIf { it.isNotBlank() && it != "null" },
                    capePath = d.optString("cape_path").takeIf { it.isNotBlank() && it != "null" },
                    slim = d.optBoolean("slim", false),
                )
            }
    }

    suspend fun searchModrinth(
        kind: String,
        query: String,
        mcVersion: String,
        loader: String,
        offset: Int = 0,
        limit: Int = 20,
    ): Result<List<ModrinthHitItem>> = withContext(Dispatchers.IO) {
        unwrapObject(
            OxideBridge.nativeSearchModrinth(kind, query, mcVersion, loader, offset, limit)
        ).map { d ->
            val arr = d.optJSONArray("hits") ?: JSONArray()
            buildList {
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    add(
                        ModrinthHitItem(
                            projectId = o.optString("project_id"),
                            slug = o.optString("slug"),
                            title = o.optString("title"),
                            description = o.optString("description"),
                            downloads = o.optLong("downloads", 0),
                            author = o.optString("author", ""),
                            iconUrl = o.optString("icon_url")
                                .takeIf { it.isNotBlank() && it != "null" },
                        )
                    )
                }
            }
        }
    }

    suspend fun installModrinth(
        dataDir: String,
        instanceId: String,
        kind: String,
        projectId: String,
    ): Result<List<String>> = withContext(Dispatchers.IO) {
        unwrapObject(
            OxideBridge.nativeInstallModrinth(dataDir, instanceId, kind, projectId)
        ).map { d ->
            val arr = d.optJSONArray("installed_files") ?: JSONArray()
            buildList {
                for (i in 0 until arr.length()) add(arr.getString(i))
            }
        }
    }

    suspend fun listInstalledContent(
        dataDir: String,
        instanceId: String,
        kind: String,
    ): Result<List<InstalledContentItem>> = withContext(Dispatchers.IO) {
        unwrapArray(OxideBridge.nativeListInstalledContent(dataDir, instanceId, kind)).map { arr ->
            buildList {
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    add(
                        InstalledContentItem(
                            filename = o.optString("filename"),
                            path = o.optString("path"),
                            enabled = o.optBoolean("enabled", true),
                            name = o.optString("name"),
                        )
                    )
                }
            }
        }
    }

    suspend fun toggleContent(filePath: String): Result<Unit> = withContext(Dispatchers.IO) {
        unwrapMessage(OxideBridge.nativeToggleContent(filePath)).map { Unit }
    }

    suspend fun deleteContent(filePath: String): Result<Unit> = withContext(Dispatchers.IO) {
        unwrapMessage(OxideBridge.nativeDeleteContent(filePath)).map { Unit }
    }

    suspend fun prepareLaunch(
        dataDir: String,
        instanceId: String,
        accountId: String,
        width: Int,
        height: Int,
        rendererLib: String,
        androidNativesDir: String,
        javaMajor: Int,
    ): Result<AndroidLaunchSpec> = withContext(Dispatchers.IO) {
        unwrapObject(
            OxideBridge.nativePrepareLaunch(
                dataDir,
                instanceId,
                accountId,
                width,
                height,
                rendererLib,
                androidNativesDir,
                javaMajor,
            )
        ).map { d ->
            val jvmArr = d.optJSONArray("jvm_args") ?: JSONArray()
            val gameArr = d.optJSONArray("game_args") ?: JSONArray()
            AndroidLaunchSpec(
                mainClass = d.optString("main_class"),
                jvmArgs = buildList { for (i in 0 until jvmArr.length()) add(jvmArr.getString(i)) },
                gameArgs = buildList { for (i in 0 until gameArr.length()) add(gameArr.getString(i)) },
                gameDir = d.optString("game_dir"),
                nativesDir = d.optString("natives_dir"),
                mcVersion = d.optString("mc_version"),
                requiredJavaMajor = d.optInt("required_java_major", 21),
            )
        }
    }

    suspend fun installAndroidJreArchive(
        archivePath: String,
        destRoot: String,
        name: String,
    ): Result<InstalledJreResult> = withContext(Dispatchers.IO) {
        unwrapObject(OxideBridge.nativeInstallAndroidJreArchive(archivePath, destRoot, name)).map { d ->
            InstalledJreResult(
                name = d.optString("name"),
                path = d.optString("path"),
                majorVersion = d.optInt("major_version", 21),
                hasLibJli = d.optBoolean("has_lib_jli", false),
            )
        }
    }

    suspend fun getProgress(): DownloadProgressState = withContext(Dispatchers.IO) {
        unwrapObject(OxideBridge.nativeGetProgress()).map { d ->
            DownloadProgressState(
                active = d.optBoolean("active", false),
                stage = d.optString("stage", ""),
                current = d.optLong("current", 0L),
                total = d.optLong("total", 0L),
                fraction = d.optDouble("fraction", 0.0).toFloat(),
            )
        }.getOrDefault(DownloadProgressState())
    }

    suspend fun downloadAndroidJre(
        major: Int,
        destRoot: String,
    ): Result<InstalledJreResult> = withContext(Dispatchers.IO) {
        unwrapObject(OxideBridge.nativeDownloadAndroidJre(major, destRoot)).map { d ->
            InstalledJreResult(
                name = d.optString("name"),
                path = d.optString("path"),
                majorVersion = d.optInt("major_version", major),
                hasLibJli = d.optBoolean("has_lib_jli", false),
            )
        }
    }
}
