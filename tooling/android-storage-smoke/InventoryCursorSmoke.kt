/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.storagesmoke

import android.database.MatrixCursor
import io.github.boburning.rabbitden.androidlibrary.advanceInventoryCursor
import java.io.IOException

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
