/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract.Document
import java.io.File
import java.io.FileNotFoundException

/** Exposes only verified, private handoff documents with an exact URI grant. */
class PspHandoffProvider : ContentProvider() {
    override fun onCreate(): Boolean = true

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (mode != "r") throw FileNotFoundException("PSP launch documents are read-only")
        val file = document(uri) ?: throw FileNotFoundException()
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    }

    override fun query(
        uri: Uri,
        projection: Array<out String>?,
        selection: String?,
        selectionArgs: Array<out String>?,
        sortOrder: String?,
    ): Cursor {
        val file = document(uri)
        val columns = projection ?: arrayOf(Document.COLUMN_DISPLAY_NAME, Document.COLUMN_SIZE)
        return MatrixCursor(columns).apply {
            if (file != null) {
                addRow(columns.map { column ->
                    when (column) {
                        Document.COLUMN_DOCUMENT_ID -> documentId(file)
                        Document.COLUMN_DISPLAY_NAME -> EBOOT_NAME
                        Document.COLUMN_MIME_TYPE -> MIME_TYPE
                        Document.COLUMN_FLAGS -> 0
                        Document.COLUMN_SIZE -> file.length()
                        Document.COLUMN_LAST_MODIFIED -> file.lastModified()
                        else -> null
                    }
                })
            }
        }
    }

    override fun getType(uri: Uri): String? = document(uri)?.let { MIME_TYPE }

    override fun insert(uri: Uri, values: ContentValues?): Uri? =
        throw UnsupportedOperationException()

    override fun update(uri: Uri, values: ContentValues?, selection: String?, args: Array<out String>?): Int =
        throw UnsupportedOperationException()

    override fun delete(uri: Uri, selection: String?, args: Array<out String>?): Int =
        throw UnsupportedOperationException()

    private fun document(uri: Uri): File? {
        val app = context ?: return null
        val segments = uri.pathSegments
        if (uri.authority != authority(app) || segments.size != 2 || segments[0] != "document") return null
        val id = segments[1]
        if (!id.endsWith(":$EBOOT_NAME")) return null
        val name = id.removeSuffix(":$EBOOT_NAME") + ".pbp"
        if (!stagedName.matches(name)) return null
        val directory = directory(app)
        val file = File(directory, name)
        return file.takeIf { it.canonicalFile.parentFile == directory.canonicalFile && it.isFile }
    }

    companion object {
        private const val MIME_TYPE = "application/octet-stream"
        private const val EBOOT_NAME = "EBOOT.PBP"
        private val stagedName = Regex("[a-f0-9]{32}\\.pbp")

        private fun authority(app: Context) = "${app.packageName}.ppsspp"

        internal fun directory(app: Context) = File(app.cacheDir, "ppsspp-handoff")

        internal fun isDocument(file: File) = stagedName.matches(file.name)

        private fun documentId(file: File) = "${file.nameWithoutExtension}:$EBOOT_NAME"

        internal fun uri(app: Context, file: File): Uri {
            require(isDocument(file))
            // PPSSPP 1.20.4 resolves loose packages from their virtual parent and EBOOT name.
            val encoded = Uri.encode(documentId(file)).replace(".", "%2E")
            return Uri.Builder().scheme("content").authority(authority(app))
                .encodedPath("/document/$encoded").build()
        }
    }
}
