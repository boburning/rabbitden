/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.storagesmoke

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView

private const val REQUEST_TREE = 1
private const val READ = Intent.FLAG_GRANT_READ_URI_PERMISSION
private const val FIXTURE_NAME = "fixture.txt"
private const val FIXTURE_TREE = "primary:Documents/RabbitDenFeasibility"

class StorageSmokeActivity : Activity() {
    private lateinit var status: TextView
    private val state by lazy { getSharedPreferences("storage_smoke", MODE_PRIVATE) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        status = TextView(this)
        val choose = Button(this).apply {
            text = "Choose folder"
            isAllCaps = false
            isFocusableInTouchMode = true
            setOnClickListener { chooseFolder() }
        }
        val release = Button(this).apply {
            text = "Release access"
            isAllCaps = false
            setOnClickListener { releaseAccess() }
        }
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, 96, 0, 0)
            addView(choose)
            addView(release)
            addView(status)
        })
        choose.requestFocus()
        showStoredAccess()
    }

    @Suppress("DEPRECATION")
    private fun chooseFolder() {
        val initial = DocumentsContract.buildDocumentUri(
            "com.android.externalstorage.documents", FIXTURE_TREE,
        )
        startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
            addFlags(READ or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
            putExtra(DocumentsContract.EXTRA_INITIAL_URI, initial)
        }, REQUEST_TREE)
    }

    @Deprecated("Only this standalone Activity uses the platform callback.")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != REQUEST_TREE) return
        val tree = data?.data
        if (resultCode != RESULT_OK || tree == null) {
            status.text = "Picker canceled"
            return
        }
        if ((data?.flags ?: 0) and READ == 0) {
            status.text = "Read access missing"
            return
        }
        if (DocumentsContract.getTreeDocumentId(tree) != FIXTURE_TREE) {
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
        val tree = state.getString("tree", null)?.let(Uri::parse)
        if (tree == null) {
            status.text = "No selected folder"
            return
        }
        if (contentResolver.persistedUriPermissions.none { it.uri == tree && it.isReadPermission }) {
            status.text = "Retained read access unavailable"
            return
        }
        // Only the tiny synthetic test fixture is read here.
        val result = runCatching { readFixture(tree) }.getOrNull()
        status.text = if (result == null) "Fixture unavailable" else "Read fixture: $result"
    }

    private fun readFixture(tree: Uri): String? {
        val treeId = DocumentsContract.getTreeDocumentId(tree)
        if (treeId != FIXTURE_TREE) return null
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
        val fixture = DocumentsContract.buildDocumentUriUsingTree(tree, fixtureId)
        return contentResolver.openInputStream(fixture)?.use { stream ->
            val bytes = stream.readNBytes(128)
            if (bytes.size == 128) null else bytes.toString(Charsets.UTF_8).trim()
        }
    }
}
