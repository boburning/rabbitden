/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.app.Activity
import android.content.ContentResolver
import android.content.Intent
import android.net.Uri
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.FileNotFoundException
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

@InvokeArg
class ReadDocumentArgs {
    lateinit var databasePath: String
    lateinit var rootId: String
    lateinit var authority: String
    lateinit var treeDocumentId: IntArray
    lateinit var documentId: IntArray
    var capturedAt: String? = null
}

@TauriPlugin
class AndroidLibraryPlugin(private val activity: Activity) : Plugin(activity) {
    private val checkingAccess = AtomicBoolean(false)
    private val readingDocument = AtomicBoolean(false)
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

    @Command
    fun checkNes(invoke: Invoke) {
        readDocument(invoke, "Could not read this Android cartridge. Try checking it again.") {
            args, id, descriptor ->
            checkNesDocument(args.databasePath, args.rootId, id, descriptor)
        }
    }

    @Command
    fun importHashPage(invoke: Invoke) {
        readDocument(invoke, "Could not read the saved hash page. Try importing it again.") {
            args, id, descriptor ->
            importHashPageDocument(
                args.databasePath,
                args.rootId,
                id,
                requireNotNull(args.capturedAt),
                descriptor,
            )
        }
    }

    private fun readDocument(
        invoke: Invoke,
        failure: String,
        run: (ReadDocumentArgs, CharArray, ParcelFileDescriptor) -> String?,
    ) {
        if (!readingDocument.compareAndSet(false, true)) {
            invoke.reject("Android is already reading a Library file.")
            return
        }
        try {
            val args = invoke.parseArgs(ReadDocumentArgs::class.java)
            Thread({
                val result = try {
                    val id = CharArray(args.documentId.size) { args.documentId[it].toChar() }
                    openRetainedDocument(args, String(id))?.use { descriptor ->
                        JSObject(checkNotNull(run(args, id, descriptor)))
                    } ?: JSObject().put("state", "copy_unavailable")
                } catch (_: Exception) {
                    null
                } finally {
                    readingDocument.set(false)
                }
                if (result == null) invoke.reject(failure) else invoke.resolve(result)
            }, "RAbbitDen Android document read").start()
        } catch (_: RuntimeException) {
            readingDocument.set(false)
            invoke.reject(failure)
        }
    }

    private fun openRetainedDocument(
        args: ReadDocumentArgs,
        documentId: String,
    ): ParcelFileDescriptor? {
        val treeId = String(CharArray(args.treeDocumentId.size) { args.treeDocumentId[it].toChar() })
        val tree = retainedTree(args.authority, treeId) ?: return null
        val uri = DocumentsContract.buildDocumentUriUsingTree(tree, documentId)
        // A document ID with malformed UTF-16 can change during URI encoding.
        if (DocumentsContract.getDocumentId(uri) != documentId) return null
        val signal = CancellationSignal()
        val handler = Handler(Looper.getMainLooper())
        val cancel = Runnable { signal.cancel() }
        handler.postDelayed(cancel, 10000)
        return try {
            resolver.openFileDescriptor(uri, "r", signal)
        } catch (_: FileNotFoundException) {
            null
        } catch (_: SecurityException) {
            null
        } finally {
            handler.removeCallbacks(cancel)
        }
    }

    private external fun checkNesDocument(
        databasePath: String,
        rootId: String,
        documentId: CharArray,
        descriptor: ParcelFileDescriptor,
    ): String?

    private external fun importHashPageDocument(
        databasePath: String,
        rootId: String,
        documentId: CharArray,
        capturedAt: String,
        descriptor: ParcelFileDescriptor,
    ): String?

    private fun retainedTree(authority: String, id: String): Uri? =
        resolver.persistedUriPermissions.firstOrNull { permission ->
            permission.isReadPermission && permission.uri.authority == authority &&
                DocumentsContract.isTreeUri(permission.uri) &&
                DocumentsContract.getTreeDocumentId(permission.uri) == id
        }?.uri

    private fun canReadFolder(args: FolderAccessArgs): Boolean {
        val id = String(CharArray(args.document_id.size) { args.document_id[it].toChar() })
        val tree = retainedTree(args.authority, id) ?: return false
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
