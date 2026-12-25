package dev.cplus.hakimi.pet.update

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import dev.cplus.hakimi.pet.BuildConfig
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.HttpURLConnection
import java.net.SocketTimeoutException
import java.net.URL
import java.security.MessageDigest
import java.util.Locale
import java.util.concurrent.atomic.AtomicBoolean

object ApkUpdater {
    private const val LATEST_API = "https://api.github.com/repos/DDG667/hakimi-pet/releases/latest"
    private const val ALLOWED_REPO_PATH = "/DDG667/hakimi-pet/"
    private const val MAX_REDIRECTS = 5
    private const val MAX_API_BYTES = 1024 * 1024
    private const val MAX_APK_BYTES = 64L * 1024L * 1024L
    private const val MAX_SHA256_BYTES = 16 * 1024
    private val updateInProgress = AtomicBoolean(false)
    private val SHA256_HEX_REGEX = Regex("^[0-9a-f]{64}$")
    private val ALLOWED_HOSTS = setOf(
        "api.github.com",
        "github.com",
        "objects.githubusercontent.com",
        "release-assets.githubusercontent.com",
        "github-releases.githubusercontent.com",
    )

    data class UpdateCheckResult(
        val updateAvailable: Boolean,
        val latestVersion: String,
        val apkUrl: String? = null,
        val sha256Url: String? = null,
        val message: String,
    )

    private fun isAllowedUrl(raw: String, isApi: Boolean = false): Boolean {
        val url = runCatching { URL(raw) }.getOrNull() ?: return false
        val jUri = runCatching { url.toURI() }.getOrNull() ?: return false
        if (url.protocol.lowercase(Locale.ROOT) != "https") return false
        if (url.port != -1 && url.port != 443) return false
        if (url.userInfo != null || jUri.rawUserInfo != null) return false
        val path = url.path.orEmpty()
        val rawPath = jUri.rawPath.orEmpty()
        val decodedPath = jUri.path.orEmpty()
        if (path.split('/').any { it == ".." } ||
            rawPath.split('/').any { it == ".." } ||
            decodedPath.split('/').any { it == ".." }
        ) {
            return false
        }
        val host = url.host.lowercase(Locale.ROOT)
        val uriHost = jUri.host?.lowercase(Locale.ROOT) ?: return false
        if (uriHost != host) return false
        if (host !in ALLOWED_HOSTS) return false
        if (isApi && (host != "api.github.com" || !decodedPath.startsWith("/repos$ALLOWED_REPO_PATH"))) {
            return false
        }
        if (!isApi && host == "github.com" && !decodedPath.startsWith(ALLOWED_REPO_PATH)) return false
        return true
    }

    private fun checkBudgetRemainingMs(deadlineNs: Long, totalTimeoutMs: Long): Long {
        val remainingMs = (deadlineNs - System.nanoTime()) / 1_000_000L
        if (remainingMs <= 0L) {
            throw SocketTimeoutException("Request timed out after ${totalTimeoutMs}ms")
        }
        return remainingMs
    }

    private fun openAllowedConnection(
        initialUrl: String,
        connectTimeoutMs: Int,
        readTimeoutMs: Int,
        totalTimeoutMs: Long,
        deadlineNs: Long,
        isApi: Boolean = false,
        headers: Map<String, String> = emptyMap(),
    ): HttpURLConnection {
        val initialHost = runCatching { URL(initialUrl).host.lowercase(Locale.ROOT) }.getOrDefault("")
        var currentUrl = initialUrl
        for (hop in 0..MAX_REDIRECTS) {
            if (!isAllowedUrl(currentUrl, isApi)) {
                throw SecurityException("Rejected non-allowlisted URL")
            }
            val remainingMs = checkBudgetRemainingMs(deadlineNs, totalTimeoutMs)
            val parsedCurrent = URL(currentUrl)
            val sameHost = parsedCurrent.host.lowercase(Locale.ROOT) == initialHost
            val conn = (parsedCurrent.openConnection() as HttpURLConnection).apply {
                connectTimeout = minOf(connectTimeoutMs.toLong(), remainingMs).toInt().coerceAtLeast(1)
                readTimeout = minOf(readTimeoutMs.toLong(), remainingMs).toInt().coerceAtLeast(1)
                instanceFollowRedirects = false
                if (sameHost) {
                    for ((k, v) in headers) {
                        setRequestProperty(k, v)
                    }
                }
            }
            val code = conn.responseCode
            if (code in 200..299) {
                val postRemainingMs = try {
                    checkBudgetRemainingMs(deadlineNs, totalTimeoutMs)
                } catch (e: SocketTimeoutException) {
                    conn.disconnect()
                    throw e
                }
                conn.readTimeout = minOf(readTimeoutMs.toLong(), postRemainingMs).toInt().coerceAtLeast(1)
                return conn
            }
            if (code in listOf(301, 302, 303, 307, 308)) {
                val location = conn.getHeaderField("Location")
                conn.disconnect()
                if (location.isNullOrBlank()) {
                    throw IllegalStateException("HTTP $code redirect missing Location header")
                }
                if (hop == MAX_REDIRECTS) {
                    throw IllegalStateException("Too many redirects (max $MAX_REDIRECTS)")
                }
                val nextUrl = URL(parsedCurrent, location).toString()
                if (!isAllowedUrl(nextUrl, isApi)) {
                    throw SecurityException("Rejected redirect to non-allowlisted URL")
                }
                currentUrl = nextUrl
                continue
            }
            conn.disconnect()
            throw IllegalStateException("HTTP $code")
        }
        throw IllegalStateException("Too many redirects (max $MAX_REDIRECTS)")
    }

    private fun parseVersion(raw: String): Triple<Int, Int, Int>? {
        val clean = raw.trim().removePrefix("v").removePrefix("V").substringBefore('-').substringBefore('+')
        val parts = clean.split('.')
        if (parts.size < 2) return null
        val major = parts[0].toIntOrNull() ?: return null
        val minor = parts[1].toIntOrNull() ?: return null
        val patch = parts.getOrNull(2)?.toIntOrNull() ?: 0
        return Triple(major, minor, patch)
    }

    private fun isNewer(latest: String, current: String): Boolean {
        val l = parseVersion(latest) ?: return false
        val c = parseVersion(current) ?: return false
        return when {
            l.first != c.first -> l.first > c.first
            l.second != c.second -> l.second > c.second
            else -> l.third > c.third
        }
    }

    fun checkLatest(): UpdateCheckResult {
        if (!BuildConfig.ENABLE_SELF_UPDATE) {
            return UpdateCheckResult(false, BuildConfig.VERSION_NAME, message = "Self-update disabled in this build")
        }
        return runCatching {
            val totalTimeoutMs = 25_000L
            val deadlineNs = System.nanoTime() + totalTimeoutMs * 1_000_000L
            val conn = openAllowedConnection(
                LATEST_API,
                connectTimeoutMs = 8000,
                readTimeoutMs = 8000,
                totalTimeoutMs = totalTimeoutMs,
                deadlineNs = deadlineNs,
                isApi = true,
                headers = mapOf(
                    "Accept" to "application/vnd.github+json",
                    "User-Agent" to "hakimi-pet-android/${BuildConfig.VERSION_NAME}",
                ),
            )
            val body = try {
                val declaredLen = conn.contentLengthLong
                if (declaredLen > MAX_API_BYTES) {
                    throw IllegalStateException("API response exceeds 1 MiB limit")
                }
                conn.inputStream.buffered().use { input ->
                    val out = ByteArrayOutputStream()
                    val buf = ByteArray(8 * 1024)
                    var readTotal = 0
                    while (true) {
                        checkBudgetRemainingMs(deadlineNs, totalTimeoutMs)
                        val n = input.read(buf)
                        if (n <= 0) break
                        readTotal += n
                        if (readTotal > MAX_API_BYTES) {
                            throw IllegalStateException("API response exceeds 1 MiB limit")
                        }
                        out.write(buf, 0, n)
                    }
                    out.toString(Charsets.UTF_8.name())
                }
            } finally {
                conn.disconnect()
            }
            val json = JSONObject(body)
            val tag = json.optString("tag_name", BuildConfig.VERSION_NAME)
            val assets = json.optJSONArray("assets")
            var selectedApkName: String? = null
            var apkUrl: String? = null
            val shaByName = mutableMapOf<String, String>()
            if (assets != null) {
                for (i in 0 until assets.length()) {
                    val a = assets.optJSONObject(i) ?: continue
                    val name = a.optString("name")
                    val dl = a.optString("browser_download_url")
                    if (name.endsWith(".apk") && name.contains("arm64") && isAllowedUrl(dl)) {
                        selectedApkName = name
                        apkUrl = dl
                    } else if (name.endsWith(".apk") && apkUrl == null && isAllowedUrl(dl)) {
                        selectedApkName = name
                        apkUrl = dl
                    } else if (name.endsWith(".apk.sha256") && isAllowedUrl(dl)) {
                        shaByName[name] = dl
                    }
                }
            }
            val shaUrl = selectedApkName?.let { shaByName["$it.sha256"] }
            val newer = isNewer(tag, BuildConfig.VERSION_NAME)
            val msg = when {
                newer && apkUrl != null -> "Update available: $tag"
                newer -> "Release $tag found, no APK asset uploaded yet"
                else -> "Already up to date (${BuildConfig.VERSION_NAME})"
            }
            UpdateCheckResult(newer && apkUrl != null, tag, apkUrl, shaUrl, msg)
        }.getOrElse {
            UpdateCheckResult(false, BuildConfig.VERSION_NAME, message = "Check failed: ${it.message}")
        }
    }

    fun downloadAndInstall(context: Context, apkUrl: String, sha256Url: String?): Pair<Boolean, String> {
        if (!BuildConfig.ENABLE_SELF_UPDATE) {
            return false to "Self-update disabled in this build"
        }
        if (!isAllowedUrl(apkUrl)) {
            return false to "Rejected non-allowlisted download URL"
        }
        if (sha256Url.isNullOrBlank() || !isAllowedUrl(sha256Url)) {
            return false to "Missing or invalid SHA-256 checksum URL; update aborted."
        }
        if (!updateInProgress.compareAndSet(false, true)) {
            return false to "Update already in progress"
        }
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !context.packageManager.canRequestPackageInstalls()) {
                val permIntent = Intent(
                    Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:${context.packageName}"),
                ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                val opened = runCatching { context.startActivity(permIntent) }.isSuccess
                return false to if (opened) {
                    "Please allow installing unknown apps, then tap Update again"
                } else {
                    "Cannot open unknown-app install settings on this device"
                }
            }

            val updatesDir = File(context.cacheDir, "updates").apply { mkdirs() }
            val apkFile = File(updatesDir, "hakimi-pet-update.apk")
            val tempApk = File.createTempFile("update-", ".tmp", updatesDir)
            return runCatching {
                val digest = MessageDigest.getInstance("SHA-256")
                val apkTimeoutMs = 90_000L
                val apkDeadlineNs = System.nanoTime() + apkTimeoutMs * 1_000_000L
                val conn = openAllowedConnection(
                    apkUrl,
                    connectTimeoutMs = 10000,
                    readTimeoutMs = 30000,
                    totalTimeoutMs = apkTimeoutMs,
                    deadlineNs = apkDeadlineNs,
                )
                try {
                    val declaredLen = conn.contentLengthLong
                    if (declaredLen > MAX_APK_BYTES) {
                        tempApk.delete()
                        return false to "APK exceeds 64 MiB size limit"
                    }
                    var totalBytes = 0L
                    conn.inputStream.buffered().use { input ->
                        tempApk.outputStream().buffered().use { output ->
                            val buf = ByteArray(16 * 1024)
                            while (true) {
                                checkBudgetRemainingMs(apkDeadlineNs, apkTimeoutMs)
                                val n = input.read(buf)
                                if (n <= 0) break
                                totalBytes += n
                                if (totalBytes > MAX_APK_BYTES) {
                                    tempApk.delete()
                                    return false to "APK exceeds 64 MiB size limit"
                                }
                                digest.update(buf, 0, n)
                                output.write(buf, 0, n)
                            }
                        }
                    }
                } finally {
                    conn.disconnect()
                }

                val actualSha = digest.digest().joinToString("") { "%02x".format(it) }
                val shaTimeoutMs = 20_000L
                val shaDeadlineNs = System.nanoTime() + shaTimeoutMs * 1_000_000L
                val shaConn = openAllowedConnection(
                    sha256Url,
                    connectTimeoutMs = 8000,
                    readTimeoutMs = 8000,
                    totalTimeoutMs = shaTimeoutMs,
                    deadlineNs = shaDeadlineNs,
                )
                val shaBytes = try {
                    if (shaConn.contentLengthLong > MAX_SHA256_BYTES) {
                        tempApk.delete()
                        return false to "SHA-256 file exceeds 16 KiB limit; update aborted."
                    }
                    shaConn.inputStream.buffered().use { input ->
                        val out = ByteArrayOutputStream()
                        val buf = ByteArray(1024)
                        var readTotal = 0
                        while (true) {
                            checkBudgetRemainingMs(shaDeadlineNs, shaTimeoutMs)
                            val n = input.read(buf)
                            if (n <= 0) break
                            readTotal += n
                            if (readTotal > MAX_SHA256_BYTES) {
                                tempApk.delete()
                                return false to "SHA-256 file exceeds 16 KiB limit; update aborted."
                            }
                            out.write(buf, 0, n)
                        }
                        out.toByteArray()
                    }
                } finally {
                    shaConn.disconnect()
                }
                val shaText = shaBytes.toString(Charsets.UTF_8).trim()
                val expectedSha = shaText.split(Regex("\\s+")).firstOrNull()?.lowercase(Locale.ROOT)
                if (expectedSha == null || !SHA256_HEX_REGEX.matches(expectedSha)) {
                    tempApk.delete()
                    return false to "Invalid SHA-256 checksum format; update aborted."
                }
                if (expectedSha != actualSha) {
                    tempApk.delete()
                    return false to "SHA-256 mismatch! Download aborted."
                }

                if (apkFile.exists()) {
                    apkFile.delete()
                }
                val promoted = tempApk.renameTo(apkFile) || runCatching {
                    tempApk.copyTo(apkFile, overwrite = true)
                    tempApk.delete()
                    true
                }.getOrDefault(false)
                if (!promoted) {
                    tempApk.delete()
                    return false to "Failed to finalize verified APK file"
                }

                val apkUri = FileProvider.getUriForFile(
                    context,
                    "${context.packageName}.fileprovider",
                    apkFile,
                )
                val installIntent = Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(apkUri, "application/vnd.android.package-archive")
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                context.startActivity(installIntent)
                true to "Launched system installer (SHA-256 verified)"
            }.getOrElse {
                tempApk.delete()
                false to "Download failed: ${it.message}"
            }.also {
                if (tempApk.exists()) tempApk.delete()
            }
        } finally {
            updateInProgress.set(false)
        }
    }
}
