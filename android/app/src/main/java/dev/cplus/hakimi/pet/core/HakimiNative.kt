package dev.cplus.hakimi.pet.core

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import org.json.JSONArray
import org.json.JSONObject

data class FrameSnapshot(
    val mood: String,
    val spriteKey: String,
    val variantIndex: Int,
    val packId: String,
    val packRevision: Long,
    val language: String,
    val floatOffsetY: Int,
    val scaleX: Float,
    val scaleY: Float,
    val tiltRad: Float,
    val opacity: Float,
    val scale: Float,
    val stealth: Boolean,
    val dragging: Boolean,
    val aiThinking: Boolean,
    val chatInFlight: Boolean,
    val bubbleText: String?,
    val bubbleStyle: String,
    val bubbleAlpha: Float,
    val nextDelayMs: Long,
)

data class ChatReply(
    val id: Long,
    val ok: Boolean,
    val mood: String,
    val bubble: String,
    val detail: String?,
    val error: String?,
)

data class PackInfo(
    val id: String,
    val name: String,
    val version: String,
    val author: String,
    val description: String,
    val isBuiltin: Boolean,
    val valid: Boolean,
    val active: Boolean,
    val error: String?,
    val warnings: List<String>,
)

data class PackValidationResult(
    val valid: Boolean,
    val id: String?,
    val name: String?,
    val warnings: List<String>,
    val errors: List<String>,
)

data class ProviderPreset(
    val id: String,
    val labelZh: String,
    val labelEn: String,
    val baseUrl: String,
    val apiFormat: String,
    val models: List<String>,
)

data class PetConfigSnapshot(
    val version: String,
    val activePack: String,
    val packRevision: Long,
    val aiConfigured: Boolean,
    val language: String,
    val scale: Float,
    val normalOpacity: Float,
    val stealthOpacity: Float,
    val animations: Boolean,
    val lateNightCare: Boolean,
    val aiEnabled: Boolean,
    val aiProvider: String,
    val aiFormat: String,
    val aiBaseUrl: String,
    val aiApiKey: String,
    val aiModel: String,
    val aiPersona: String,
    val aiPokeChance: Float,
    val aiCooldownSec: Int,
    val aiPersistContext: Boolean,
    val aiMemoryTurns: Int,
    val aiMemoryUnlimited: Boolean,
    val aiMemoryTtlMins: Long,
    val aiMemoryContextChars: Int,
    val aiMemorySummaryChars: Int,
    val aiMemoryCompactRatio: Int,
)

object HakimiNative {
    const val POINTER_DOWN = 0
    const val POINTER_MOVE = 1
    const val POINTER_UP = 2
    const val POINTER_POKE = 3
    const val POINTER_DRAG_START = 4
    const val POINTER_DRAG_MOVE = 5
    const val POINTER_DRAG_END = 6
    const val POINTER_TOGGLE_STEALTH = 7
    const val POINTER_RANDOM_POSE = 8
    const val POINTER_CANCEL = 9

    init {
        System.loadLibrary("hakimi_pet")
    }

    @Volatile
    private var initialized = false

    private const val SPRITE_CACHE_MAX_BYTES = 12 * 1024 * 1024

    private val spriteCache = object : LruCache<String, Bitmap>(SPRITE_CACHE_MAX_BYTES) {
        override fun sizeOf(key: String, value: Bitmap): Int = value.allocationByteCount.coerceAtLeast(1)
    }

    private external fun nativeInit(configDir: String, activePackId: String?): String?
    private external fun nativeOnPointerEvent(kind: Int, x: Float, y: Float): String?
    private external fun nativeTick(dtMs: Long): String?
    private external fun nativeGetSpritePng(mood: String, variantIndex: Int): ByteArray?
    private external fun nativeSendUserMessage(text: String): String?
    private external fun nativePollReply(): String?
    private external fun nativeTestAiConnection(): String?
    private external fun nativeListPacks(): String?
    private external fun nativeSelectPack(packId: String): String?
    private external fun nativeValidatePack(path: String): String?
    private external fun nativeResetMemory(packId: String?): String?
    private external fun nativeGetConfig(): String?
    private external fun nativeUpdateConfig(patchJson: String): String?
    private external fun nativeGetProviders(): String?

    @Synchronized
    fun ensureInitialized(context: Context): FrameSnapshot {
        if (!initialized) {
            val raw = nativeInit(context.filesDir.absolutePath, null)
            val obj = parseJsonObject(raw)
            if (obj != null && obj.optBoolean("ok", true) && !obj.has("error")) {
                initialized = true
                return parseSnapshot(raw)
            }
            return parseSnapshot(raw)
        }
        return tick(0L)
    }

    fun onPointerEvent(kind: Int, x: Float = 0f, y: Float = 0f): FrameSnapshot =
        parseSnapshot(nativeOnPointerEvent(kind, x, y))

    fun tick(dtMs: Long): FrameSnapshot =
        parseSnapshot(nativeTick(dtMs))

    fun getSpriteBitmap(snapshot: FrameSnapshot): Bitmap? =
        getSpriteBitmapForMood(snapshot.packId, snapshot.packRevision, snapshot.mood, snapshot.variantIndex)

    fun getSpriteBitmapForMood(
        packId: String,
        packRevision: Long,
        mood: String,
        variantIndex: Int = 0,
        maxDimPx: Int = 512,
    ): Bitmap? {
        val key = "$packId:$packRevision:$mood:$variantIndex:$maxDimPx"
        spriteCache.get(key)?.let { return it }
        val bytes = nativeGetSpritePng(mood, variantIndex)
        if (bytes == null || bytes.isEmpty()) return null
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        val maxSrc = maxOf(bounds.outWidth, bounds.outHeight)
        var sample = 1
        while (maxDimPx > 0 && maxSrc / sample > maxDimPx) {
            sample *= 2
        }
        val opts = BitmapFactory.Options().apply { inSampleSize = sample }
        val bmp = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts) ?: return null
        spriteCache.put(key, bmp)
        return bmp
    }

    fun clearSpriteCache() {
        spriteCache.evictAll()
    }

    private fun parseJsonObject(raw: String?): JSONObject? {
        if (raw.isNullOrBlank()) return null
        return runCatching { JSONObject(raw) }.getOrNull()
    }

    fun sendUserMessage(text: String): Result<Long> {
        val obj = parseJsonObject(nativeSendUserMessage(text))
            ?: return Result.failure(IllegalStateException("Empty or invalid native response"))
        return if (obj.optBoolean("ok", false)) {
            Result.success(obj.optLong("id", 0L))
        } else {
            Result.failure(IllegalStateException(obj.optString("error", "Unknown error")))
        }
    }

    fun pollReply(): ChatReply? {
        val obj = parseJsonObject(nativePollReply()) ?: return null
        if (!obj.has("id")) return null
        return ChatReply(
            id = obj.optLong("id", 0L),
            ok = obj.optBoolean("ok", false),
            mood = obj.optString("mood", "wink"),
            bubble = obj.optString("bubble", ""),
            detail = obj.optString("detail").takeIf { !obj.isNull("detail") && it.isNotBlank() },
            error = obj.optString("error").takeIf { !obj.isNull("error") && it.isNotBlank() },
        )
    }

    fun testAiConnection(): Pair<Boolean, String> {
        val obj = parseJsonObject(nativeTestAiConnection())
            ?: return false to "Empty or invalid native response"
        return if (obj.optBoolean("ok", false)) {
            true to obj.optString("bubble", "OK")
        } else {
            false to obj.optString("error", obj.optString("bubble", "Failed"))
        }
    }

    fun listPacks(): List<PackInfo> {
        val raw = nativeListPacks()
        if (raw.isNullOrBlank()) return emptyList()
        val arr = runCatching { JSONArray(raw) }.getOrNull() ?: return emptyList()
        return buildList {
            for (i in 0 until arr.length()) {
                val o = arr.optJSONObject(i) ?: continue
                add(
                    PackInfo(
                        id = o.optString("id"),
                        name = o.optString("name"),
                        version = o.optString("version"),
                        author = o.optString("author"),
                        description = o.optString("description"),
                        isBuiltin = o.optBoolean("is_builtin", false),
                        valid = o.optBoolean("valid", false),
                        active = o.optBoolean("active", false),
                        error = o.optString("error").takeIf { !o.isNull("error") && it.isNotBlank() },
                        warnings = o.optJSONArray("warnings").toStringList(),
                    )
                )
            }
        }
    }

    fun selectPack(packId: String): Pair<Boolean, String> {
        val obj = parseJsonObject(nativeSelectPack(packId))
            ?: return false to "Empty or invalid native response"
        val ok = obj.optBoolean("ok", false)
        if (ok) {
            clearSpriteCache()
            val warns = obj.optJSONArray("warnings").toStringList()
            val suffix = if (warns.isNotEmpty()) " (${warns.size} warning(s))" else ""
            return true to "Switched to ${obj.optString("active_pack")}$suffix"
        }
        return false to obj.optString("error", "Failed to switch pack")
    }

    fun validatePack(path: String): PackValidationResult {
        val obj = parseJsonObject(nativeValidatePack(path))
            ?: return PackValidationResult(false, null, null, emptyList(), listOf("Empty or invalid native response"))
        return PackValidationResult(
            valid = obj.optBoolean("valid", false),
            id = obj.optString("id").takeIf { !obj.isNull("id") && it.isNotBlank() },
            name = obj.optString("name").takeIf { !obj.isNull("name") && it.isNotBlank() },
            warnings = obj.optJSONArray("warnings").toStringList(),
            errors = obj.optJSONArray("errors").toStringList(),
        )
    }

    fun resetMemory(packId: String? = null): Boolean {
        val obj = parseJsonObject(nativeResetMemory(packId)) ?: return false
        return obj.optBoolean("ok", false)
    }

    fun getConfig(): PetConfigSnapshot {
        val root = parseJsonObject(nativeGetConfig()) ?: JSONObject()
        val cfg = root.optJSONObject("config") ?: JSONObject()
        val ai = cfg.optJSONObject("ai") ?: JSONObject()
        return PetConfigSnapshot(
            version = root.optString("version", "0.6.2"),
            activePack = root.optString("active_pack", "hakimi"),
            packRevision = root.optLong("pack_revision", 1L),
            aiConfigured = root.optBoolean("ai_configured", false),
            language = cfg.optString("language", "zh-CN"),
            scale = cfg.optDouble("scale", 1.0).toFloat(),
            normalOpacity = cfg.optDouble("normal_opacity", 1.0).toFloat(),
            stealthOpacity = cfg.optDouble("stealth_opacity", 0.36).toFloat(),
            animations = cfg.optBoolean("animations", true),
            lateNightCare = cfg.optBoolean("late_night_care", true),
            aiEnabled = ai.optBoolean("enabled", false),
            aiProvider = ai.optString("provider", "openai"),
            aiFormat = ai.optString("api_format", "auto"),
            aiBaseUrl = ai.optString("base_url", "https://api.openai.com/v1"),
            aiApiKey = ai.optString("api_key", ""),
            aiModel = ai.optString("model", "gpt-4o-mini"),
            aiPersona = ai.optString("persona", ""),
            aiPokeChance = ai.optDouble("poke_chance", 0.35).toFloat(),
            aiCooldownSec = ai.optInt("cooldown_sec", 45),
            aiPersistContext = ai.optBoolean("persist_context", true),
            aiMemoryTurns = ai.optInt("memory_turns", 8),
            aiMemoryUnlimited = ai.optBoolean("memory_unlimited", false),
            aiMemoryTtlMins = ai.optLong("memory_ttl_mins", 120L),
            aiMemoryContextChars = ai.optInt("memory_context_chars", 48000),
            aiMemorySummaryChars = ai.optInt("memory_summary_chars", 1600),
            aiMemoryCompactRatio = ai.optInt("memory_compact_ratio", 80),
        )
    }

    fun updateConfig(patch: JSONObject): Boolean {
        val obj = parseJsonObject(nativeUpdateConfig(patch.toString())) ?: return false
        return obj.optBoolean("ok", false)
    }

    fun getProviders(): Pair<List<ProviderPreset>, List<String>> {
        val root = parseJsonObject(nativeGetProviders()) ?: return emptyList<ProviderPreset>() to emptyList()
        val pArr = root.optJSONArray("providers")
        val providers = buildList {
            if (pArr != null) {
                for (i in 0 until pArr.length()) {
                    val o = pArr.optJSONObject(i) ?: continue
                    add(
                        ProviderPreset(
                            id = o.optString("id"),
                            labelZh = o.optString("label_zh"),
                            labelEn = o.optString("label_en"),
                            baseUrl = o.optString("base_url"),
                            apiFormat = o.optString("api_format"),
                            models = o.optJSONArray("models").toStringList(),
                        )
                    )
                }
            }
        }
        val formats = root.optJSONArray("formats").toStringList()
        return providers to formats
    }

    private fun parseSnapshot(raw: String?): FrameSnapshot {
        val obj = parseJsonObject(raw) ?: JSONObject()
        return FrameSnapshot(
            mood = obj.optString("mood", "wink"),
            spriteKey = obj.optString("sprite_key", "hakimi:1:wink:0"),
            variantIndex = obj.optInt("variant_index", 0),
            packId = obj.optString("pack_id", "hakimi"),
            packRevision = obj.optLong("pack_revision", 1L),
            language = obj.optString("language", "zh-CN"),
            floatOffsetY = obj.optInt("float_offset_y", 0),
            scaleX = obj.optDouble("scale_x", 1.0).toFloat(),
            scaleY = obj.optDouble("scale_y", 1.0).toFloat(),
            tiltRad = obj.optDouble("tilt_rad", 0.0).toFloat(),
            opacity = obj.optDouble("opacity", 1.0).toFloat(),
            scale = obj.optDouble("scale", 1.0).toFloat(),
            stealth = obj.optBoolean("stealth", false),
            dragging = obj.optBoolean("dragging", false),
            aiThinking = obj.optBoolean("ai_thinking", false),
            chatInFlight = obj.optBoolean("chat_in_flight", false),
            bubbleText = obj.optString("bubble_text").takeIf { !obj.isNull("bubble_text") && it.isNotBlank() },
            bubbleStyle = obj.optString("bubble_style", "normal"),
            bubbleAlpha = obj.optDouble("bubble_alpha", 0.0).toFloat(),
            nextDelayMs = obj.optLong("next_delay_ms", 120L).coerceIn(16L, 450L),
        )
    }

    private fun JSONArray?.toStringList(): List<String> {
        if (this == null) return emptyList()
        return buildList {
            for (i in 0 until length()) {
                val s = optString(i)
                if (s.isNotBlank()) add(s)
            }
        }
    }
}
