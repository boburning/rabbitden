/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.app.Activity
import android.content.ContentResolver
import android.content.Intent
import android.net.Uri
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.provider.DocumentsContract
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.util.concurrent.atomic.AtomicBoolean
import org.json.JSONObject

@InvokeArg
class PickFolderArgs {
    lateinit var databasePath: String
}

@InvokeArg
class FolderAccessArgs {
    lateinit var authority: String
    lateinit var document_id: IntArray
}

@TauriPlugin
class AndroidLibraryPlugin(private val activity: Activity) : Plugin(activity) {
    init {
        System.loadLibrary("rabbitden_desktop")
    }

    private val listing = AtomicBoolean(false)
    private val checkingAccess = AtomicBoolean(false)
    private val resolver: ContentResolver get() = activity.contentResolver

    private external fun publishTree(
        databasePath: String,
        cacheDirectory: String,
        authority: String,
        documentId: CharArray,
        displayName: String?,
        cursor: ProviderInventoryCursor,
    ): String?

    @Command
    fun pickFolder(invoke: Invoke) {
        if (listing.get()) {
            invoke.reject("An Android folder is already being opened.")
            return
        }
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(
            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
        )
        try {
            startActivityForResult(invoke, intent, "folderPicked")
        } catch (_: RuntimeException) {
            invoke.reject("The Android folder picker could not open.")
        }
    }

    @ActivityCallback
    fun folderPicked(invoke: Invoke, result: ActivityResult) {
        if (result.resultCode == Activity.RESULT_CANCELED) {
            invoke.resolve(JSObject().put("rootId", JSONObject.NULL))
            return
        }
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null || !DocumentsContract.isTreeUri(uri)) {
            invoke.reject("Android did not return a folder.")
            return
        }
        if (!listing.compareAndSet(false, true)) {
            invoke.reject("An Android folder is already being opened.")
            return
        }
        try {
            val path = invoke.parseArgs(PickFolderArgs::class.java).databasePath
            Thread({ scanFolder(invoke, path, uri) }, "RAbbitDen Android inventory").start()
        } catch (_: RuntimeException) {
            listing.set(false)
            invoke.reject("The Android folder could not be opened.")
        }
    }

    private fun scanFolder(invoke: Invoke, path: String, uri: Uri) {
        val root = try {
            keepFolder(path, uri)
        } catch (_: Exception) {
            null
        } finally {
            listing.set(false)
        }
        if (root == null) {
            invoke.reject("The Android folder could not be listed.")
        } else {
            invoke.resolve(JSObject().put("rootId", root))
        }
    }

    @Command
    fun folderAccess(invoke: Invoke) {
        if (!checkingAccess.compareAndSet(false, true)) {
            invoke.reject("Android is still checking folder access.")
            return
        }
        try {
            val args = invoke.parseArgs(FolderAccessArgs::class.java)
            Thread({
                val available = try {
                    canReadFolder(args)
                } catch (_: RuntimeException) {
                    false
                } finally {
                    checkingAccess.set(false)
                }
                invoke.resolve(JSObject().put("available", available))
            }, "RAbbitDen Android folder access").start()
        } catch (_: RuntimeException) {
            checkingAccess.set(false)
            invoke.reject("Could not check Android folder access.")
        }
    }

    private fun canReadFolder(args: FolderAccessArgs): Boolean {
        val id = String(CharArray(args.document_id.size) { args.document_id[it].toChar() })
        val tree = resolver.persistedUriPermissions.firstOrNull { permission ->
            permission.isReadPermission && permission.uri.authority == args.authority &&
                DocumentsContract.isTreeUri(permission.uri) &&
                DocumentsContract.getTreeDocumentId(permission.uri) == id
        }?.uri ?: return false
        val folder = DocumentsContract.buildDocumentUriUsingTree(tree, id)
        val signal = CancellationSignal()
        val handler = Handler(Looper.getMainLooper())
        val cancel = Runnable { signal.cancel() }
        handler.postDelayed(cancel, 4000)
        return try {
            resolver.query(
                folder,
                arrayOf(DocumentsContract.Document.COLUMN_MIME_TYPE),
                null,
                null,
                null,
                signal,
            )?.use { entry ->
                entry.moveToFirst() && entry.getString(0) == DocumentsContract.Document.MIME_TYPE_DIR
            } ?: false
        } finally {
            handler.removeCallbacks(cancel)
        }
    }

    private fun keepFolder(databasePath: String, tree: Uri): String? {
        val authority = tree.authority ?: return null
        val id = DocumentsContract.getTreeDocumentId(tree)
        val alreadyRetained = hasReadGrant(tree)
        resolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        var published: String? = null
        try {
            val folder = DocumentsContract.buildDocumentUriUsingTree(tree, id)
            val name = resolver.query(
                folder,
                arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME),
                null,
                null,
                null,
            )?.use { entry ->
                if (entry.moveToFirst()) entry.getString(0)?.takeIf { it.isNotBlank() } else null
            }
            ProviderInventoryCursor(resolver, tree) { hasReadGrant(tree) }.use { entries ->
                published = publishTree(databasePath, activity.cacheDir.path, authority, id.toCharArray(), name, entries)
            }
            return published
        } finally {
            if (published == null && !alreadyRetained) {
                // Keep the original listing failure if Android has already revoked the grant.
                runCatching { resolver.releasePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
            }
        }
    }

    private fun hasReadGrant(tree: Uri): Boolean =
        resolver.persistedUriPermissions.any { it.isReadPermission && it.uri == tree }
}
