/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.DocumentsContract
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.ActivityResult
import androidx.activity.result.contract.ActivityResultContracts

/**
 * Android recreates this activity from its launch Intent before delivering the tree result.
 * Only the optional reply to the original WebView belongs to the Tauri plugin.
 */
class FolderPickerActivity : ComponentActivity() {
    private val picker = registerForActivityResult(ActivityResultContracts.StartActivityForResult(), ::folderPicked)
    private val resolver get() = contentResolver
    private var reading = false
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
                if (!reading) finish()
            }
        })
        val previousFailure = savedInstanceState?.getString("failure")
        when {
            previousFailure != null -> showFailure(previousFailure)
            savedInstanceState?.getBoolean("reading") == true ->
                showFailure("Opening the folder was interrupted. Choose the folder again.")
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
        outState.putBoolean("reading", reading)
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
        reading = true
        Thread({
            val root = try {
                keepFolder(path, uri)
            } catch (_: Exception) {
                null
            }
            runOnUiThread {
                if (!isDestroyed) {
                    reading = false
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

        init {
            System.loadLibrary("rabbitden_desktop")
        }
    }
}
