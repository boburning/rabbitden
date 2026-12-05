/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.os.ParcelFileDescriptor
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import java.io.File
import java.security.MessageDigest
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean
import org.json.JSONObject

internal object PspHandoff {
    private const val PPSSPP_PACKAGE = "org.ppsspp.ppsspp"
    private const val PPSSPP_ACTIVITY = "org.ppsspp.ppsspp.PpssppActivity"
    private const val PPSSPP_VERSION = "v1.20.4"
    private const val PPSSPP_APK_BYTES = 45_448_397L
    private const val PPSSPP_APK_SHA256 =
        "dd702a31270ecd68db37afee311d6efe08b1d4da9601d2750ce1a73bbd316c3f"
    private const val READ = Intent.FLAG_GRANT_READ_URI_PERMISSION
    private val busy = AtomicBoolean(false)

    private sealed interface Preparation {
        data class Refused(val state: String) : Preparation
        data class Ready(val file: File, val emulatorApk: String, val lastUpdate: Long) : Preparation
    }

    fun open(activity: Activity, args: VerifiedPspArgs, invoke: Invoke) {
        if (!busy.compareAndSet(false, true)) {
            invoke.resolve(JSObject().put("state", "busy"))
            return
        }
        try {
            Thread({
                val preparation = try {
                    stage(activity.applicationContext, args)
                } catch (_: Exception) {
                    Preparation.Refused("preparation_failed")
                }
                activity.runOnUiThread {
                    val outcome = try {
                        when (preparation) {
                            is Preparation.Refused -> preparation.state
                            is Preparation.Ready -> handoff(activity, preparation)
                        }
                    } finally {
                        busy.set(false)
                    }
                    invoke.resolve(JSObject().put("state", outcome))
                }
            }, "RAbbitDen verified PPSSPP handoff").start()
        } catch (_: RuntimeException) {
            busy.set(false)
            invoke.resolve(JSObject().put("state", "preparation_failed"))
        }
    }

    private fun stage(app: Context, args: VerifiedPspArgs): Preparation {
        val info = installedPackage(app) ?: return Preparation.Refused("emulator_unavailable")
        val installation = info.applicationInfo ?: return Preparation.Refused("emulator_unqualified")
        val emulatorApk = installation.sourceDir
        if (info.versionName != PPSSPP_VERSION || !installation.splitSourceDirs.isNullOrEmpty() ||
            !runCatching { qualifiedApk(File(emulatorApk)) }.getOrDefault(false)
        ) {
            return Preparation.Refused("emulator_unqualified")
        }
        val directory = PspHandoffProvider.directory(app)
        if (!directory.isDirectory && !directory.mkdirs()) return Preparation.Refused("preparation_failed")
        // Keep the last handed-off document until a new handoff is accepted.
        discardOldCopies(app, directory, 1)
        val temporary = File.createTempFile("raden-psp-", ".tmp", directory)
        try {
            val id = CharArray(args.documentId.size) { args.documentId[it].toChar() }
            val tree = String(CharArray(args.treeDocumentId.size) { args.treeDocumentId[it].toChar() })
            val input = app.contentResolver.openRetainedDocument(args.authority, tree, String(id))
                ?: return Preparation.Refused("copy_unavailable")
            val result = input.use { source ->
                ParcelFileDescriptor.open(temporary, ParcelFileDescriptor.MODE_READ_WRITE).use { output ->
                    PspStaging.stageDocument(
                        args.databasePath,
                        args.rootId,
                        id,
                        source,
                        output,
                        requireNotNull(args.inventoryRevision),
                        args.sourceSha256,
                    )
                }
            } ?: return Preparation.Refused("preparation_failed")
            val receipt = JSONObject(result)
            when (receipt.getString("state")) {
                "copy_unavailable" -> return Preparation.Refused("copy_unavailable")
                "copy_changed" -> return Preparation.Refused("copy_changed")
                "prepared" -> Unit
                else -> return Preparation.Refused("preparation_failed")
            }
            if (temporary.length() != receipt.getLong("sizeBytes")) {
                return Preparation.Refused("preparation_failed")
            }
            val copy = File(directory, UUID.randomUUID().toString().replace("-", "") + ".pbp")
            return if (temporary.renameTo(copy)) Preparation.Ready(copy, emulatorApk, info.lastUpdateTime)
            else Preparation.Refused("preparation_failed")
        } finally {
            temporary.delete()
        }
    }

    private fun handoff(activity: Activity, preparation: Preparation.Ready): String {
        val file = preparation.file
        var requested = false
        try {
            if (activity.isFinishing || activity.isDestroyed) return "handoff_failed"
            val current = installedPackage(activity) ?: return "emulator_unavailable"
            if (current.lastUpdateTime != preparation.lastUpdate ||
                current.applicationInfo?.sourceDir != preparation.emulatorApk
            ) {
                return "emulator_unqualified"
            }
            val uri = PspHandoffProvider.uri(activity, file)
            val intent = Intent(Intent.ACTION_VIEW, uri)
                .setComponent(ComponentName(PPSSPP_PACKAGE, PPSSPP_ACTIVITY))
                .addFlags(READ)
            activity.startActivity(intent)
            requested = true
            return "handoff_requested"
        } catch (_: ActivityNotFoundException) {
            return "emulator_unavailable"
        } catch (_: RuntimeException) {
            return "handoff_failed"
        } finally {
            if (!requested) file.delete()
        }
    }

    private fun discardOldCopies(app: Context, directory: File, keep: Int) {
        val items = directory.listFiles().orEmpty()
        items.filter { PspHandoffProvider.isDocument(it) }
            .sortedByDescending(File::lastModified)
            .drop(keep)
            .forEach { file ->
                app.revokeUriPermission(PspHandoffProvider.uri(app, file), READ)
                check(file.delete() || !file.exists())
            }
        items.filter { it.name.startsWith("raden-psp-") && it.name.endsWith(".tmp") }
            .forEach { file -> check(file.delete() || !file.exists()) }
    }

    @Suppress("DEPRECATION")
    private fun installedPackage(app: Context): PackageInfo? =
        try {
            app.packageManager.getPackageInfo(PPSSPP_PACKAGE, 0)
        } catch (_: PackageManager.NameNotFoundException) {
            null
        }

    private fun qualifiedApk(file: File): Boolean {
        if (file.length() != PPSSPP_APK_BYTES) return false
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buffer = ByteArray(64 * 1024)
            var remaining = PPSSPP_APK_BYTES
            while (remaining > 0) {
                val count = input.read(buffer, 0, minOf(buffer.size.toLong(), remaining).toInt())
                if (count <= 0) return false
                digest.update(buffer, 0, count)
                remaining -= count
            }
            if (input.read() != -1) return false
        }
        return digest.digest().joinToString("") { it.toUByte().toString(16).padStart(2, '0') } ==
            PPSSPP_APK_SHA256
    }
}
