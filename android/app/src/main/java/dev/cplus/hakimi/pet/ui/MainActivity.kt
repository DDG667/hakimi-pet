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
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Bedtime
import androidx.compose.material.icons.filled.CenterFocusStrong
import androidx.compose.material.icons.filled.ChatBubbleOutline
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.DeleteSweep
import androidx.compose.material.icons.filled.FolderOpen
import androidx.compose.material.icons.filled.Pets
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.PowerSettingsNew
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material.icons.filled.UploadFile
import androidx.compose.material.icons.filled.WarningAmber
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.compose.LocalLifecycleOwner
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
import kotlin.math.roundToInt

class MainActivity : ComponentActivity() {
    companion object {
        const val EXTRA_INITIAL_TAB = "initial_tab"
    }

    private var initialTabState = mutableIntStateOf(0)
    private var initialTabSeq = mutableIntStateOf(0)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        HakimiNative.ensureInitialized(this)
        initialTabState.intValue = (intent?.getIntExtra(EXTRA_INITIAL_TAB, 0) ?: 0).coerceIn(0, 3)
        val chatViewModel = ViewModelProvider(this)[ChatViewModel::class.java]
        setContent {
            HakimiPetTheme {
                HakimiApp(
                    initialTab = initialTabState.intValue,
                    initialTabSeq = initialTabSeq.intValue,
                    chatVm = chatViewModel,
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        val tab = intent.getIntExtra(EXTRA_INITIAL_TAB, -1)
        if (tab in 0..3) {
            initialTabState.intValue = tab
            initialTabSeq.intValue++
        }
    }
}

data class ChatEntry(
    val id: Long,
    val isUser: Boolean,
    val packId: String?,
    val mood: String?,
    val title: String,
    val detail: String?,
)

class ChatViewModel : ViewModel() {
    var chatInput by mutableStateOf("")
    var chatSending by mutableStateOf(false)
    var chatMessages by mutableStateOf(listOf<ChatEntry>())
    private var nextId = 1L

    fun nextEntryId(): Long = nextId++
}

@Composable
private fun rememberPreviewBitmap(packId: String, packRevision: Long, mood: String = "wink") =
    remember(packId, packRevision, mood) {
        runCatching {
            HakimiNative.getSpriteBitmapForMood(packId, packRevision, mood)?.asImageBitmap()
        }.getOrNull()
    }

@Composable
private fun HakimiApp(
    initialTab: Int,
    initialTabSeq: Int,
    chatVm: ChatViewModel,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val scope = rememberCoroutineScope()
    var selectedTab by remember { mutableIntStateOf(initialTab) }
    LaunchedEffect(initialTab, initialTabSeq) { selectedTab = initialTab }

    var config by remember { mutableStateOf(HakimiNative.getConfig()) }
    val strings = remember(config.language) { AppStrings.forCode(config.language) }
    val resolvedLang = remember(config.language) { AppLang.resolve(config.language) }

    var packs by remember { mutableStateOf(emptyList<PackInfo>()) }
    val (providers, formats) = remember { HakimiNative.getProviders() }
    var statusBanner by remember { mutableStateOf<String?>(null) }
    var showAboutDialog by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        packs = withContext(Dispatchers.IO) { HakimiNative.listPacks() }
        val snap = HakimiNative.tick(0L)
        if (snap.chatInFlight) {
            chatVm.chatSending = true
        }
        while (true) {
            val leftover = HakimiNative.pollReply() ?: break
            chatVm.chatSending = false
            chatVm.chatMessages = chatVm.chatMessages + ChatEntry(
                id = chatVm.nextEntryId(),
                isUser = false,
                packId = config.activePack,
                mood = leftover.mood,
                title = if (leftover.ok) leftover.bubble else (leftover.error ?: leftover.bubble),
                detail = leftover.detail,
            )
        }
    }

    LaunchedEffect(chatVm.chatSending) {
        while (chatVm.chatSending) {
            val reply = HakimiNative.pollReply()
            if (reply != null) {
                chatVm.chatSending = false
                chatVm.chatMessages = chatVm.chatMessages + ChatEntry(
                    id = chatVm.nextEntryId(),
                    isUser = false,
                    packId = config.activePack,
                    mood = reply.mood,
                    title = if (reply.ok) reply.bubble else (reply.error ?: reply.bubble),
                    detail = reply.detail,
                )
                break
            }
            delay(150L)
        }
    }

    var overlayGranted by remember { mutableStateOf(Settings.canDrawOverlays(context)) }
    var notifGranted by remember {
        mutableStateOf(
            Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
                ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
                PackageManager.PERMISSION_GRANTED
        )
    }
    val serviceRunning by FloatingPetService.isRunning.collectAsState()
    var autoStart by remember { mutableStateOf(PetPreferences.isAutoStartEnabled(context)) }

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                overlayGranted = Settings.canDrawOverlays(context)
                notifGranted = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
                    ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
                    PackageManager.PERMISSION_GRANTED
                chatVm.chatSending = HakimiNative.tick(0L).chatInFlight
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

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
                packs = withContext(Dispatchers.IO) { HakimiNative.listPacks() }
                if (res.ok && res.packId != null) {
                    val (ok, msg) = withContext(Dispatchers.IO) { HakimiNative.selectPack(res.packId) }
                    statusBanner = if (ok) "${res.message} · $msg" else msg
                    config = HakimiNative.getConfig()
                    packs = withContext(Dispatchers.IO) { HakimiNative.listPacks() }
                    FloatingPetService.sendAction(context, FloatingPetService.ACTION_REFRESH)
                }
            }
        }
    }

    LaunchedEffect(selectedTab) {
        overlayGranted = Settings.canDrawOverlays(context)
    }

    val miniAvatar = rememberPreviewBitmap(config.activePack, config.packRevision, "wink")

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        bottomBar = {
            NavigationBar(
                containerColor = MaterialTheme.colorScheme.surface,
                tonalElevation = 0.dp,
            ) {
                val tabs = listOf(
                    Triple(0, Icons.Default.Pets, strings.tabPet),
                    Triple(1, Icons.Default.ChatBubbleOutline, strings.tabChat),
                    Triple(2, Icons.Default.FolderOpen, strings.tabPacks),
                    Triple(3, Icons.Default.Settings, strings.tabAi),
                )
                tabs.forEach { (idx, icon, label) ->
                    NavigationBarItem(
                        selected = selectedTab == idx,
                        onClick = {
                            if (idx == 2) {
                                scope.launch { packs = withContext(Dispatchers.IO) { HakimiNative.listPacks() } }
                            }
                            if (idx == 3) config = HakimiNative.getConfig()
                            selectedTab = idx
                        },
                        icon = { Icon(icon, contentDescription = label) },
                        label = { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = MaterialTheme.colorScheme.primary,
                            selectedTextColor = MaterialTheme.colorScheme.primary,
                            indicatorColor = MaterialTheme.colorScheme.primaryContainer,
                            unselectedIconColor = MaterialTheme.colorScheme.onSurfaceVariant,
                            unselectedTextColor = MaterialTheme.colorScheme.onSurfaceVariant,
                        ),
                    )
                }
            }
        }
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .consumeWindowInsets(padding)
                .padding(horizontal = 16.dp, vertical = 10.dp)
        ) {
            // Branded Header
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(34.dp)
                        .clip(CircleShape)
                        .background(MaterialTheme.colorScheme.surfaceVariant),
                    contentAlignment = Alignment.Center,
                ) {
                    if (miniAvatar != null) {
                        Image(
                            bitmap = miniAvatar,
                            contentDescription = null,
                            modifier = Modifier.size(30.dp),
                            contentScale = ContentScale.Fit,
                        )
                    } else {
                        Icon(
                            Icons.Default.Pets,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
                Text(
                    text = strings.appTitle,
                    style = MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.onBackground,
                    modifier = Modifier.weight(1f),
                )
                Surface(
                    color = MaterialTheme.colorScheme.primaryContainer,
                    shape = RoundedCornerShape(999.dp),
                ) {
                    Text(
                        text = "v${config.version}",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                    )
                }
                IconButton(
                    onClick = { showAboutDialog = true },
                    modifier = Modifier.size(32.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Info,
                        contentDescription = strings.aboutTitle,
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }

            statusBanner?.let { msg ->
                Spacer(Modifier.height(8.dp))
                Surface(
                    color = MaterialTheme.colorScheme.surfaceVariant,
                    shape = RoundedCornerShape(12.dp),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier.padding(start = 12.dp, top = 6.dp, bottom = 6.dp, end = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = msg,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.weight(1f),
                        )
                        IconButton(
                            onClick = { statusBanner = null },
                            modifier = Modifier.size(28.dp),
                        ) {
                            Icon(
                                Icons.Default.Close,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(12.dp))

            when (selectedTab) {
                0 -> PetTab(
                    s = strings,
                    config = config,
                    activePackName = packs.find { it.id == config.activePack }?.name ?: config.activePack,
                    overlayGranted = overlayGranted,
                    notifGranted = notifGranted,
                    serviceRunning = serviceRunning,
                    autoStart = autoStart,
                    onRequestOverlay = {
                        val intent = Intent(
                            Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                            Uri.parse("package:${context.packageName}"),
                        )
                        if (runCatching { context.startActivity(intent) }.isFailure) {
                            statusBanner = strings.overlayPermDesc
                        }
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
                            statusBanner = strings.petStopped
                        } else {
                            val started = FloatingPetService.start(context)
                            statusBanner = if (started) strings.petStarted else strings.petStopped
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
                    packRevision = config.packRevision,
                    input = chatVm.chatInput,
                    onInputChange = { chatVm.chatInput = it },
                    sending = chatVm.chatSending,
                    messages = chatVm.chatMessages,
                    onSend = { prompt ->
                        chatVm.chatInput = ""
                        chatVm.chatMessages = chatVm.chatMessages + ChatEntry(
                            id = chatVm.nextEntryId(),
                            isUser = true,
                            packId = null,
                            mood = null,
                            title = prompt,
                            detail = null,
                        )
                        scope.launch {
                            val res = HakimiNative.sendUserMessage(prompt)
                            if (res.isSuccess) {
                                chatVm.chatSending = true
                            } else {
                                chatVm.chatMessages = chatVm.chatMessages + ChatEntry(
                                    id = chatVm.nextEntryId(),
                                    isUser = false,
                                    packId = config.activePack,
                                    mood = "sweat",
                                    title = res.exceptionOrNull()?.message ?: strings.sendFailed,
                                    detail = null,
                                )
                            }
                        }
                    },
                    onClearMessages = {
                        chatVm.chatMessages = emptyList()
                    },
                    onGoAiSettings = { selectedTab = 3 },
                    onMemoryCleared = { statusBanner = strings.memoryClearedBanner },
                    onMemoryClearFailed = { statusBanner = strings.memoryClearFailed },
                )
                2 -> PacksTab(
                    s = strings,
                    packs = packs,
                    packsDirHint = "${context.filesDir.absolutePath}/packs/",
                    onActivate = { id ->
                        scope.launch {
                            val (ok, msg) = withContext(Dispatchers.IO) { HakimiNative.selectPack(id) }
                            statusBanner = msg
                            if (ok) {
                                config = HakimiNative.getConfig()
                                packs = withContext(Dispatchers.IO) { HakimiNative.listPacks() }
                                FloatingPetService.sendAction(context, FloatingPetService.ACTION_REFRESH)
                            }
                        }
                    },
                    onReload = {
                        scope.launch {
                            val loaded = withContext(Dispatchers.IO) { HakimiNative.listPacks() }
                            packs = loaded
                            statusBanner = strings.reloadedPacks(loaded.size)
                        }
                    },
                    onResetMemory = { id ->
                        val ok = HakimiNative.resetMemory(id)
                        statusBanner = if (ok) strings.memoryClearedForPack(id) else strings.memoryClearFailed
                    },
                    onImportZip = {
                        zipLauncher.launch(arrayOf("application/zip", "application/octet-stream", "*/*"))
                    },
                )
                3 -> AiTab(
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
                    onTestAi = { patch ->
                        scope.launch {
                            HakimiNative.updateConfig(patch)
                            config = HakimiNative.getConfig()
                            statusBanner = strings.testingAi
                            val (ok, msg) = withContext(Dispatchers.IO) { HakimiNative.testAiConnection() }
                            statusBanner = if (ok) strings.aiTestOk(msg) else strings.aiTestFailed(msg)
                        }
                    },
                )
            }
        }
    }

    if (showAboutDialog) {
        AboutDialog(
            s = strings,
            activePack = config.activePack,
            packRevision = config.packRevision,
            onDismiss = { showAboutDialog = false },
            onCheckUpdate = {
                showAboutDialog = false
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

@Composable
private fun QuickActionTile(
    modifier: Modifier = Modifier,
    icon: ImageVector,
    label: String,
    highlighted: Boolean = false,
    onClick: () -> Unit,
) {
    val container = if (highlighted) MaterialTheme.colorScheme.primaryContainer
    else MaterialTheme.colorScheme.surfaceVariant
    val tint = if (highlighted) MaterialTheme.colorScheme.primary
    else MaterialTheme.colorScheme.onSurfaceVariant
    val textCol = if (highlighted) MaterialTheme.colorScheme.onPrimaryContainer
    else MaterialTheme.colorScheme.onSurface

    Surface(
        modifier = modifier
            .height(64.dp)
            .clip(RoundedCornerShape(16.dp))
            .clickable(onClick = onClick),
        color = container,
        shape = RoundedCornerShape(16.dp),
        border = if (highlighted) BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.55f))
        else BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.5f)),
    ) {
        Row(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(20.dp))
            Text(
                text = label,
                style = MaterialTheme.typography.labelLarge,
                color = textCol,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun SliderHeader(label: String, valueText: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(label, style = MaterialTheme.typography.bodyMedium)
        Surface(
            color = MaterialTheme.colorScheme.surfaceVariant,
            shape = RoundedCornerShape(999.dp),
        ) {
            Text(
                text = valueText,
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp),
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PetTab(
    s: UiStrings,
    config: PetConfigSnapshot,
    activePackName: String,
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
    val heroBitmap = rememberPreviewBitmap(config.activePack, config.packRevision, "sparkle")

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // Permission warning cards (shown only when missing)
        if (!overlayGranted) {
            Surface(
                color = MaterialTheme.colorScheme.errorContainer,
                shape = RoundedCornerShape(16.dp),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.error.copy(alpha = 0.6f)),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            Icons.Default.WarningAmber,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.error,
                        )
                        Text(
                            s.overlayPermTitle,
                            fontWeight = FontWeight.SemiBold,
                            color = MaterialTheme.colorScheme.onErrorContainer,
                        )
                    }
                    Text(
                        s.overlayPermDesc,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onErrorContainer.copy(alpha = 0.85f),
                    )
                    Button(
                        onClick = onRequestOverlay,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = MaterialTheme.colorScheme.error,
                            contentColor = MaterialTheme.colorScheme.onError,
                        ),
                    ) { Text(s.grantOverlayBtn) }
                }
            }
        }
        if (!notifGranted && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Surface(
                color = MaterialTheme.colorScheme.surface,
                shape = RoundedCornerShape(16.dp),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(s.notifPermTitle, modifier = Modifier.weight(1f))
                    OutlinedButton(onClick = onRequestNotif) { Text(s.allowBtn) }
                }
            }
        }

        // Hero Card
        Surface(
            color = MaterialTheme.colorScheme.surface,
            shape = RoundedCornerShape(20.dp),
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(68.dp)
                            .clip(RoundedCornerShape(18.dp))
                            .background(MaterialTheme.colorScheme.surfaceVariant),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (heroBitmap != null) {
                            Image(
                                bitmap = heroBitmap,
                                contentDescription = null,
                                modifier = Modifier.size(60.dp),
                                contentScale = ContentScale.Fit,
                            )
                        } else {
                            Icon(
                                Icons.Default.Pets,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(34.dp),
                            )
                        }
                    }
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text(
                            text = activePackName,
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Bold,
                        )
                        Text(
                            text = s.activePackSubtitle(config.activePack),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Spacer(Modifier.height(2.dp))
                        Surface(
                            color = if (serviceRunning) MaterialTheme.colorScheme.tertiary.copy(alpha = 0.16f)
                            else MaterialTheme.colorScheme.surfaceVariant,
                            shape = RoundedCornerShape(999.dp),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(5.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(7.dp)
                                        .clip(CircleShape)
                                        .background(
                                            if (serviceRunning) MaterialTheme.colorScheme.tertiary
                                            else MaterialTheme.colorScheme.onSurfaceVariant,
                                        ),
                                )
                                Text(
                                    text = if (serviceRunning) s.serviceRunningPill else s.serviceStoppedPill,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = if (serviceRunning) MaterialTheme.colorScheme.tertiary
                                    else MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }
                }

                Button(
                    onClick = onToggleService,
                    shape = RoundedCornerShape(999.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (serviceRunning) MaterialTheme.colorScheme.error
                        else MaterialTheme.colorScheme.primary,
                        contentColor = if (serviceRunning) MaterialTheme.colorScheme.onError
                        else MaterialTheme.colorScheme.onPrimary,
                    ),
                ) {
                    Icon(
                        if (serviceRunning) Icons.Default.Stop else Icons.Default.PlayArrow,
                        contentDescription = null,
                        modifier = Modifier.size(20.dp),
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        if (serviceRunning) s.stopPetBtn else s.startPetBtn,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }

        // 2x2 Quick Actions Grid (matching PC Material 3 control center)
        Text(
            text = s.quickActionsTitle,
            style = MaterialTheme.typography.labelLarge,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 4.dp),
        )
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            QuickActionTile(
                modifier = Modifier.weight(1f),
                icon = Icons.Default.Bedtime,
                label = s.stealthWakeBtn,
                onClick = { onAction(FloatingPetService.ACTION_TOGGLE_STEALTH) },
            )
            QuickActionTile(
                modifier = Modifier.weight(1f),
                icon = Icons.Default.AutoAwesome,
                label = s.poseBtn,
                onClick = { onAction(FloatingPetService.ACTION_RANDOM_POSE) },
            )
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            QuickActionTile(
                modifier = Modifier.weight(1f),
                icon = Icons.Default.CenterFocusStrong,
                label = s.resetPosBtn,
                onClick = { onAction(FloatingPetService.ACTION_RESET_POSITION) },
            )
            QuickActionTile(
                modifier = Modifier.weight(1f),
                icon = Icons.Default.PowerSettingsNew,
                label = s.bootAutoStartShort,
                highlighted = autoStart,
                onClick = { onToggleAutoStart(!autoStart) },
            )
        }

        // Display & Behavior Card
        Surface(
            color = MaterialTheme.colorScheme.surface,
            shape = RoundedCornerShape(20.dp),
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(s.displayTitle, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                Spacer(Modifier.height(2.dp))

                var localScale by remember(config.scale) { mutableStateOf(config.scale) }
                SliderHeader(
                    label = s.scaleLabel("%.2f".format(localScale)).substringBefore("：").substringBefore(":"),
                    valueText = "${"%.2f".format(localScale)}x",
                )
                Slider(
                    value = localScale,
                    onValueChange = { localScale = it },
                    onValueChangeFinished = {
                        onUpdateConfig(JSONObject().put("scale", localScale.toDouble()))
                    },
                    valueRange = 0.6f..1.8f,
                )

                var localNormalOpacity by remember(config.normalOpacity) { mutableStateOf(config.normalOpacity) }
                SliderHeader(
                    label = s.normalOpacityLabel((localNormalOpacity * 100).toInt()).substringBefore("：").substringBefore(":"),
                    valueText = "${(localNormalOpacity * 100).toInt()}%",
                )
                Slider(
                    value = localNormalOpacity,
                    onValueChange = { localNormalOpacity = it },
                    onValueChangeFinished = {
                        onUpdateConfig(JSONObject().put("normal_opacity", localNormalOpacity.toDouble()))
                    },
                    valueRange = 0.4f..1.0f,
                )

                var localStealthOpacity by remember(config.stealthOpacity) { mutableStateOf(config.stealthOpacity) }
                SliderHeader(
                    label = s.stealthOpacityLabel((localStealthOpacity * 100).toInt()).substringBefore("：").substringBefore(":"),
                    valueText = "${(localStealthOpacity * 100).toInt()}%",
                )
                Slider(
                    value = localStealthOpacity,
                    onValueChange = { localStealthOpacity = it },
                    onValueChangeFinished = {
                        onUpdateConfig(JSONObject().put("stealth_opacity", localStealthOpacity.toDouble()))
                    },
                    valueRange = 0.15f..0.7f,
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(s.animationsLabel, style = MaterialTheme.typography.bodyMedium)
                    Switch(
                        checked = config.animations,
                        onCheckedChange = { onUpdateConfig(JSONObject().put("animations", it)) },
                    )
                }

                Spacer(Modifier.height(2.dp))
                Text(s.languageLabel, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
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
                            shape = RoundedCornerShape(999.dp),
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
    packRevision: Long,
    input: String,
    onInputChange: (String) -> Unit,
    sending: Boolean,
    messages: List<ChatEntry>,
    onSend: (String) -> Unit,
    onClearMessages: () -> Unit,
    onGoAiSettings: () -> Unit,
    onMemoryCleared: () -> Unit,
    onMemoryClearFailed: () -> Unit,
) {
    val emptyBitmap = rememberPreviewBitmap(activePack, packRevision, "paw")
    var showClearChatConfirm by remember { mutableStateOf(false) }
    val listState = rememberLazyListState()

    LaunchedEffect(messages.size) {
        if (messages.isNotEmpty()) {
            listState.animateScrollToItem(messages.lastIndex)
        }
    }

    if (showClearChatConfirm) {
        AlertDialog(
            onDismissRequest = { showClearChatConfirm = false },
            title = { Text(s.confirmClearMemoryTitle) },
            text = { Text(s.confirmClearMemoryBody(activePack)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        showClearChatConfirm = false
                        val ok = HakimiNative.resetMemory(activePack)
                        if (ok) {
                            onClearMessages()
                            onMemoryCleared()
                        } else {
                            onMemoryClearFailed()
                        }
                    },
                ) {
                    Text(s.confirmBtn, color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { showClearChatConfirm = false }) {
                    Text(s.cancelBtn)
                }
            },
        )
    }

    Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Surface(
                color = MaterialTheme.colorScheme.surfaceVariant,
                shape = RoundedCornerShape(999.dp),
            ) {
                Text(
                    s.packLabel(activePack),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                )
            }
            TextButton(onClick = { showClearChatConfirm = true }) {
                Icon(Icons.Default.DeleteSweep, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(4.dp))
                Text(s.clearMemoryBtn)
            }
        }

        if (!aiConfigured) {
            Surface(
                color = MaterialTheme.colorScheme.surface,
                shape = RoundedCornerShape(16.dp),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.secondary.copy(alpha = 0.5f)),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(s.configureAiPrompt, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f))
                    Spacer(Modifier.width(8.dp))
                    Button(onClick = onGoAiSettings, shape = RoundedCornerShape(999.dp)) {
                        Text(s.configureBtn)
                    }
                }
            }
        }

        if (messages.isEmpty()) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                contentAlignment = Alignment.Center,
            ) {
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                    modifier = Modifier.padding(24.dp),
                ) {
                    if (emptyBitmap != null) {
                        Image(
                            bitmap = emptyBitmap,
                            contentDescription = null,
                            modifier = Modifier.size(92.dp),
                            contentScale = ContentScale.Fit,
                        )
                    }
                    Text(
                        text = s.chatEmptyHint,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        } else {
            LazyColumn(
                state = listState,
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(messages, key = { it.id }) { entry ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = if (entry.isUser) Arrangement.End else Arrangement.Start,
                    ) {
                        Surface(
                            color = if (entry.isUser) MaterialTheme.colorScheme.primaryContainer
                            else MaterialTheme.colorScheme.surface,
                            shape = if (entry.isUser) RoundedCornerShape(18.dp, 18.dp, 4.dp, 18.dp)
                            else RoundedCornerShape(18.dp, 18.dp, 18.dp, 4.dp),
                            border = if (entry.isUser) null
                            else BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                            modifier = Modifier.widthIn(max = 300.dp),
                        ) {
                            Column(
                                Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Text(
                                    text = if (entry.isUser) s.youLabel else "${entry.packId ?: activePack} · ${entry.mood ?: "wink"}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = if (entry.isUser) MaterialTheme.colorScheme.onPrimaryContainer.copy(alpha = 0.78f)
                                    else MaterialTheme.colorScheme.secondary,
                                )
                                Text(entry.title, style = MaterialTheme.typography.bodyMedium)
                                entry.detail?.let { d ->
                                    Text(
                                        d,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .imePadding(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OutlinedTextField(
                value = input,
                onValueChange = onInputChange,
                placeholder = { Text(s.chatPlaceholder) },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                keyboardActions = KeyboardActions(
                    onSend = {
                        val prompt = input.trim()
                        if (!sending && prompt.isNotEmpty()) {
                            onSend(prompt)
                        }
                    }
                ),
                shape = RoundedCornerShape(24.dp),
                modifier = Modifier.weight(1f),
                singleLine = true,
            )
            FilledIconButton(
                enabled = !sending && input.isNotBlank(),
                modifier = Modifier.size(48.dp),
                onClick = {
                    val prompt = input.trim()
                    if (prompt.isNotEmpty()) {
                        onSend(prompt)
                    }
                },
            ) {
                Icon(Icons.AutoMirrored.Filled.Send, contentDescription = s.sendBtn)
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
    var pendingResetPackId by remember { mutableStateOf<String?>(null) }

    pendingResetPackId?.let { targetPackId ->
        AlertDialog(
            onDismissRequest = { pendingResetPackId = null },
            title = { Text(s.confirmResetPackMemoryTitle) },
            text = { Text(s.confirmResetPackMemoryBody(targetPackId)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        pendingResetPackId = null
                        onResetMemory(targetPackId)
                    },
                ) {
                    Text(s.confirmBtn, color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { pendingResetPackId = null }) {
                    Text(s.cancelBtn)
                }
            },
        )
    }

    Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button(
                onClick = onImportZip,
                shape = RoundedCornerShape(999.dp),
                modifier = Modifier.weight(1f),
            ) {
                Icon(Icons.Default.UploadFile, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(6.dp))
                Text(s.importZipBtn)
            }
            FilledTonalButton(
                onClick = onReload,
                shape = RoundedCornerShape(999.dp),
            ) {
                Icon(Icons.Default.Refresh, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(4.dp))
                Text(s.reloadBtn)
            }
        }
        Text(
            text = s.externalDirHint(packsDirHint),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(packs, key = { it.id }) { pack ->
                val borderColor = when {
                    pack.active -> MaterialTheme.colorScheme.primary
                    !pack.valid -> MaterialTheme.colorScheme.error.copy(alpha = 0.6f)
                    else -> MaterialTheme.colorScheme.outlineVariant
                }
                val badgeBg = when {
                    pack.active -> MaterialTheme.colorScheme.tertiary.copy(alpha = 0.18f)
                    !pack.valid -> MaterialTheme.colorScheme.error.copy(alpha = 0.18f)
                    pack.isBuiltin -> MaterialTheme.colorScheme.primaryContainer
                    else -> MaterialTheme.colorScheme.surfaceVariant
                }
                val badgeFg = when {
                    pack.active -> MaterialTheme.colorScheme.tertiary
                    !pack.valid -> MaterialTheme.colorScheme.error
                    pack.isBuiltin -> MaterialTheme.colorScheme.onPrimaryContainer
                    else -> MaterialTheme.colorScheme.primary
                }
                Surface(
                    color = MaterialTheme.colorScheme.surface,
                    shape = RoundedCornerShape(18.dp),
                    border = BorderStroke(if (pack.active) 1.5.dp else 1.dp, borderColor),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(pack.name, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
                                Text(
                                    text = if (pack.version.isBlank()) pack.id else "${pack.id} · v${pack.version}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            Surface(color = badgeBg, shape = RoundedCornerShape(999.dp)) {
                                Text(
                                    text = when {
                                        pack.active -> s.statusActive
                                        pack.isBuiltin -> s.statusBuiltin
                                        pack.valid -> s.statusValid
                                        else -> s.statusInvalid
                                    },
                                    style = MaterialTheme.typography.labelSmall,
                                    color = badgeFg,
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                                )
                            }
                        }
                        if (pack.description.isNotBlank()) {
                            Text(
                                pack.description,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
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
                                Button(
                                    onClick = { onActivate(pack.id) },
                                    shape = RoundedCornerShape(999.dp),
                                ) { Text(s.usePackBtn) }
                            }
                            OutlinedButton(
                                onClick = { pendingResetPackId = pack.id },
                                shape = RoundedCornerShape(999.dp),
                            ) {
                                Text(s.resetMemoryBtn)
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AiTab(
    s: UiStrings,
    resolvedLang: AppLang,
    config: PetConfigSnapshot,
    providers: List<ProviderPreset>,
    formats: List<String>,
    onSave: (JSONObject) -> Unit,
    onTestAi: (JSONObject) -> Unit,
) {
    var aiEnabled by remember(config) { mutableStateOf(config.aiEnabled) }
    var providerId by remember(config) { mutableStateOf(config.aiProvider) }
    var apiFormat by remember(config) { mutableStateOf(config.aiFormat) }
    var baseUrl by remember(config) { mutableStateOf(config.aiBaseUrl) }
    var apiKey by remember(config) { mutableStateOf(config.aiApiKey) }
    var model by remember(config) { mutableStateOf(config.aiModel) }
    var persistContext by remember(config) { mutableStateOf(config.aiPersistContext) }
    var memoryUnlimited by remember(config) { mutableStateOf(config.aiMemoryUnlimited) }
    var memoryTurnsText by remember(config) { mutableStateOf(config.aiMemoryTurns.toString()) }
    var memoryTtlText by remember(config) { mutableStateOf(config.aiMemoryTtlMins.toString()) }
    var memoryContextCharsText by remember(config) { mutableStateOf(config.aiMemoryContextChars.toString()) }
    var memorySummaryCharsText by remember(config) { mutableStateOf(config.aiMemorySummaryChars.toString()) }
    var memoryCompactRatio by remember(config) { mutableStateOf(config.aiMemoryCompactRatio.toFloat()) }
    var providerMenuOpen by remember { mutableStateOf(false) }
    var formatMenuOpen by remember { mutableStateOf(false) }
    val useZhLabel = resolvedLang == AppLang.ZH_CN || resolvedLang == AppLang.ZH_TW
    val currentPreset = providers.find { it.id == providerId }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Surface(
            color = MaterialTheme.colorScheme.surface,
            shape = RoundedCornerShape(20.dp),
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(s.ambientAiTitle, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                    Switch(checked = aiEnabled, onCheckedChange = { aiEnabled = it })
                }

                Box {
                    OutlinedButton(
                        onClick = { providerMenuOpen = true },
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        val label = currentPreset?.let { if (useZhLabel) it.labelZh else it.labelEn } ?: providerId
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
                    OutlinedButton(
                        onClick = { formatMenuOpen = true },
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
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
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                OutlinedTextField(
                    value = apiKey,
                    onValueChange = { apiKey = it },
                    label = { Text(s.apiKeyLabel) },
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Password,
                        autoCorrectEnabled = false,
                    ),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                OutlinedTextField(
                    value = model,
                    onValueChange = { model = it },
                    label = { Text(s.modelLabel) },
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                if (currentPreset != null && currentPreset.models.isNotEmpty()) {
                    Text(
                        s.recommendedModelsLabel,
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        currentPreset.models.take(6).forEach { m ->
                            SuggestionChip(
                                onClick = { model = m },
                                label = { Text(m, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                                shape = RoundedCornerShape(999.dp),
                            )
                        }
                    }
                }

                HorizontalDivider(modifier = Modifier.padding(vertical = 4.dp))
                Text(
                    s.memorySectionTitle,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.SemiBold,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(s.persistContextLabel, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
                    Switch(checked = persistContext, onCheckedChange = { persistContext = it })
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(s.memoryUnlimitedLabel, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
                    Switch(checked = memoryUnlimited, onCheckedChange = { memoryUnlimited = it })
                }
                OutlinedTextField(
                    value = memoryTurnsText,
                    onValueChange = { memoryTurnsText = it.filter(Char::isDigit) },
                    label = { Text(s.memoryTurnsLabel) },
                    enabled = !memoryUnlimited,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                OutlinedTextField(
                    value = memoryTtlText,
                    onValueChange = { memoryTtlText = it.filter(Char::isDigit) },
                    label = { Text(s.memoryTtlLabel) },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                OutlinedTextField(
                    value = memoryContextCharsText,
                    onValueChange = { memoryContextCharsText = it.filter(Char::isDigit) },
                    label = { Text(s.memoryContextCharsLabel) },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                OutlinedTextField(
                    value = memorySummaryCharsText,
                    onValueChange = { memorySummaryCharsText = it.filter(Char::isDigit) },
                    label = { Text(s.memorySummaryCharsLabel) },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                )
                val compactRatioInt = memoryCompactRatio.roundToInt().coerceIn(50, 100)
                SliderHeader(
                    label = s.memoryCompactRatioLabel(compactRatioInt).substringBefore("：").substringBefore(":"),
                    valueText = "$compactRatioInt%",
                )
                Slider(
                    value = memoryCompactRatio,
                    onValueChange = { memoryCompactRatio = it },
                    valueRange = 50f..100f,
                )

                val buildAiPatch: () -> JSONObject = {
                    val turns = (memoryTurnsText.toIntOrNull() ?: config.aiMemoryTurns).coerceIn(0, 500)
                    val ttlMins = (memoryTtlText.toLongOrNull() ?: config.aiMemoryTtlMins).coerceIn(0L, 10_080L)
                    val contextChars = (memoryContextCharsText.toIntOrNull() ?: config.aiMemoryContextChars).coerceIn(4_000, 512_000)
                    val summaryChars = (memorySummaryCharsText.toIntOrNull() ?: config.aiMemorySummaryChars).coerceIn(400, 32_000)
                    val compactRatio = memoryCompactRatio.roundToInt().coerceIn(50, 100)
                    val aiObj = JSONObject()
                        .put("enabled", aiEnabled)
                        .put("provider", providerId)
                        .put("api_format", apiFormat)
                        .put("base_url", baseUrl)
                        .put("api_key", apiKey)
                        .put("model", model)
                        .put("persist_context", persistContext)
                        .put("memory_turns", turns)
                        .put("memory_unlimited", memoryUnlimited)
                        .put("memory_ttl_mins", ttlMins)
                        .put("memory_context_chars", contextChars)
                        .put("memory_summary_chars", summaryChars)
                        .put("memory_compact_ratio", compactRatio)
                    JSONObject().put("ai", aiObj)
                }

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    Button(
                        onClick = { onSave(buildAiPatch()) },
                        shape = RoundedCornerShape(999.dp),
                        modifier = Modifier.weight(1f),
                    ) { Text(s.saveBtn) }
                    FilledTonalButton(
                        onClick = { onTestAi(buildAiPatch()) },
                        shape = RoundedCornerShape(999.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        Text(s.testAiBtn)
                    }
                }
            }
        }
    }
}

@Composable
private fun AboutDialog(
    s: UiStrings,
    activePack: String,
    packRevision: Long,
    onDismiss: () -> Unit,
    onCheckUpdate: () -> Unit,
) {
    val aboutBitmap = rememberPreviewBitmap(activePack, packRevision, "love")
    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (aboutBitmap != null) {
                    Image(
                        bitmap = aboutBitmap,
                        contentDescription = null,
                        modifier = Modifier.size(44.dp),
                        contentScale = ContentScale.Fit,
                    )
                }
                Text(s.aboutTitle, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            }
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    s.versionLabel(BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE),
                    style = MaterialTheme.typography.bodyMedium,
                )
                Text(
                    s.packageLabel(BuildConfig.APPLICATION_ID),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    s.updateNote,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (BuildConfig.ENABLE_SELF_UPDATE) {
                    Spacer(Modifier.height(4.dp))
                    OutlinedButton(
                        onClick = onCheckUpdate,
                        shape = RoundedCornerShape(999.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text(s.checkUpdateBtn) }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text(s.closeBtn)
            }
        },
    )
}
