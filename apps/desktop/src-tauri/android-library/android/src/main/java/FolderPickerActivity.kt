/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.CancellationSignal
import android.os.OperationCanceledException
import android.provider.DocumentsContract
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.ActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

/**
 * Android recreates this activity from its launch Intent before delivering the tree result.
 * Only the optional reply to the original WebView belongs to the Tauri plugin.
 */
class FolderPickerActivity : ComponentActivity() {
    private val picker = registerForActivityResult(ActivityResultContracts.StartActivityForResult(), ::folderPicked)
    private val resolver get() = contentResolver
    private enum class ReadPhase { WAITING, LISTING, CANCELED, PUBLISHING }

    private val phase = AtomicReference(ReadPhase.WAITING)
    private val cancellation = CancellationSignal()
    private var failure: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(TextView(this).apply {
            text = "Opening the folder…"
            gravity = android.view.Gravity.CENTER
            accessibilityLiveRegion = android.view.View.ACCESSIBILITY_LIVE_REGION_POLITE
        })
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (phase.compareAndSet(ReadPhase.LISTING, ReadPhase.CANCELED)) {
                    // Cancel may contact the provider over Binder. Return to Library immediately.
                    Thread({ cancellation.cancel() }, "RAbbitDen Android cancel").start()
                    finish()
                } else if (phase.get() == ReadPhase.WAITING) {
                    finish()
                }
            }
        })
        val previousFailure = savedInstanceState?.getString("failure")
        when {
            previousFailure != null -> showFailure(previousFailure)
            savedInstanceState?.getBoolean("reading") == true ->
                showFailure("Opening the folder was interrupted. Choose the folder again.")
            savedInstanceState == null && listing.get() ->
                showFailure("Another folder is still closing. Try again when it has stopped.")
            savedInstanceState == null -> {
                val treeIntent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
                )
                try {
                    picker.launch(treeIntent)
                } catch (_: RuntimeException) {
                    showFailure("The Android folder picker could not open.")
                }
            }
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean("reading", phase.get() != ReadPhase.WAITING)
        outState.putString("failure", failure)
    }

    private fun folderPicked(result: ActivityResult) {
        if (result.resultCode == Activity.RESULT_CANCELED) {
            finish()
            return
        }
        val uri = result.data?.data
        val path = intent.getStringExtra(DATABASE_PATH)
        if (result.resultCode != Activity.RESULT_OK || uri == null || !DocumentsContract.isTreeUri(uri)) {
            showFailure("Android did not return a folder. Choose the folder again.")
            return
        }
        if (path == null) {
            showFailure("Could not open the Android Library.")
            return
        }
        if (!listing.compareAndSet(false, true)) {
            showFailure("Another folder is still closing. Try again when it has stopped.")
            return
        }
        phase.set(ReadPhase.LISTING)
        Thread({
            val root = try {
                keepFolder(path, uri)
            } catch (_: Exception) {
                null
            } finally {
                listing.set(false)
            }
            runOnUiThread {
                if (!isFinishing && !isDestroyed) {
                    phase.set(ReadPhase.WAITING)
                    if (root == null) {
                        showFailure("Could not list the Android folder. Check access and choose it again.")
                    } else {
                        setResult(Activity.RESULT_OK, Intent().putExtra(ROOT_ID, root))
                        finish()
                    }
                }
            }
        }, "RAbbitDen Android inventory").start()
    }

    private fun showFailure(message: String) {
        failure = message
        setResult(Activity.RESULT_FIRST_USER)
        AlertDialog.Builder(this)
            .setMessage(message)
            .setPositiveButton(android.R.string.ok) { _, _ -> finish() }
            .setOnCancelListener { finish() }
            .show()
    }

    private external fun publishTree(
        databasePath: String,
        cacheDirectory: String,
        authority: String,
        documentId: CharArray,
        displayName: String?,
        cursor: ProviderInventoryCursor,
    ): String?

    private fun keepFolder(databasePath: String, tree: Uri): String? {
        val authority = tree.authority ?: return null
        val id = DocumentsContract.getTreeDocumentId(tree)
        val alreadyRetained = hasReadGrant(tree)
        cancellation.throwIfCanceled()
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
                cancellation,
            )?.use { entry ->
                if (entry.moveToFirst()) entry.getString(0)?.takeIf { it.isNotBlank() } else null
            }
            ProviderInventoryCursor(
                resolver,
                tree,
                cancellation,
                beforePublication = {
                    // A cancel that wins before cursor exhaustion prevents the SQLite commit.
                    if (!phase.compareAndSet(ReadPhase.LISTING, ReadPhase.PUBLISHING)) {
                        throw OperationCanceledException()
                    }
                },
            ) { hasReadGrant(tree) }.use { entries ->
                published = publishTree(databasePath, cacheDir.path, authority, id.toCharArray(), name, entries)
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

    companion object {
        internal const val DATABASE_PATH = "databasePath"
        internal const val ROOT_ID = "rootId"
        private val listing = AtomicBoolean(false)

        init {
            System.loadLibrary("rabbitden_desktop")
        }
    }
}
