/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.app.Activity
import android.content.ContentResolver
import android.content.Intent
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
    private val checkingAccess = AtomicBoolean(false)
    private val resolver: ContentResolver get() = activity.contentResolver

    @Command
    fun pickFolder(invoke: Invoke) {
        try {
            val path = invoke.parseArgs(PickFolderArgs::class.java).databasePath
            val intent = Intent(activity, FolderPickerActivity::class.java)
                .putExtra(FolderPickerActivity.DATABASE_PATH, path)
            startActivityForResult(invoke, intent, "folderPicked")
        } catch (_: Exception) {
            invoke.reject("The Android folder picker could not open.")
        }
    }

    @ActivityCallback
    fun folderPicked(invoke: Invoke, result: ActivityResult) {
        val root = result.data?.getStringExtra(FolderPickerActivity.ROOT_ID)
        when {
            result.resultCode == Activity.RESULT_CANCELED ->
                invoke.resolve(JSObject().put("rootId", JSONObject.NULL))
            result.resultCode == Activity.RESULT_OK && root != null ->
                invoke.resolve(JSObject().put("rootId", root))
            else -> invoke.reject("Could not read the Android folder.")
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
}
