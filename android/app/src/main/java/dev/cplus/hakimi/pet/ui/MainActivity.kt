package dev.cplus.hakimi.pet.ui

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ChatBubbleOutline
import androidx.compose.material.icons.filled.FolderOpen
import androidx.compose.material.icons.filled.Pets
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import dev.cplus.hakimi.pet.BuildConfig
import dev.cplus.hakimi.pet.core.AppLang
import dev.cplus.hakimi.pet.core.AppStrings
import dev.cplus.hakimi.pet.core.HakimiNative
import dev.cplus.hakimi.pet.core.PackInfo
import dev.cplus.hakimi.pet.core.PetConfigSnapshot
import dev.cplus.hakimi.pet.core.PetPreferences
import dev.cplus.hakimi.pet.core.ProviderPreset
import dev.cplus.hakimi.pet.core.UiStrings
import dev.cplus.hakimi.pet.packs.PackImporter
import dev.cplus.hakimi.pet.service.FloatingPetService
import dev.cplus.hakimi.pet.ui.theme.HakimiPetTheme
import dev.cplus.hakimi.pet.update.ApkUpdater
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

class MainActivity : ComponentActivity() {
    companion object {
        const val EXTRA_INITIAL_TAB = "initial_tab"
    }

    private var initialTabState = mutableIntStateOf(0)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        HakimiNative.ensureInitialized(this)
        initialTabState.intValue = intent?.getIntExtra(EXTRA_INITIAL_TAB, 0) ?: 0
        setContent {
            HakimiPetTheme {
                HakimiApp(initialTab = initialTabState.intValue)
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        val tab = intent.getIntExtra(EXTRA_INITIAL_TAB, -1)
        if (tab in 0..3) {
            initialTabState.intValue = tab
        }
    }
}

private data class ChatEntry(
    val isUser: Boolean,
    val mood: String?,
    val title: String,
    val detail: String?,
)

@Composable
private fun HakimiApp(initialTab: Int) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var selectedTab by remember { mutableIntStateOf(initialTab) }
    LaunchedEffect(initialTab) { selectedTab = initialTab }

    var config by remember { mutableStateOf(HakimiNative.getConfig()) }
    val strings = remember(config.language) { AppStrings.forCode(config.language) }
    val resolvedLang = remember(config.language) { AppLang.resolve(config.language) }

    var packs by remember { mutableStateOf(HakimiNative.listPacks()) }
    val (providers, formats) = remember { HakimiNative.getProviders() }
    var statusBanner by remember { mutableStateOf<String?>(null) }

    var overlayGranted by remember { mutableStateOf(Settings.canDrawOverlays(context)) }
    var notifGranted by remember {
        mutableStateOf(
            Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
                ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
                PackageManager.PERMISSION_GRANTED
        )
    }
    var serviceRunning by remember { mutableStateOf(PetPreferences.isServiceActive(context)) }
    var autoStart by remember { mutableStateOf(PetPreferences.isAutoStartEnabled(context)) }

    val notifLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { granted -> notifGranted = granted }

    val zipLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            scope.launch {
                val res = withContext(Dispatchers.IO) { PackImporter.importZip(context, uri) }
                statusBanner = res.message
                packs = HakimiNative.listPacks()
                if (res.ok && res.packId != null) {
                    val (ok, msg) = HakimiNative.selectPack(res.packId)
                    statusBanner = if (ok) "${res.message} · $msg" else msg
                    config = HakimiNative.getConfig()
                    packs = HakimiNative.listPacks()
                    FloatingPetService.sendAction(context, FloatingPetService.ACTION_REFRESH)
                }
            }
        }
    }

    LaunchedEffect(selectedTab) {
        overlayGranted = Settings.canDrawOverlays(context)
        serviceRunning = PetPreferences.isServiceActive(context)
    }

    Scaffold(
        bottomBar = {
            NavigationBar {
                NavigationBarItem(
                    selected = selectedTab == 0,
                    onClick = { selectedTab = 0 },
                    icon = { Icon(Icons.Default.Pets, contentDescription = null) },
                    label = { Text(strings.tabPet) },
                )
                NavigationBarItem(
                    selected = selectedTab == 1,
                    onClick = { selectedTab = 1 },
                    icon = { Icon(Icons.Default.ChatBubbleOutline, contentDescription = null) },
                    label = { Text(strings.tabChat) },
                )
                NavigationBarItem(
                    selected = selectedTab == 2,
                    onClick = {
                        packs = HakimiNative.listPacks()
                        selectedTab = 2
                    },
                    icon = { Icon(Icons.Default.FolderOpen, contentDescription = null) },
                    label = { Text(strings.tabPacks) },
                )
                NavigationBarItem(
                    selected = selectedTab == 3,
                    onClick = {
                        config = HakimiNative.getConfig()
                        selectedTab = 3
                    },
                    icon = { Icon(Icons.Default.Settings, contentDescription = null) },
                    label = { Text(strings.tabAi) },
                )
            }
        }
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(horizontal = 16.dp, vertical = 12.dp)
        ) {
            Text(
                text = "${strings.appTitle} · v${config.version}",
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.Bold,
                color = MaterialTheme.colorScheme.primary,
            )
            statusBanner?.let { msg ->
                Spacer(Modifier.height(6.dp))
                Surface(
                    color = MaterialTheme.colorScheme.surfaceVariant,
                    shape = MaterialTheme.shapes.small,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(
                        text = msg,
                        style = MaterialTheme.typography.bodySmall,
                        modifier = Modifier.padding(10.dp),
                    )
                }
            }
            Spacer(Modifier.height(10.dp))

            when (selectedTab) {
                0 -> PetTab(
                    s = strings,
                    config = config,
                    overlayGranted = overlayGranted,
                    notifGranted = notifGranted,
                    serviceRunning = serviceRunning,
                    autoStart = autoStart,
                    onRequestOverlay = {
                        val intent = Intent(
                            Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                            Uri.parse("package:${context.packageName}"),
                        )
                        context.startActivity(intent)
                    },
                    onRequestNotif = {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                            notifLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                        }
                    },
                    onToggleService = {
                        overlayGranted = Settings.canDrawOverlays(context)
                        if (!overlayGranted) {
                            statusBanner = strings.grantOverlayFirst
                        } else if (serviceRunning) {
                            FloatingPetService.stop(context)
                            serviceRunning = false
                            statusBanner = strings.petStopped
                        } else {
                            FloatingPetService.start(context)
                            serviceRunning = true
                            statusBanner = strings.petStarted
                        }
                    },
                    onAction = { action ->
                        FloatingPetService.sendAction(context, action)
                    },
                    onToggleAutoStart = { enabled ->
                        autoStart = enabled
                        PetPreferences.setAutoStartEnabled(context, enabled)
                    },
                    onUpdateConfig = { patch ->
                        HakimiNative.updateConfig(patch)
                        config = HakimiNative.getConfig()
                        FloatingPetService.sendAction(context, FloatingPetService.ACTION_REFRESH)
                    },
                )
                1 -> ChatTab(
                    s = strings,
                    aiConfigured = config.aiConfigured,
                    activePack = config.activePack,
                    onGoAiSettings = { selectedTab = 3 },
                    onMemoryCleared = { statusBanner = strings.memoryClearedBanner },
                )
                2 -> PacksTab(
                    s = strings,
                    packs = packs,
                    packsDirHint = "${context.filesDir.absolutePath}/packs/",
                    onActivate = { id ->
                        val (ok, msg) = HakimiNative.selectPack(id)
                        statusBanner = msg
                        if (ok) {
                            config = HakimiNative.getConfig()
                            packs = HakimiNative.listPacks()
                            FloatingPetService.sendAction(context, FloatingPetService.ACTION_REFRESH)
                        }
                    },
                    onReload = {
                        packs = HakimiNative.listPacks()
                        statusBanner = strings.reloadedPacks(packs.size)
                    },
                    onResetMemory = { id ->
                        val ok = HakimiNative.resetMemory(id)
                        statusBanner = if (ok) strings.memoryClearedForPack(id) else strings.memoryClearFailed
                    },
                    onImportZip = {
                        zipLauncher.launch(arrayOf("application/zip", "application/octet-stream", "*/*"))
                    },
                )
                3 -> AiAndAboutTab(
                    s = strings,
                    resolvedLang = resolvedLang,
                    config = config,
                    providers = providers,
                    formats = formats,
                    onSave = { patch ->
                        val ok = HakimiNative.updateConfig(patch)
                        config = HakimiNative.getConfig()
                        statusBanner = if (ok) strings.settingsSaved else strings.settingsSaveFailed
                    },
                    onTestAi = {
                        scope.launch {
                            statusBanner = strings.testingAi
                            val (ok, msg) = withContext(Dispatchers.IO) { HakimiNative.testAiConnection() }
                            statusBanner = if (ok) strings.aiTestOk(msg) else strings.aiTestFailed(msg)
                        }
                    },
                    onCheckUpdate = {
                        scope.launch {
                            statusBanner = strings.checkingUpdates
                            val res = withContext(Dispatchers.IO) { ApkUpdater.checkLatest() }
                            statusBanner = res.message
                            if (res.updateAvailable && res.apkUrl != null) {
                                val (_, dlMsg) = withContext(Dispatchers.IO) {
                                    ApkUpdater.downloadAndInstall(context, res.apkUrl, res.sha256Url)
                                }
                                statusBanner = dlMsg
                            }
                        }
                    },
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PetTab(
    s: UiStrings,
    config: PetConfigSnapshot,
    overlayGranted: Boolean,
    notifGranted: Boolean,
    serviceRunning: Boolean,
    autoStart: Boolean,
    onRequestOverlay: () -> Unit,
    onRequestNotif: () -> Unit,
    onToggleService: () -> Unit,
    onAction: (String) -> Unit,
    onToggleAutoStart: (Boolean) -> Unit,
    onUpdateConfig: (JSONObject) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (!overlayGranted) {
            Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface)) {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(s.overlayPermTitle, fontWeight = FontWeight.SemiBold)
                    Text(s.overlayPermDesc, style = MaterialTheme.typography.bodySmall)
                    Button(onClick = onRequestOverlay) { Text(s.grantOverlayBtn) }
                }
            }
        }
        if (!notifGranted && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface)) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(s.notifPermTitle, modifier = Modifier.weight(1f))
                    OutlinedButton(onClick = onRequestNotif) { Text(s.allowBtn) }
                }
            }
        }

        Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface)) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Button(
                    onClick = onToggleService,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(if (serviceRunning) s.stopPetBtn else s.startPetBtn)
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(
                        onClick = { onAction(FloatingPetService.ACTION_TOGGLE_STEALTH) },
                        modifier = Modifier.weight(1f),
                    ) { Text(s.stealthWakeBtn) }
                    OutlinedButton(
                        onClick = { onAction(FloatingPetService.ACTION_RANDOM_POSE) },
                        modifier = Modifier.weight(1f),
                    ) { Text(s.poseBtn) }
                    OutlinedButton(
                        onClick = { onAction(FloatingPetService.ACTION_RESET_POSITION) },
                        modifier = Modifier.weight(1f),
                    ) { Text(s.resetPosBtn) }
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(s.autoStartLabel)
                    Switch(checked = autoStart, onCheckedChange = onToggleAutoStart)
                }
            }
        }

        Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface)) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(s.displayTitle, fontWeight = FontWeight.SemiBold)
                Text(s.scaleLabel("%.2f".format(config.scale)), style = MaterialTheme.typography.bodySmall)
                Slider(
                    value = config.scale,
                    onValueChange = { onUpdateConfig(JSONObject().put("scale", it.toDouble())) },
                    valueRange = 0.6f..1.8f,
                )
                Text(
                    s.normalOpacityLabel((config.normalOpacity * 100).toInt()),
                    style = MaterialTheme.typography.bodySmall,
                )
                Slider(
                    value = config.normalOpacity,
                    onValueChange = { onUpdateConfig(JSONObject().put("normal_opacity", it.toDouble())) },
                    valueRange = 0.4f..1.0f,
                )
                Text(
                    s.stealthOpacityLabel((config.stealthOpacity * 100).toInt()),
                    style = MaterialTheme.typography.bodySmall,
                )
                Slider(
                    value = config.stealthOpacity,
                    onValueChange = { onUpdateConfig(JSONObject().put("stealth_opacity", it.toDouble())) },
                    valueRange = 0.15f..0.7f,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(s.animationsLabel)
                    Switch(
                        checked = config.animations,
                        onCheckedChange = { onUpdateConfig(JSONObject().put("animations", it)) },
                    )
                }
                Text(s.languageLabel, style = MaterialTheme.typography.bodySmall)
                val langOptions = listOf(
                    "zh-CN" to "简体中文",
                    "zh-TW" to "繁體中文",
                    "en" to "English",
                    "ja" to "日本語",
                    "auto" to s.langAutoLabel,
                )
                FlowRow(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    langOptions.forEach { (code, label) ->
                        FilterChip(
                            selected = config.language.equals(code, ignoreCase = true),
                            onClick = { onUpdateConfig(JSONObject().put("language", code)) },
                            label = { Text(label) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ChatTab(
    s: UiStrings,
    aiConfigured: Boolean,
    activePack: String,
    onGoAiSettings: () -> Unit,
    onMemoryCleared: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var input by remember { mutableStateOf("") }
    var sending by remember { mutableStateOf(false) }
    var messages by remember { mutableStateOf(listOf<ChatEntry>()) }

    LaunchedEffect(sending) {
        while (sending) {
            val reply = HakimiNative.pollReply()
            if (reply != null) {
                sending = false
                messages = messages + ChatEntry(
                    isUser = false,
                    mood = reply.mood,
                    title = if (reply.ok) reply.bubble else (reply.error ?: reply.bubble),
                    detail = reply.detail,
                )
                break
            }
            delay(150L)
        }
    }

    Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(s.packLabel(activePack), style = MaterialTheme.typography.bodySmall)
            TextButton(onClick = {
                HakimiNative.resetMemory(activePack)
                messages = emptyList()
                onMemoryCleared()
            }) { Text(s.clearMemoryBtn) }
        }

        if (!aiConfigured) {
            Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(s.configureAiPrompt, modifier = Modifier.weight(1f))
                    Button(onClick = onGoAiSettings) { Text(s.configureBtn) }
                }
            }
        }

        LazyColumn(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            items(messages) { entry ->
                Surface(
                    color = if (entry.isUser) MaterialTheme.colorScheme.surfaceVariant
                    else MaterialTheme.colorScheme.surface,
                    shape = MaterialTheme.shapes.medium,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text(
                            text = if (entry.isUser) s.youLabel else "$activePack [${entry.mood ?: "wink"}]",
                            style = MaterialTheme.typography.labelSmall,
                            color = if (entry.isUser) MaterialTheme.colorScheme.secondary
                            else MaterialTheme.colorScheme.primary,
                        )
                        Text(entry.title, style = MaterialTheme.typography.bodyMedium)
                        entry.detail?.let { d ->
                            Text(d, style = MaterialTheme.typography.bodySmall)
                        }
                    }
                }
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OutlinedTextField(
                value = input,
                onValueChange = { input = it },
                placeholder = { Text(s.chatPlaceholder) },
                modifier = Modifier.weight(1f),
                singleLine = true,
            )
            Button(
                enabled = !sending && input.isNotBlank(),
                onClick = {
                    val prompt = input.trim()
                    input = ""
                    messages = messages + ChatEntry(true, null, prompt, null)
                    scope.launch {
                        val res = HakimiNative.sendUserMessage(prompt)
                        if (res.isSuccess) {
                            sending = true
                        } else {
                            messages = messages + ChatEntry(
                                false,
                                "sweat",
                                res.exceptionOrNull()?.message ?: s.sendFailed,
                                null,
                            )
                        }
                    }
                },
            ) {
                Text(if (sending) "..." else s.sendBtn)
            }
        }
    }
}

@Composable
private fun PacksTab(
    s: UiStrings,
    packs: List<PackInfo>,
    packsDirHint: String,
    onActivate: (String) -> Unit,
    onReload: () -> Unit,
    onResetMemory: (String) -> Unit,
    onImportZip: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button(onClick = onImportZip, modifier = Modifier.weight(1f)) {
                Text(s.importZipBtn)
            }
            OutlinedButton(onClick = onReload) { Text(s.reloadBtn) }
        }
        Text(
            text = s.externalDirHint(packsDirHint),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            items(packs, key = { it.id }) { pack ->
                Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface)) {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "${pack.name} (${pack.id})",
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                text = when {
                                    pack.active -> s.statusActive
                                    pack.isBuiltin -> s.statusBuiltin
                                    pack.valid -> s.statusValid
                                    else -> s.statusInvalid
                                },
                                style = MaterialTheme.typography.labelSmall,
                                color = when {
                                    pack.active -> MaterialTheme.colorScheme.tertiary
                                    !pack.valid -> MaterialTheme.colorScheme.error
                                    else -> MaterialTheme.colorScheme.primary
                                },
                            )
                        }
                        if (pack.description.isNotBlank()) {
                            Text(pack.description, style = MaterialTheme.typography.bodySmall)
                        }
                        pack.error?.let { err ->
                            Text(err, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                        }
                        if (pack.warnings.isNotEmpty()) {
                            Text(
                                s.fallbackWarnings(pack.warnings.size),
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.secondary,
                            )
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (!pack.active && pack.valid) {
                                Button(onClick = { onActivate(pack.id) }) { Text(s.usePackBtn) }
                            }
                            OutlinedButton(onClick = { onResetMemory(pack.id) }) {
                                Text(s.resetMemoryBtn)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun AiAndAboutTab(
    s: UiStrings,
    resolvedLang: AppLang,
    config: PetConfigSnapshot,
    providers: List<ProviderPreset>,
    formats: List<String>,
    onSave: (JSONObject) -> Unit,
    onTestAi: () -> Unit,
    onCheckUpdate: () -> Unit,
) {
    var aiEnabled by remember(config) { mutableStateOf(config.aiEnabled) }
    var providerId by remember(config) { mutableStateOf(config.aiProvider) }
    var apiFormat by remember(config) { mutableStateOf(config.aiFormat) }
    var baseUrl by remember(config) { mutableStateOf(config.aiBaseUrl) }
    var apiKey by remember(config) { mutableStateOf(config.aiApiKey) }
    var model by remember(config) { mutableStateOf(config.aiModel) }
    var providerMenuOpen by remember { mutableStateOf(false) }
    var formatMenuOpen by remember { mutableStateOf(false) }
    val useZhLabel = resolvedLang == AppLang.ZH_CN || resolvedLang == AppLang.ZH_TW

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface)) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(s.ambientAiTitle, fontWeight = FontWeight.SemiBold)
                    Switch(checked = aiEnabled, onCheckedChange = { aiEnabled = it })
                }

                Box {
                    OutlinedButton(onClick = { providerMenuOpen = true }, modifier = Modifier.fillMaxWidth()) {
                        val preset = providers.find { it.id == providerId }
                        val label = preset?.let { if (useZhLabel) it.labelZh else it.labelEn } ?: providerId
                        Text(s.providerLabel(label))
                    }
                    DropdownMenu(expanded = providerMenuOpen, onDismissRequest = { providerMenuOpen = false }) {
                        providers.forEach { preset ->
                            val label = if (useZhLabel) preset.labelZh else preset.labelEn
                            DropdownMenuItem(
                                text = { Text("$label (${preset.id})") },
                                onClick = {
                                    providerId = preset.id
                                    baseUrl = preset.baseUrl
                                    apiFormat = preset.apiFormat
                                    if (preset.models.isNotEmpty()) model = preset.models.first()
                                    providerMenuOpen = false
                                },
                            )
                        }
                    }
                }

                Box {
                    OutlinedButton(onClick = { formatMenuOpen = true }, modifier = Modifier.fillMaxWidth()) {
                        Text(s.formatLabel(apiFormat))
                    }
                    DropdownMenu(expanded = formatMenuOpen, onDismissRequest = { formatMenuOpen = false }) {
                        formats.forEach { fmt ->
                            DropdownMenuItem(
                                text = { Text(fmt) },
                                onClick = {
                                    apiFormat = fmt
                                    formatMenuOpen = false
                                },
                            )
                        }
                    }
                }

                OutlinedTextField(
                    value = baseUrl,
                    onValueChange = { baseUrl = it },
                    label = { Text(s.baseUrlLabel) },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                OutlinedTextField(
                    value = apiKey,
                    onValueChange = { apiKey = it },
                    label = { Text(s.apiKeyLabel) },
                    visualTransformation = PasswordVisualTransformation(),
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                OutlinedTextField(
                    value = model,
                    onValueChange = { model = it },
                    label = { Text(s.modelLabel) },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    Button(
                        onClick = {
                            val aiObj = JSONObject()
                                .put("enabled", aiEnabled)
                                .put("provider", providerId)
                                .put("api_format", apiFormat)
                                .put("base_url", baseUrl)
                                .put("api_key", apiKey)
                                .put("model", model)
                            onSave(JSONObject().put("ai", aiObj))
                        },
                        modifier = Modifier.weight(1f),
                    ) { Text(s.saveBtn) }
                    OutlinedButton(onClick = onTestAi, modifier = Modifier.weight(1f)) {
                        Text(s.testAiBtn)
                    }
                }
            }
        }

        Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface)) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(s.aboutTitle, fontWeight = FontWeight.SemiBold)
                Text(s.packageLabel(BuildConfig.APPLICATION_ID), style = MaterialTheme.typography.bodySmall)
                Text(s.versionLabel(BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE), style = MaterialTheme.typography.bodySmall)
                Text(s.updateNote, style = MaterialTheme.typography.bodySmall)
                if (BuildConfig.ENABLE_SELF_UPDATE) {
                    OutlinedButton(onClick = onCheckUpdate) { Text(s.checkUpdateBtn) }
                }
            }
        }
    }
}
