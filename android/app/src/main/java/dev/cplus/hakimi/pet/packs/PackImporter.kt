package dev.cplus.hakimi.pet.packs

import android.content.Context
import android.net.Uri
import dev.cplus.hakimi.pet.core.HakimiNative
import java.io.File
import java.util.zip.ZipInputStream

object PackImporter {
    private const val MAX_TOTAL_BYTES = 24L * 1024L * 1024L
    private const val MAX_ENTRIES = 128
    private val importLock = Any()

    data class ImportResult(
        val ok: Boolean,
        val packId: String? = null,
        val message: String,
    )

    fun importZip(context: Context, uri: Uri): ImportResult = synchronized(importLock) {
        val packsRoot = File(context.filesDir, "packs").apply { mkdirs() }
        packsRoot.listFiles()?.forEach { f ->
            if (f.isDirectory && (f.name.startsWith(".backup-") || f.name.startsWith(".import-"))) {
                runCatching { f.deleteRecursively() }
            }
        }
        val staging = File(packsRoot, ".import-${System.nanoTime()}").apply { mkdirs() }
        return try {
            val stream = context.contentResolver.openInputStream(uri)
                ?: return ImportResult(false, message = "Cannot open selected zip file")
            var totalBytes = 0L
            var entryCount = 0
            val stagingCanon = staging.canonicalPath + File.separator

            ZipInputStream(stream.buffered()).use { zis ->
                val buf = ByteArray(8192)
                while (true) {
                    val entry = zis.nextEntry ?: break
                    entryCount++
                    if (entryCount > MAX_ENTRIES) {
                        return ImportResult(false, message = "Zip has too many entries (max $MAX_ENTRIES)")
                    }
                    val cleanName = entry.name.replace('\\', '/')
                    if (cleanName == "__MACOSX" || cleanName.startsWith("__MACOSX/")) {
                        zis.closeEntry()
                        continue
                    }
                    if (cleanName.startsWith("/") || cleanName.contains("..")) {
                        return@synchronized ImportResult(false, message = "Rejected unsafe path in zip: ${entry.name}")
                    }
                    val trimmed = cleanName.trim('/')
                    if (trimmed.isEmpty() || trimmed == ".") {
                        zis.closeEntry()
                        continue
                    }
                    val outFile = File(staging, trimmed)
                    val outCanon = outFile.canonicalPath
                    if (!outCanon.startsWith(stagingCanon)) {
                        return@synchronized ImportResult(false, message = "Zip-slip path rejected: ${entry.name}")
                    }
                    if (entry.isDirectory) {
                        outFile.mkdirs()
                    } else {
                        outFile.parentFile?.mkdirs()
                        outFile.outputStream().use { out ->
                            while (true) {
                                val read = zis.read(buf)
                                if (read <= 0) break
                                totalBytes += read
                                if (totalBytes > MAX_TOTAL_BYTES) {
                                    return@synchronized ImportResult(false, message = "Zip exceeds 24 MiB extracted limit")
                                }
                                out.write(buf, 0, read)
                            }
                        }
                    }
                    zis.closeEntry()
                }
            }

            // Support either pack.toml at root or inside a single top-level folder (ignoring __MACOSX).
            val packDir = if (File(staging, "pack.toml").isFile) {
                staging
            } else {
                val subdirs = staging.listFiles()?.filter { it.isDirectory && it.name != "__MACOSX" } ?: emptyList()
                if (subdirs.size == 1 && File(subdirs[0], "pack.toml").isFile) {
                    subdirs[0]
                } else {
                    return@synchronized ImportResult(false, message = "pack.toml not found in zip")
                }
            }

            val report = HakimiNative.validatePack(packDir.absolutePath)
            if (!report.valid || report.id.isNullOrBlank()) {
                val errText = report.errors.joinToString("; ").ifBlank { "Invalid pack" }
                return@synchronized ImportResult(false, message = "Validation failed: $errText")
            }

            val dest = File(packsRoot, report.id)
            val packsCanon = packsRoot.canonicalPath + File.separator
            if (!dest.canonicalPath.startsWith(packsCanon)) {
                return@synchronized ImportResult(false, message = "Rejected unsafe pack destination id '${report.id}'")
            }
            val backup = if (dest.exists()) {
                val b = File(packsRoot, ".backup-${report.id}-${System.nanoTime()}")
                if (!dest.renameTo(b)) {
                    return@synchronized ImportResult(false, message = "Failed to back up existing pack '${report.id}'")
                }
                b
            } else {
                null
            }
            val moveOk = runCatching {
                if (packDir.renameTo(dest)) {
                    true
                } else {
                    packDir.copyRecursively(dest, overwrite = true)
                }
            }.getOrDefault(false)
            if (!moveOk) {
                runCatching { dest.deleteRecursively() }
                backup?.let { runCatching { it.renameTo(dest) } }
                return ImportResult(false, message = "Failed to move imported pack '${report.id}' into place")
            }
            backup?.let { runCatching { it.deleteRecursively() } }
            val warnSuffix = if (report.warnings.isNotEmpty()) {
                " (${report.warnings.size} warning(s))"
            } else {
                ""
            }
            ImportResult(true, report.id, "Imported pack '${report.id}'$warnSuffix")
        } catch (t: Throwable) {
            ImportResult(false, message = "Import error: ${t.message ?: t.javaClass.simpleName}")
        } finally {
            staging.deleteRecursively()
        }
    }
}
