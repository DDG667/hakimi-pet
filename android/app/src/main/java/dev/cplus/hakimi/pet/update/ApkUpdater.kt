package dev.cplus.hakimi.pet.update

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import dev.cplus.hakimi.pet.BuildConfig
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

object ApkUpdater {
    private const val LATEST_API = "https://api.github.com/repos/DDG667/hakimi-pet/releases/latest"
    private const val ALLOWED_REPO_PATH = "/DDG667/hakimi-pet/"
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
        val uri = runCatching { URL(raw) }.getOrNull() ?: return false
        if (uri.protocol != "https") return false
        val host = uri.host.lowercase()
        if (host !in ALLOWED_HOSTS) return false
        if (isApi && !uri.path.startsWith("/repos$ALLOWED_REPO_PATH")) return false
        if (!isApi && host == "github.com" && !uri.path.startsWith(ALLOWED_REPO_PATH)) return false
        return true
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
            val conn = (URL(LATEST_API).openConnection() as HttpURLConnection).apply {
                connectTimeout = 8000
                readTimeout = 8000
                setRequestProperty("Accept", "application/vnd.github+json")
                setRequestProperty("User-Agent", "hakimi-pet-android/${BuildConfig.VERSION_NAME}")
            }
            val code = conn.responseCode
            if (code !in 200..299) {
                return UpdateCheckResult(false, BuildConfig.VERSION_NAME, message = "HTTP $code checking release")
            }
            val body = conn.inputStream.bufferedReader().use { it.readText() }
            val json = JSONObject(body)
            val tag = json.optString("tag_name", BuildConfig.VERSION_NAME)
            val assets = json.optJSONArray("assets")
            var apkUrl: String? = null
            var shaUrl: String? = null
            if (assets != null) {
                for (i in 0 until assets.length()) {
                    val a = assets.optJSONObject(i) ?: continue
                    val name = a.optString("name")
                    val dl = a.optString("browser_download_url")
                    if (name.endsWith(".apk") && name.contains("arm64") && isAllowedUrl(dl)) {
                        apkUrl = dl
                    } else if (name.endsWith(".apk") && apkUrl == null && isAllowedUrl(dl)) {
                        apkUrl = dl
                    } else if (name.endsWith(".apk.sha256") && isAllowedUrl(dl)) {
                        shaUrl = dl
                    }
                }
            }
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
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !context.packageManager.canRequestPackageInstalls()) {
            val permIntent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${context.packageName}"),
            ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            context.startActivity(permIntent)
            return false to "Please allow installing unknown apps, then tap Update again"
        }

        return runCatching {
            val updatesDir = File(context.cacheDir, "updates").apply { mkdirs() }
            val apkFile = File(updatesDir, "hakimi-pet-update.apk")
            val digest = MessageDigest.getInstance("SHA-256")
            val conn = (URL(apkUrl).openConnection() as HttpURLConnection).apply {
                connectTimeout = 10000
                readTimeout = 30000
                instanceFollowRedirects = true
            }
            conn.inputStream.buffered().use { input ->
                apkFile.outputStream().buffered().use { output ->
                    val buf = ByteArray(16 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        digest.update(buf, 0, n)
                        output.write(buf, 0, n)
                    }
                }
            }

            val actualSha = digest.digest().joinToString("") { "%02x".format(it) }
            if (sha256Url != null && isAllowedUrl(sha256Url)) {
                val shaText = (URL(sha256Url).openConnection() as HttpURLConnection).run {
                    connectTimeout = 8000
                    readTimeout = 8000
                    inputStream.bufferedReader().use { it.readText().trim() }
                }
                val expectedSha = shaText.split(Regex("\\s+")).firstOrNull()?.lowercase()
                if (expectedSha != null && expectedSha.length == 64 && expectedSha != actualSha) {
                    apkFile.delete()
                    return false to "SHA-256 mismatch! Download aborted."
                }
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
            false to "Download failed: ${it.message}"
        }
    }
}
