/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.app.Activity
import android.content.ContentResolver
import android.content.Intent
import android.net.Uri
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
import org.json.JSONArray
import org.json.JSONObject

@InvokeArg
class PickFolderArgs {
    lateinit var databasePath: String
}

@TauriPlugin
class AndroidLibraryPlugin(private val activity: Activity) : Plugin(activity) {
    init {
        System.loadLibrary("rabbitden_desktop")
    }

    private val pending = AtomicBoolean(false)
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
        if (!pending.compareAndSet(false, true)) {
            invoke.reject("An Android folder is already being opened.")
            return
        }
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(
            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
        )
        try {
            startActivityForResult(invoke, intent, "folderPicked")
        } catch (_: RuntimeException) {
            pending.set(false)
            invoke.reject("The Android folder picker could not open.")
        }
    }

    @ActivityCallback
    fun folderPicked(invoke: Invoke, result: ActivityResult) {
        if (result.resultCode == Activity.RESULT_CANCELED) {
            pending.set(false)
            invoke.resolve(JSObject().put("rootId", JSONObject.NULL))
            return
        }
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null || !DocumentsContract.isTreeUri(uri)) {
            pending.set(false)
            invoke.reject("Android did not return a folder.")
            return
        }
        try {
            val path = invoke.parseArgs(PickFolderArgs::class.java).databasePath
            Thread({ scanFolder(invoke, path, uri) }, "RAbbitDen Android inventory").start()
        } catch (_: RuntimeException) {
            pending.set(false)
            invoke.reject("The Android folder could not be opened.")
        }
    }

    private fun scanFolder(invoke: Invoke, path: String, uri: Uri) {
        try {
            val root = keepFolder(path, uri)
            if (root == null) {
                invoke.reject("The Android folder could not be listed.")
            } else {
                invoke.resolve(JSObject().put("rootId", root))
            }
        } catch (_: Exception) {
            invoke.reject("The Android folder could not be listed.")
        } finally {
            pending.set(false)
        }
    }

    @Command
    fun retainedGrants(invoke: Invoke) {
        val grants = JSONArray()
        for (permission in resolver.persistedUriPermissions) {
            val tree = permission.uri
            val authority = tree.authority
            if (permission.isReadPermission && authority != null && DocumentsContract.isTreeUri(tree)) {
                val units = JSONArray()
                DocumentsContract.getTreeDocumentId(tree).forEach { units.put(it.code) }
                grants.put(JSONObject().put("authority", authority).put("document_id", units))
            }
        }
        invoke.resolve(JSObject().put("grants", grants))
    }

    private fun keepFolder(databasePath: String, tree: Uri): String? {
        val authority = tree.authority ?: return null
        val id = DocumentsContract.getTreeDocumentId(tree)
        resolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION)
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
        ProviderInventoryCursor(resolver, tree) {
            resolver.persistedUriPermissions.any { it.isReadPermission && it.uri == tree }
        }.use { entries ->
            return publishTree(databasePath, activity.cacheDir.path, authority, id.toCharArray(), name, entries)
        }
    }
}
