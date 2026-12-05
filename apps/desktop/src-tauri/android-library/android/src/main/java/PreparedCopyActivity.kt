/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.ActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.lifecycle.ViewModel
import androidx.lifecycle.lifecycleScope
import java.io.File
import java.security.MessageDigest
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import org.json.JSONObject

private const val DATABASE = "databasePath"
private const val ROOT = "rootId"
private const val AUTHORITY = "authority"
private const val TREE = "treeDocumentId"
private const val DOCUMENT = "documentId"
private const val PAGE = "pageGameId"
private const val SOURCE_SHA = "sourceSha256"
private const val CAPTURE_SHA = "captureSha256"
private const val PSP_REVISION = "pspRevision"

/** Write only after the player chooses the output folder and Rust verifies the staged copy. */
class PreparedCopyActivity : ComponentActivity() {
    private val picker = registerForActivityResult(ActivityResultContracts.StartActivityForResult(), ::folderPicked)
    private val export by viewModels<PreparedCopyExport>()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(TextView(this).apply {
            text = if (intent.hasExtra(PSP_REVISION)) "Saving a verified PSP package…"
            else "Saving a verified cartridge copy…"
            gravity = android.view.Gravity.CENTER
            accessibilityLiveRegion = android.view.View.ACCESSIBILITY_LIVE_REGION_POLITE
        })
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (!export.started || export.cancel()) finish()
            }
        })
        when {
            savedInstanceState?.getBoolean("writing") == true && !export.started ->
                finishWith(state("destination_unverified"))
            savedInstanceState == null -> {
                val request = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                )
                try {
                    picker.launch(request)
                } catch (_: RuntimeException) {
                    finishWith(state("destination_unavailable"))
                }
            }
        }
        lifecycleScope.launch {
            val receipt = export.outcome.filterNotNull().first()
            if (!isFinishing) finishWith(receipt)
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean("writing", export.started)
    }

    private fun folderPicked(result: ActivityResult) {
        if (result.resultCode == Activity.RESULT_CANCELED) {
            finish()
            return
        }
        val tree = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || tree == null || !DocumentsContract.isTreeUri(tree)) {
            finishWith(state("destination_unavailable"))
            return
        }
        export.start(applicationContext, intent, tree)
    }

    private fun finishWith(receipt: JSONObject) {
        setResult(Activity.RESULT_OK, Intent().putExtra(RESULT, receipt.toString()))
        finish()
    }

    companion object {
        internal const val RESULT = "preparedCopy"

        internal fun intent(activity: Activity, args: ExportNesArgs): Intent =
            copyIntent(activity, args.databasePath, args.rootId, args.authority,
                args.treeDocumentId, args.documentId, args.sourceSha256)
                .putExtra(PAGE, args.pageGameId)
                .putExtra(CAPTURE_SHA, args.captureSha256)

        internal fun intent(activity: Activity, args: ExportPspArgs): Intent =
            copyIntent(activity, args.databasePath, args.rootId, args.authority,
                args.treeDocumentId, args.documentId, args.sourceSha256)
                .putExtra(PSP_REVISION, requireNotNull(args.inventoryRevision))

        private fun copyIntent(
            activity: Activity,
            database: String,
            root: String,
            authority: String,
            tree: IntArray,
            document: IntArray,
            sha256: String,
        ): Intent = Intent(activity, PreparedCopyActivity::class.java)
            .putExtra(DATABASE, database)
            .putExtra(ROOT, root)
            .putExtra(AUTHORITY, authority)
            .putExtra(TREE, tree)
            .putExtra(DOCUMENT, document)
            .putExtra(SOURCE_SHA, sha256)

    }
}

private fun state(value: String): JSONObject = JSONObject().put("state", value)

internal class PreparedCopyExport : ViewModel() {
    private enum class Phase { WAITING, PREPARING, CANCELLED, PUBLISHING }
    private val phase = AtomicReference(Phase.WAITING)
    private val cancellation = CancellationSignal()
    val outcome = MutableStateFlow<JSONObject?>(null)
    val started get() = phase.get() != Phase.WAITING

    fun start(app: Context, request: Intent, tree: Uri) {
        if (started) return
        if (!busy.compareAndSet(false, true)) {
            outcome.value = state("busy")
            return
        }
        phase.set(Phase.PREPARING)
        try {
            Thread({
                val result = try {
                    exportCopy(app, request, tree)
                } catch (_: Exception) {
                    state("destination_unavailable")
                } finally {
                    busy.set(false)
                }
                if (phase.get() != Phase.CANCELLED) outcome.value = result
            }, "RAbbitDen verified copy export").start()
        } catch (_: RuntimeException) {
            busy.set(false)
            outcome.value = state("destination_unavailable")
        }
    }

    fun cancel(): Boolean {
        if (!phase.compareAndSet(Phase.PREPARING, Phase.CANCELLED)) return false
        Thread({ cancellation.cancel() }, "RAbbitDen Android export cancel").start()
        return true
    }

    override fun onCleared() {
        cancel()
    }

    private fun exportCopy(app: Context, request: Intent, tree: Uri): JSONObject {
        val resolver = app.contentResolver
        val permissions = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        if (app.checkCallingOrSelfUriPermission(tree, permissions) != PackageManager.PERMISSION_GRANTED) {
            return state("destination_unavailable")
        }
        val folderId = DocumentsContract.getTreeDocumentId(tree)
        val folder = DocumentsContract.buildDocumentUriUsingTree(tree, folderId)
        val columns = arrayOf(DocumentsContract.Document.COLUMN_MIME_TYPE, DocumentsContract.Document.COLUMN_FLAGS)
        val writable = resolver.query(folder, columns, null, null, null, cancellation)?.use { cursor ->
            cursor.moveToFirst() && cursor.getString(0) == DocumentsContract.Document.MIME_TYPE_DIR &&
                (cursor.getInt(1) and DocumentsContract.Document.FLAG_DIR_SUPPORTS_CREATE) != 0
        } ?: false
        if (!writable) return state("destination_unavailable")
        val authority = requireNotNull(request.getStringExtra(AUTHORITY))
        val treeId = String(request.units(TREE))
        val documentId = request.units(DOCUMENT)
        val staged = try {
            File.createTempFile("raden-verified-copy-", ".tmp", app.cacheDir)
        } catch (_: Exception) {
            return state("preparation_failed")
        }
        try {
            val prepared = try {
                val source = resolver.openRetainedDocument(authority, treeId, String(documentId), cancellation)
                    ?: return state("copy_unavailable")
                source.use { input ->
                    ParcelFileDescriptor.open(staged, ParcelFileDescriptor.MODE_READ_WRITE).use { output ->
                        val database = requireNotNull(request.getStringExtra(DATABASE))
                        val root = requireNotNull(request.getStringExtra(ROOT))
                        val sha256 = requireNotNull(request.getStringExtra(SOURCE_SHA))
                        val json = if (request.hasExtra(PSP_REVISION)) {
                            stagePspDocument(database, root, documentId, input, output,
                                request.getLongExtra(PSP_REVISION, -1), sha256)
                        } else {
                            stageNesDocument(database, root, documentId, input, output,
                                request.getLongExtra(PAGE, 0), sha256,
                                requireNotNull(request.getStringExtra(CAPTURE_SHA)))
                        }
                        JSONObject(json ?: return state("preparation_failed"))
                    }
                }
            } catch (_: Exception) {
                return state("preparation_failed")
            }
            if (prepared.getString("state") != "prepared") return prepared
            val size = prepared.getLong("sizeBytes")
            val hash = prepared.getString("sha256")
            if (staged.length() != size) return state("preparation_failed")
            if (!phase.compareAndSet(Phase.PREPARING, Phase.PUBLISHING)) return state("cancelled")
            val extension = if (request.hasExtra(PSP_REVISION)) "pbp" else "nes"
            val displayName = "RAbbitDen-${UUID.randomUUID().toString().take(8)}.$extension"
            val created = DocumentsContract.createDocument(resolver, folder, "application/octet-stream", displayName)
                ?: return state("destination_unavailable")
            if (created.authority != tree.authority) return state("destination_unverified")
            val createdId = runCatching { DocumentsContract.getDocumentId(created) }.getOrNull()
                ?: return state("destination_unverified")
            if (createdId == folderId || (created.authority == authority && createdId == String(documentId))) {
                return state("destination_unverified")
            }
            val destination = DocumentsContract.buildDocumentUriUsingTree(tree, createdId)
            return verifyPublished(app, destination, staged, size, hash, displayName)
        } finally {
            staged.delete()
        }
    }

    private fun verifyPublished(
        app: Context,
        destination: Uri,
        staged: File,
        size: Long,
        sha256: String,
        requestedName: String,
    ): JSONObject {
        val resolver = app.contentResolver
        var emptyOutput = false
        try {
            val descriptor = resolver.openFileDescriptor(destination, "rw")
                ?: return state("destination_unverified")
            ParcelFileDescriptor.AutoCloseOutputStream(descriptor).use { output ->
                if (descriptor.statSize != 0L) return state("destination_unverified")
                emptyOutput = true
                val copied = staged.inputStream().use { input -> input.copyTo(output) }
                output.flush()
                output.fd.sync()
                descriptor.checkError()
                check(copied == size)
            }
            check(fingerprintMatches(app, destination, size, sha256))
            val displayName = runCatching {
                resolver.query(destination, arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME), null, null, null)
                    ?.use { row -> if (row.moveToFirst()) row.getString(0) else null }
            }.getOrNull() ?: requestedName
            return state("exported").put("displayName", displayName).put("sizeBytes", size).put("sha256", sha256)
        } catch (_: Exception) {
            val cleaned = emptyOutput && runCatching {
                DocumentsContract.deleteDocument(resolver, destination)
            }.getOrDefault(false)
            return state(if (cleaned) "destination_unavailable" else "destination_unverified")
        }
    }

    private fun fingerprintMatches(app: Context, file: Uri, size: Long, sha256: String): Boolean {
        val descriptor = app.contentResolver.openFileDescriptor(file, "r") ?: return false
        return ParcelFileDescriptor.AutoCloseInputStream(descriptor).use { input ->
            val digest = MessageDigest.getInstance("SHA-256")
            val buffer = ByteArray(64 * 1024)
            var remaining = size
            while (remaining > 0) {
                val count = input.read(buffer, 0, minOf(buffer.size.toLong(), remaining).toInt())
                if (count <= 0) return false
                digest.update(buffer, 0, count)
                remaining -= count
            }
            if (input.read() != -1) return false
            descriptor.checkError()
            digest.digest().joinToString("") { it.toUByte().toString(16).padStart(2, '0') } == sha256
        }
    }

    private fun Intent.units(key: String): CharArray =
        requireNotNull(getIntArrayExtra(key)).map { it.toChar() }.toCharArray()

    private external fun stageNesDocument(
        databasePath: String,
        rootId: String,
        documentId: CharArray,
        source: ParcelFileDescriptor,
        staging: ParcelFileDescriptor,
        pageGameId: Long,
        sourceSha256: String,
        captureSha256: String,
    ): String?

    private external fun stagePspDocument(
        databasePath: String,
        rootId: String,
        documentId: CharArray,
        source: ParcelFileDescriptor,
        staging: ParcelFileDescriptor,
        inventoryRevision: Long,
        sourceSha256: String,
    ): String?

    private companion object {
        val busy = AtomicBoolean(false)

        init {
            System.loadLibrary("rabbitden_desktop")
        }
    }
}
