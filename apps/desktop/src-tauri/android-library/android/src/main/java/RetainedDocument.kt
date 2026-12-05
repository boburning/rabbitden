/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.content.ContentResolver
import android.net.Uri
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import java.io.FileNotFoundException

internal fun ContentResolver.retainedTree(authority: String, id: String): Uri? =
    persistedUriPermissions.firstOrNull { permission ->
        permission.isReadPermission && permission.uri.authority == authority &&
            DocumentsContract.isTreeUri(permission.uri) &&
            DocumentsContract.getTreeDocumentId(permission.uri) == id
    }?.uri

internal fun ContentResolver.openRetainedDocument(
    authority: String,
    treeId: String,
    documentId: String,
    signal: CancellationSignal = CancellationSignal(),
): ParcelFileDescriptor? {
    val tree = retainedTree(authority, treeId) ?: return null
    val uri = DocumentsContract.buildDocumentUriUsingTree(tree, documentId)
    // A document ID with malformed UTF-16 can change during URI encoding.
    if (DocumentsContract.getDocumentId(uri) != documentId) return null
    val handler = Handler(Looper.getMainLooper())
    val cancel = Runnable { signal.cancel() }
    handler.postDelayed(cancel, 10000)
    return try {
        openFileDescriptor(uri, "r", signal)
    } catch (_: FileNotFoundException) {
        null
    } catch (_: SecurityException) {
        null
    } finally {
        handler.removeCallbacks(cancel)
    }
}
