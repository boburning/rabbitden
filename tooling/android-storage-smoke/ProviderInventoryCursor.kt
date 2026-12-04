/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.storagesmoke

import android.content.ContentResolver
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import java.io.IOException
import org.json.JSONArray
import org.json.JSONObject

/** Feed provider metadata to Rust one document at a time. */
internal class ProviderInventoryCursor(
    private val resolver: ContentResolver,
    private val tree: Uri,
    private val hasGrant: () -> Boolean,
) : AutoCloseable {
    private data class Folder(val id: String, val children: Cursor)

    private val folders = ArrayDeque<Folder>()

    init {
        if (!hasGrant()) throw IOException("The folder grant is unavailable")
        openFolder(DocumentsContract.getTreeDocumentId(tree))
    }

    private fun openFolder(id: String) {
        if (folders.size >= 128 || folders.any { it.id == id }) {
            throw IOException("The provider folder hierarchy could not be read")
        }
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, id)
        val entries = resolver.query(children, columns, null, null, null)
            ?: throw IOException("The provider did not open a folder listing")
        folders.addLast(Folder(id, entries))
    }

    private fun checkComplete(entries: Cursor) {
        val extras = entries.extras
        if (extras.getBoolean(DocumentsContract.EXTRA_LOADING) ||
            extras.containsKey(DocumentsContract.EXTRA_ERROR)
        ) {
            throw IOException("The provider returned an incomplete folder listing")
        }
    }

    // Called on the storage worker by JNI. Null is reserved for completed traversal.
    fun nextFile(): String? {
        while (folders.isNotEmpty()) {
            val entries = folders.last().children
            if (entries.isBeforeFirst) checkComplete(entries)
            if (!advanceInventoryCursor(entries)) {
                checkComplete(entries)
                folders.removeLast().children.close()
                continue
            }
            val id = entries.getString(entries.getColumnIndexOrThrow(Document.COLUMN_DOCUMENT_ID))
                ?: throw IOException("The provider did not report a document ID")
            val mime = entries.getString(entries.getColumnIndexOrThrow(Document.COLUMN_MIME_TYPE))
                ?: throw IOException("The provider did not report a document type")
            if (mime == Document.MIME_TYPE_DIR) {
                openFolder(id)
                continue
            }
            val name = entries.getString(entries.getColumnIndexOrThrow(Document.COLUMN_DISPLAY_NAME))
                ?: throw IOException("The provider did not report a document name")
            val sizeColumn = entries.getColumnIndexOrThrow(Document.COLUMN_SIZE)
            val size = if (entries.isNull(sizeColumn)) null else entries.getLong(sizeColumn)
            val units = JSONArray()
            id.forEach { units.put(it.code) }
            return JSONObject()
                .put("documentId", units)
                .put("displayName", name)
                .put("declaredSize", size ?: JSONObject.NULL)
                .toString()
        }
        if (!hasGrant()) throw IOException("The folder grant was revoked")
        return null
    }

    override fun close() {
        var failure: RuntimeException? = null
        while (folders.isNotEmpty()) {
            try {
                folders.removeLast().children.close()
            } catch (error: RuntimeException) {
                val first = failure
                if (first == null) failure = error else first.addSuppressed(error)
            }
        }
        failure?.let { throw it }
    }

    private companion object {
        val columns = arrayOf(
            Document.COLUMN_DOCUMENT_ID,
            Document.COLUMN_DISPLAY_NAME,
            Document.COLUMN_MIME_TYPE,
            Document.COLUMN_SIZE,
        )
    }
}

private fun advanceInventoryCursor(entries: Cursor): Boolean {
    if (entries.moveToNext()) return true
    if (!entries.isAfterLast) throw IOException("The provider skipped a row in the folder listing")
    return false
}

internal fun checkInventoryCursorEnd() {
    MatrixCursor(arrayOf("name")).use { entries ->
        check(!advanceInventoryCursor(entries))
    }
    val interrupted = object : MatrixCursor(arrayOf("name")) {
        override fun onMove(oldPosition: Int, newPosition: Int): Boolean = newPosition != 1
    }
    interrupted.use { entries ->
        entries.addRow(arrayOf("first"))
        entries.addRow(arrayOf("second"))
        check(advanceInventoryCursor(entries))
        check(runCatching { advanceInventoryCursor(entries) }.exceptionOrNull() is IOException)
    }
}
