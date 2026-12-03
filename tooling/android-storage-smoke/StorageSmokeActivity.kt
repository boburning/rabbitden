/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.storagesmoke

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import java.io.File
import java.util.concurrent.Executors

private const val REQUEST_TREE = 1
private const val REQUEST_COPY = 2
private const val READ = Intent.FLAG_GRANT_READ_URI_PERMISSION
private const val WRITE = Intent.FLAG_GRANT_WRITE_URI_PERMISSION
private const val FIXTURE_NAME = "fixture.txt"
private const val COPY_NAME = "rabbitden-verified-copy.txt"
private const val FIXTURE_AUTHORITY = "com.android.externalstorage.documents"
private const val FIXTURE_TREE = "primary:Documents/RabbitDenFeasibility"

class StorageSmokeActivity : Activity() {
    private lateinit var status: TextView
    private lateinit var choose: Button
    private lateinit var saveCopy: Button
    private lateinit var release: Button
    private val state by lazy { getSharedPreferences("storage_smoke", MODE_PRIVATE) }
    private val reader = Executors.newSingleThreadExecutor()
    private var readGeneration = 0
    private var source: ReviewedSource? = null
    private var copying = false

    private external fun fingerprint(descriptor: Int): String?
    private external fun copyBytes(source: Int, output: Int): String?

    private data class ReviewedSource(val uri: Uri, val fingerprint: String)

    private companion object {
        init {
            System.loadLibrary("rabbitden_storage_smoke")
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        status = TextView(this).apply {
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        choose = Button(this).apply {
            text = "Choose folder"
            isAllCaps = false
            isFocusableInTouchMode = true
            setOnClickListener { chooseFolder() }
        }
        saveCopy = Button(this).apply {
            text = "Save a copy"
            isAllCaps = false
            isEnabled = false
            setOnClickListener { chooseCopy() }
        }
        release = Button(this).apply {
            text = "Release access"
            isAllCaps = false
            setOnClickListener { releaseAccess() }
        }
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, 96, 0, 0)
            addView(choose)
            addView(saveCopy)
            addView(release)
            addView(status)
        })
        choose.requestFocus()
        showStoredAccess()
    }

    override fun onDestroy() {
        reader.shutdownNow()
        super.onDestroy()
    }

    @Suppress("DEPRECATION")
    private fun chooseFolder() {
        readGeneration += 1
        val initial = DocumentsContract.buildDocumentUri(
            FIXTURE_AUTHORITY, FIXTURE_TREE,
        )
        startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
            addFlags(READ or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
            putExtra(DocumentsContract.EXTRA_INITIAL_URI, initial)
        }, REQUEST_TREE)
    }

    @Suppress("DEPRECATION")
    private fun chooseCopy() {
        if (source == null || copying) return
        val initial = DocumentsContract.buildDocumentUri(FIXTURE_AUTHORITY, FIXTURE_TREE)
        startActivityForResult(Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            addFlags(READ or WRITE or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
            type = "text/plain"
            putExtra(Intent.EXTRA_TITLE, COPY_NAME)
            putExtra(DocumentsContract.EXTRA_INITIAL_URI, initial)
        }, REQUEST_COPY)
    }

    @Deprecated("Only this standalone Activity uses the platform callback.")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == REQUEST_COPY) {
            val destination = data?.data
            if (resultCode != RESULT_OK || destination == null) {
                status.text = "Copy picker canceled"
            } else {
                saveResult(destination, data.flags)
            }
            return
        }
        if (requestCode != REQUEST_TREE) return
        val tree = data?.data
        if (resultCode != RESULT_OK || tree == null) {
            status.text = "Picker canceled"
            return
        }
        if (data.flags and READ == 0) {
            status.text = "Read access missing"
            return
        }
        if (tree.authority != FIXTURE_AUTHORITY || DocumentsContract.getTreeDocumentId(tree) != FIXTURE_TREE) {
            status.text = "Choose the synthetic fixture folder"
            return
        }
        try {
            contentResolver.takePersistableUriPermission(tree, READ)
        } catch (_: SecurityException) {
            status.text = "Read access could not be retained"
            return
        }
        check(state.edit().putString("tree", tree.toString()).commit())
        showStoredAccess()
    }

    private fun releaseAccess() {
        val tree = state.getString("tree", null)?.let(Uri::parse) ?: return
        contentResolver.releasePersistableUriPermission(tree, READ)
        showStoredAccess()
    }

    private fun showStoredAccess() {
        val generation = ++readGeneration
        source = null
        updateControls()
        val tree = state.getString("tree", null)?.let(Uri::parse)
        if (tree == null) {
            status.text = "No selected folder"
            return
        }
        if (contentResolver.persistedUriPermissions.none { it.uri == tree && it.isReadPermission }) {
            status.text = "Retained read access unavailable"
            return
        }
        reader.execute {
            val result = runCatching {
                fixtureDocument(tree)?.let { uri ->
                    fingerprintDocument(uri)?.let { ReviewedSource(uri, it) }
                }
            }.getOrNull()
            val copyUri = state.getString("copy", null)?.let(Uri::parse)
            val copyFingerprint = if (copyUri != null) runCatching {
                if (contentResolver.persistedUriPermissions.none { it.uri == copyUri && it.isReadPermission })
                    null
                else fingerprintDocument(copyUri)?.takeIf { it == state.getString("copyFingerprint", null) }
            }.getOrNull() else null
            runOnUiThread {
                if (!isDestroyed && generation == readGeneration) {
                    source = result
                    updateControls()
                    status.text = when {
                        result == null -> "Fixture could not be read"
                        copyFingerprint != null -> "Reopened verified copy: $copyFingerprint"
                        copyUri != null -> "Saved copy could not be verified"
                        else -> "Read through Rust: ${result.fingerprint}"
                    }
                }
            }
        }
    }

    private fun updateControls() {
        choose.isEnabled = !copying
        release.isEnabled = !copying
        saveCopy.isEnabled = source != null && !copying
    }

    private fun saveResult(destination: Uri, flags: Int) {
        val selected = source
        if (selected == null || destination.authority != FIXTURE_AUTHORITY ||
            !DocumentsContract.isDocumentUri(this, destination) ||
            DocumentsContract.getDocumentId(selected.uri) == DocumentsContract.getDocumentId(destination) ||
            (flags and (READ or WRITE)) != (READ or WRITE)
        ) {
            status.text = "Choose a separate, readable and writable document"
            return
        }
        copying = true
        updateControls()
        reader.execute {
            val copied = runCatching { copyVerified(selected, destination) }.getOrDefault(false)
            runOnUiThread {
                if (!isDestroyed) {
                    copying = false
                    updateControls()
                    status.text = if (copied) "Verified copy: ${selected.fingerprint}"
                        else "Copy could not be verified. Check the destination."
                }
            }
        }
    }

    private fun copyVerified(source: ReviewedSource, destination: Uri): Boolean {
        val staged = File.createTempFile("verified-copy-", ".tmp", cacheDir)
        try {
            val stagedFingerprint = contentResolver.openFileDescriptor(source.uri, "r")?.use { input ->
                val result = ParcelFileDescriptor.open(staged, ParcelFileDescriptor.MODE_READ_WRITE).use { output ->
                    copyBytes(input.fd, output.fd)
                }
                input.checkError()
                result
            }
            if (stagedFingerprint != source.fingerprint) return false
            val copied = contentResolver.openFileDescriptor(destination, "rw")?.use { output ->
                val result = ParcelFileDescriptor.open(staged, ParcelFileDescriptor.MODE_READ_ONLY).use { input ->
                    copyBytes(input.fd, output.fd)
                }
                output.checkError()
                result
            }
            if (copied != source.fingerprint || fingerprintDocument(destination) != source.fingerprint) return false
            // Retain only read access after independently reopening the saved output.
            contentResolver.takePersistableUriPermission(destination, READ)
            val previous = state.getString("copy", null)?.let(Uri::parse)
            val saved = state.edit().putString("copy", destination.toString())
                .putString("copyFingerprint", source.fingerprint).commit()
            if (!saved) {
                contentResolver.releasePersistableUriPermission(destination, READ)
            } else if (previous != null && previous != destination) {
                runCatching { contentResolver.releasePersistableUriPermission(previous, READ) }
            }
            return saved
        } finally {
            staged.delete()
        }
    }

    private fun fingerprintDocument(document: Uri): String? =
        contentResolver.openFileDescriptor(document, "r")?.use { descriptor ->
            val result = fingerprint(descriptor.fd)
            descriptor.checkError()
            result
        }

    private fun fixtureDocument(tree: Uri): Uri? {
        val treeId = DocumentsContract.getTreeDocumentId(tree)
        if (tree.authority != FIXTURE_AUTHORITY || treeId != FIXTURE_TREE) return null
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, treeId)
        val fixtureId = contentResolver.query(
            children,
            arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME),
            null,
            null,
            null,
        )?.use { entries ->
            while (entries.moveToNext()) {
                if (entries.getString(1) == FIXTURE_NAME) return@use entries.getString(0)
            }
            null
        } ?: return null
        return DocumentsContract.buildDocumentUriUsingTree(tree, fixtureId)
    }
}
