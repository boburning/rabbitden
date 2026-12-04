/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.app.Activity
import android.app.AlertDialog
import android.content.ContentResolver
import android.content.Context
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
import androidx.activity.viewModels
import androidx.lifecycle.ViewModel
import androidx.lifecycle.lifecycleScope
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/**
 * Android recreates this activity from its launch Intent before delivering the tree result.
 * Only the optional reply to the original WebView belongs to the Tauri plugin.
 */
class FolderPickerActivity : ComponentActivity() {
    private val picker = registerForActivityResult(ActivityResultContracts.StartActivityForResult(), ::folderPicked)
    private val listing by viewModels<FolderListing>()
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
                if (!listing.started || listing.cancel()) finish()
            }
        })
        val previousFailure = savedInstanceState?.getString("failure")
        when {
            previousFailure != null -> showFailure(previousFailure)
            savedInstanceState?.getBoolean("reading") == true && !listing.started ->
                showFailure("Opening the folder was interrupted. Choose the folder again.")
            savedInstanceState == null && FolderListing.busy ->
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
        if (failure == null) {
            lifecycleScope.launch {
                val outcome = listing.outcome.filterNotNull().first()
                if (!isFinishing) {
                    val root = outcome.root
                    if (root == null) {
                        showFailure("Could not list the Android folder. Check access and choose it again.")
                    } else {
                        setResult(Activity.RESULT_OK, Intent().putExtra(ROOT_ID, root))
                        finish()
                    }
                }
            }
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean("reading", listing.started)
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
        if (!listing.start(applicationContext, path, uri)) {
            showFailure("Another folder is still closing. Try again when it has stopped.")
        }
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

    companion object {
        internal const val DATABASE_PATH = "databasePath"
        internal const val ROOT_ID = "rootId"
    }
}

/** Retain one worker and its result through same-process configuration changes. */
internal class FolderListing : ViewModel() {
    private enum class Phase { WAITING, LISTING, CANCELED, PUBLISHING }
    data class Outcome(val root: String?)

    private val phase = AtomicReference(Phase.WAITING)
    private val cancellation = CancellationSignal()
    val outcome = MutableStateFlow<Outcome?>(null)
    val started: Boolean get() = phase.get() != Phase.WAITING

    fun start(app: Context, path: String, uri: Uri): Boolean {
        if (!ownsProvider.compareAndSet(false, true)) return false
        phase.set(Phase.LISTING)
        Thread({
            val root = try {
                keepFolder(app, path, uri)
            } catch (_: Exception) {
                null
            } finally {
                ownsProvider.set(false)
            }
            if (phase.get() != Phase.CANCELED) outcome.value = Outcome(root)
        }, "RAbbitDen Android inventory").start()
        return true
    }

    fun cancel(): Boolean {
        if (!phase.compareAndSet(Phase.LISTING, Phase.CANCELED)) return false
        // Cancel may contact the provider over Binder. Return to Library immediately.
        Thread({ cancellation.cancel() }, "RAbbitDen Android cancel").start()
        return true
    }

    override fun onCleared() {
        cancel()
    }

    private external fun publishTree(
        databasePath: String,
        cacheDirectory: String,
        authority: String,
        documentId: CharArray,
        displayName: String?,
        cursor: ProviderInventoryCursor,
    ): String?

    private fun keepFolder(app: Context, databasePath: String, tree: Uri): String? {
        val resolver = app.contentResolver
        val authority = tree.authority ?: return null
        val id = DocumentsContract.getTreeDocumentId(tree)
        val alreadyRetained = hasReadGrant(resolver, tree)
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
                    if (!phase.compareAndSet(Phase.LISTING, Phase.PUBLISHING)) {
                        throw OperationCanceledException()
                    }
                },
            ) { hasReadGrant(resolver, tree) }.use { entries ->
                published = publishTree(databasePath, app.cacheDir.path, authority, id.toCharArray(), name, entries)
            }
            return published
        } finally {
            if (published == null && !alreadyRetained) {
                // Keep the original listing failure if Android has already revoked the grant.
                runCatching { resolver.releasePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
            }
        }
    }

    private fun hasReadGrant(resolver: ContentResolver, tree: Uri): Boolean =
        resolver.persistedUriPermissions.any { it.isReadPermission && it.uri == tree }

    companion object {
        private val ownsProvider = AtomicBoolean(false)
        val busy: Boolean get() = ownsProvider.get()

        init {
            System.loadLibrary("rabbitden_desktop")
        }
    }
}
