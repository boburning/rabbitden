/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.androidlibrary

import android.os.ParcelFileDescriptor

internal object PspStaging {
    init {
        System.loadLibrary("rabbitden_desktop")
    }

    external fun stageDocument(
        databasePath: String,
        rootId: String,
        documentId: CharArray,
        source: ParcelFileDescriptor,
        staging: ParcelFileDescriptor,
        inventoryRevision: Long,
        sourceSha256: String,
    ): String?
}
