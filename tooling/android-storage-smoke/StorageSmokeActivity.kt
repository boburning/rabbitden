/* SPDX-License-Identifier: GPL-3.0-or-later */
package io.github.boburning.rabbitden.storagesmoke

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.ContentResolver
import android.content.Intent
import android.content.pm.PackageManager
import android.database.Cursor
import android.net.Uri
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.util.AtomicFile
import android.util.Log
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import io.github.boburning.rabbitden.androidlibrary.ProviderInventoryCursor
import java.io.File
import java.io.FileNotFoundException
import java.util.concurrent.Executors
import org.json.JSONObject

private const val REQUEST_TREE = 1
private const val REQUEST_COPY = 2
private const val NES_FAMICOM_SYSTEM = 7
private const val READ = Intent.FLAG_GRANT_READ_URI_PERMISSION
private const val WRITE = Intent.FLAG_GRANT_WRITE_URI_PERMISSION
private const val FIXTURE_NAME = "fixture.txt"
private const val FIXTURE_FOLDER = "Reviewed"
private const val COPY_NAME = "rabbitden-verified-copy.txt"
private const val PSP_COPY_NAME = "rabbitden-verified-copy.pbp"
private const val PSP_FIXTURE_FINGERPRINT =
    "152664 7d83a5e28740699623a4e37feb118699e9e117e8c0277e5b4b50becc6154ddd6"
private const val PPSSPP_PACKAGE = "org.ppsspp.ppsspp"
private const val PPSSPP_ACTIVITY = "org.ppsspp.ppsspp.PpssppActivity"
private const val FIXTURE_AUTHORITY = "com.android.externalstorage.documents"
private const val FIXTURE_TREE = "primary:Documents/RabbitDenFeasibility"
private const val OUTPUT_TREE = "primary:Documents/RabbitDenOutputFeasibility"
private val UNAVAILABLE_DOCUMENT_FLAGS = Document.FLAG_VIRTUAL_DOCUMENT or Document.FLAG_PARTIAL
private val ENTRY_COLUMNS = arrayOf(Document.COLUMN_MIME_TYPE, Document.COLUMN_FLAGS, Document.COLUMN_SIZE)

class StorageSmokeActivity : Activity() {
    private lateinit var status: TextView
    private lateinit var choose: Button
    private lateinit var saveCopy: Button
    private lateinit var release: Button
    private lateinit var openPpsspp: Button
    private val app by lazy { applicationContext }
    private val resolver: ContentResolver get() = app.contentResolver
    private val databasePath: String get() = app.getDatabasePath("storage-smoke.sqlite3").path
    private val state by lazy { app.getSharedPreferences("storage_smoke", MODE_PRIVATE) }
    private val copyReceipt by lazy {
        val name = if (ppssppHandoff) "verified-ppsspp-copy.json" else "verified-copy.json"
        AtomicFile(File(app.filesDir, name))
    }
    private val identityReceipt by lazy { AtomicFile(File(app.filesDir, "ra-check.json")) }
    private var readGeneration = 0
    private var raSystemId = NES_FAMICOM_SYSTEM
    private var raPageGameId = 0
    private var source: ReviewedSource? = null
    private var pendingCopy: ReviewedSource? = null
    private var copying = false
    private var ppssppHandoff = false
    private var checkingHandoff = false
    private var openingPpsspp = false
    private var recheckAfterHandoff = false
    private var launchableCopy: SavedCopy? = null

    private external fun fingerprint(descriptor: Int, declaredSize: Long): String?
    private external fun copyBytes(source: Int, output: Int, reviewedSize: Long): String?
    private external fun registerDocumentTree(databasePath: String, authority: String, documentId: CharArray): String?
    private external fun publishInventory(
        databasePath: String,
        rootId: String,
        cacheDirectory: String,
        cursor: ProviderInventoryCursor,
    ): Boolean
    private external fun observeDocument(
        databasePath: String,
        rootId: String,
        documentId: CharArray,
        descriptor: ParcelFileDescriptor,
        declaredSize: Long,
    ): String?
    private external fun identifyDocument(
        databasePath: String,
        rootId: String,
        documentId: CharArray,
        descriptor: ParcelFileDescriptor,
        systemId: Int,
    ): String?
    private external fun prepareDocument(
        databasePath: String,
        capturePath: String,
        rootId: String,
        documentId: CharArray,
        descriptor: ParcelFileDescriptor,
        stagingDescriptor: Int,
        systemId: Int,
        pageGameId: Int,
    ): String?
    private external fun findDocument(
        cursor: Cursor,
        name: String,
        directoryMime: String,
        directory: Boolean,
        unavailableFlags: Int,
    ): String?
    private external fun readByteDocumentSize(cursor: Cursor, directoryMime: String, unavailableFlags: Int): Long
    private external fun canCreateFiles(
        cursor: Cursor,
        directoryMime: String,
        unavailableFlags: Int,
        createFlag: Int,
    ): Boolean

    private data class ReviewedSource(val uri: Uri, val fingerprint: String)
    private data class SavedCopy(val tree: Uri, val document: Uri, val fingerprint: String)
    private data class StagedCopy(
        val name: String,
        val mimeType: String,
        val fingerprint: String,
        val preparation: JSONObject? = null,
    )
    private data class DocumentReference(val tree: Uri, val id: String) {
        fun uri(): Uri = DocumentsContract.buildDocumentUriUsingTree(tree, id)
    }

    private companion object {
        val storage = Executors.newSingleThreadExecutor()

        init {
            System.loadLibrary("rabbitden_storage_smoke")
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        checkInventoryCursorEnd()
        raSystemId = intent.getIntExtra("ra-system-id", NES_FAMICOM_SYSTEM)
        raPageGameId = intent.getIntExtra("ra-page-game-id", 0)
        ppssppHandoff = raPageGameId <= 0 && intent.getBooleanExtra("ppsspp-handoff", false)
        recheckAfterHandoff = ppssppHandoff && savedInstanceState?.getBoolean("recheckAfterHandoff") == true
        val pendingUri = savedInstanceState?.getString("pendingCopyUri")
        val pendingFingerprint = savedInstanceState?.getString("pendingCopyFingerprint")
        if (pendingUri != null && pendingFingerprint != null) {
            pendingCopy = ReviewedSource(Uri.parse(pendingUri), pendingFingerprint)
        }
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
            text = if (raPageGameId > 0) "Prepare cartridge" else "Save a copy"
            isAllCaps = false
            isEnabled = false
            setOnClickListener { chooseCopy() }
        }
        release = Button(this).apply {
            text = "Release access"
            isAllCaps = false
            setOnClickListener { releaseAccess() }
        }
        openPpsspp = Button(this).apply {
            text = "Open verified copy in PPSSPP"
            isAllCaps = false
            isEnabled = false
            setOnClickListener { openVerifiedPspCopy() }
        }
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, 96, 0, 0)
            addView(choose)
            addView(saveCopy)
            if (ppssppHandoff) addView(openPpsspp)
            addView(release)
            addView(status)
        })
        choose.requestFocus()
        if (!recheckAfterHandoff) showStoredAccess()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        outState.putBoolean("recheckAfterHandoff", recheckAfterHandoff)
        pendingCopy?.let {
            outState.putString("pendingCopyUri", it.uri.toString())
            outState.putString("pendingCopyFingerprint", it.fingerprint)
        }
        super.onSaveInstanceState(outState)
    }

    override fun onResume() {
        super.onResume()
        if (recheckAfterHandoff && !copying) {
            openingPpsspp = false
            showStoredAccess(returned = true)
        }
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
        val selected = source ?: return
        if (copying || pendingCopy != null) return
        pendingCopy = selected
        val initial = DocumentsContract.buildDocumentUri(FIXTURE_AUTHORITY, OUTPUT_TREE)
        startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
            addFlags(READ or WRITE or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
            putExtra(DocumentsContract.EXTRA_INITIAL_URI, initial)
        }, REQUEST_COPY)
    }

    @Deprecated("Only this standalone Activity uses the platform callback.")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == REQUEST_COPY) {
            val selected = pendingCopy
            pendingCopy = null
            val destination = data?.data
            if (resultCode != RESULT_OK || destination == null) {
                readGeneration += 1
                source = selected ?: source
                updateControls()
                status.text = "Copy picker canceled"
            } else {
                saveResult(selected, destination, data.flags)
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
            resolver.takePersistableUriPermission(tree, READ)
        } catch (_: SecurityException) {
            status.text = "Read access could not be retained"
            return
        }
        check(state.edit().putString("tree", tree.toString()).commit())
        showStoredAccess()
    }

    private fun releaseAccess() {
        val tree = state.getString("tree", null)?.let(Uri::parse) ?: return
        storage.execute {
            if (hasReadGrant(tree)) resolver.releasePersistableUriPermission(tree, READ)
            runOnUiThread { if (!isDestroyed) showStoredAccess() }
        }
    }

    private fun showStoredAccess(returned: Boolean = false) {
        val generation = ++readGeneration
        source = null
        launchableCopy = null
        updateControls()
        val tree = state.getString("tree", null)?.let(Uri::parse)
        if (tree == null) {
            status.text = "No selected folder"
            return
        }
        storage.execute {
            val hasSource = hasReadGrant(tree)
            val result = runCatching {
                if (!hasSource) null else observeSelectedDocument(tree)
            }.getOrNull()
            val prior = runCatching { readCopy() }
            val saved = prior.getOrNull()
            val copyFingerprint = if (saved != null) runCatching {
                if (!hasReadGrant(saved.tree)) null
                else fingerprintDocument(saved.document)?.takeIf { it == saved.fingerprint }
            }.getOrNull() else null
            runOnUiThread {
                if (!isDestroyed && generation == readGeneration) {
                    source = result
                    launchableCopy = saved?.takeIf { ppssppHandoff && copyFingerprint == PSP_FIXTURE_FINGERPRINT }
                    updateControls()
                    status.text = when {
                        returned && launchableCopy != null -> {
                            Log.i("RabbitDenSmoke", "Reopened PPSSPP fixture copy after resume")
                            "Copy verified after return"
                        }
                        returned -> "Could not verify the copy after return"
                        !hasSource -> "Retained read access unavailable"
                        result == null -> "Fixture could not be read"
                        copyFingerprint != null -> "Reopened verified copy: $copyFingerprint"
                        saved != null || prior.isFailure -> "Saved copy could not be verified"
                        else -> "Read through Rust: ${result.fingerprint}"
                    }
                }
            }
        }
    }

    private fun updateControls() {
        val available = !copying && !checkingHandoff && !openingPpsspp
        choose.isEnabled = available
        release.isEnabled = available
        saveCopy.isEnabled = available && source != null
        openPpsspp.isEnabled = available && launchableCopy != null
    }

    private fun openVerifiedPspCopy() {
        val saved = launchableCopy ?: return
        checkingHandoff = true
        updateControls()
        storage.execute {
            val verified = runCatching {
                hasReadGrant(saved.tree) && fingerprintDocument(saved.document) == PSP_FIXTURE_FINGERPRINT
            }.getOrDefault(false)
            runOnUiThread {
                if (isDestroyed || isFinishing) return@runOnUiThread
                checkingHandoff = false
                if (!verified) {
                    launchableCopy = null
                    status.text = "The saved copy changed or could not be read"
                } else {
                    launchPpsspp(saved.document)
                }
                updateControls()
            }
        }
    }

    private fun launchPpsspp(document: Uri) {
        // PPSSPP rebuilds the URI when it opens a loose PBP. Match that
        // spelling so Android's exact URI grant covers the later open.
        val encodedPath = document.pathSegments.joinToString("/", prefix = "/") { segment ->
            buildString {
                val hex = "0123456789ABCDEF"
                for (byte in segment.encodeToByteArray()) {
                    val value = byte.toInt() and 0xff
                    val character = value.toChar()
                    if (character in 'A'..'Z' || character in 'a'..'z' || character in '0'..'9' || character == '_') {
                        append(character)
                    } else {
                        append('%').append(hex[value shr 4]).append(hex[value and 0xf])
                    }
                }
            }
        }
        val emulatorDocument = document.buildUpon().encodedPath(encodedPath).build()
        val launch = Intent(Intent.ACTION_VIEW, emulatorDocument)
            .setComponent(ComponentName(PPSSPP_PACKAGE, PPSSPP_ACTIVITY))
            .addFlags(READ)
        try {
            startActivity(launch)
            openingPpsspp = true
            recheckAfterHandoff = true
        } catch (_: ActivityNotFoundException) {
            status.text = "PPSSPP could not be opened"
        } catch (_: SecurityException) {
            status.text = "PPSSPP could not read the saved copy"
        }
    }

    private fun saveResult(selected: ReviewedSource?, tree: Uri, flags: Int) {
        if (selected == null || tree.authority != FIXTURE_AUTHORITY ||
            !DocumentsContract.isTreeUri(tree) ||
            DocumentsContract.getTreeDocumentId(tree) != OUTPUT_TREE ||
            (flags and (READ or WRITE)) != (READ or WRITE)
        ) {
            status.text = "Choose the separate output folder"
            return
        }
        readGeneration += 1
        copying = true
        recheckAfterHandoff = false
        launchableCopy = null
        updateControls()
        storage.execute {
            val copied = runCatching { copyVerified(selected, tree) }.getOrNull()
            runOnUiThread {
                if (!isDestroyed) {
                    copying = false
                    source = selected
                    if (copied != null && ppssppHandoff) {
                        showStoredAccess()
                        return@runOnUiThread
                    }
                    updateControls()
                    status.text = if (copied != null) "Verified copy: $copied"
                        else "Copy could not be verified. Check the destination."
                }
            }
        }
    }

    private fun copyVerified(source: ReviewedSource, tree: Uri): String? {
        if (checkCallingOrSelfUriPermission(tree, WRITE) != PackageManager.PERMISSION_GRANTED) return null
        val folder = DocumentsContract.buildDocumentUriUsingTree(tree, OUTPUT_TREE)
        val allowsCreation = resolver.query(folder, ENTRY_COLUMNS, null, null, null)?.use { entry ->
            entry.moveToFirst() && canCreateFiles(
                entry, Document.MIME_TYPE_DIR, UNAVAILABLE_DOCUMENT_FLAGS, Document.FLAG_DIR_SUPPORTS_CREATE,
            )
        } ?: false
        if (!allowsCreation) return null
        val staged = File.createTempFile("verified-copy-", ".tmp", app.cacheDir)
        try {
            val publication = stageCopy(source, staged) ?: return null
            val size = publication.fingerprint.substringBefore(' ').toLong()
            val destination = DocumentsContract.createDocument(resolver, folder, publication.mimeType, publication.name)
                ?: return null
            var recorded = false
            try {
                val copied = resolver.openFileDescriptor(destination, "rw")?.use { output ->
                    val result = ParcelFileDescriptor.open(staged, ParcelFileDescriptor.MODE_READ_ONLY).use { input ->
                        copyBytes(input.fd, output.fd, size)
                    } ?: return@use null
                    output.checkError()
                    result
                } ?: return null
                if (copied != publication.fingerprint || fingerprintDocument(destination) != publication.fingerprint) {
                    return null
                }
                // Retain read access after independently reopening the result.
                val alreadyRetained = hasReadGrant(tree)
                resolver.takePersistableUriPermission(tree, READ)
                try {
                    recorded = writeCopy(SavedCopy(tree, destination, copied), publication.preparation)
                    if (!recorded) return null
                } finally {
                    if (!recorded && !alreadyRetained) resolver.releasePersistableUriPermission(tree, READ)
                }
                return copied
            } finally {
                if (!recorded) runCatching { DocumentsContract.deleteDocument(resolver, destination) }
            }
        } finally {
            staged.delete()
        }
    }

    private fun stageCopy(source: ReviewedSource, staged: File): StagedCopy? {
        if (ppssppHandoff && source.fingerprint != PSP_FIXTURE_FINGERPRINT) return null
        val size = source.fingerprint.substringBefore(' ').toLongOrNull() ?: return null
        return resolver.openFileDescriptor(source.uri, "r")?.use { input ->
            ParcelFileDescriptor.open(staged, ParcelFileDescriptor.MODE_READ_WRITE).use stage@{ output ->
                if (raPageGameId <= 0) {
                    val copied = copyBytes(input.fd, output.fd, size) ?: return@stage null
                    input.checkError()
                    if (copied != source.fingerprint) return@stage null
                    return@stage if (ppssppHandoff) {
                        StagedCopy(PSP_COPY_NAME, "application/octet-stream", copied)
                    } else {
                        StagedCopy(COPY_NAME, "text/plain", copied)
                    }
                }
                val tree = state.getString("tree", null)?.let(Uri::parse) ?: return@stage null
                if (!hasReadGrant(tree)) return@stage null
                val documentId = DocumentsContract.getDocumentId(source.uri)
                if (DocumentsContract.buildDocumentUriUsingTree(tree, documentId) != source.uri) return@stage null
                val rootId = rememberTree(tree) ?: return@stage null
                val json = prepareDocument(
                    databasePath, File(app.filesDir, "ra-capture.json").path, rootId,
                    documentId.toCharArray(), input, output.fd, raSystemId, raPageGameId,
                ) ?: return@stage null
                val result = JSONObject(json)
                if (result.getString("state") != "prepared") return@stage null
                val copy = result.getJSONObject("copy")
                if (copy.getString("sourceSha256") != source.fingerprint.substringAfter(' ')) return@stage null
                val name = "rabbitden-prepared.${copy.getString("extension")}"
                val expected = "${copy.getLong("outputBytes")} ${copy.getString("outputSha256")}"
                StagedCopy(name, "application/octet-stream", expected, copy)
            }
        }
    }

    private fun readCopy(): SavedCopy? {
        val data = try {
            JSONObject(copyReceipt.readFully().decodeToString())
        } catch (_: FileNotFoundException) {
            return null
        }
        return SavedCopy(Uri.parse(data.getString("tree")), Uri.parse(data.getString("document")),
            data.getString("fingerprint"))
    }

    private fun writeCopy(copy: SavedCopy, preparation: JSONObject?): Boolean {
        val data = JSONObject().put("tree", copy.tree.toString())
            .put("document", copy.document.toString()).put("fingerprint", copy.fingerprint)
            .put("preparation", preparation)
            .toString()
        writeReceipt(copyReceipt, data)
        return copyReceipt.readFully().decodeToString() == data
    }

    private fun writeReceipt(file: AtomicFile, data: String) {
        val output = file.startWrite()
        try {
            output.write(data.encodeToByteArray())
            output.fd.sync()
        } catch (error: Exception) {
            file.failWrite(output)
            throw error
        }
        file.finishWrite(output)
    }

    private fun hasReadGrant(uri: Uri): Boolean =
        resolver.persistedUriPermissions.any { it.uri == uri && it.isReadPermission }

    private fun rememberTree(tree: Uri): String? {
        val authority = tree.authority ?: return null
        val documentId = DocumentsContract.getTreeDocumentId(tree)
        if (authority != FIXTURE_AUTHORITY || documentId != FIXTURE_TREE) return null
        return registerDocumentTree(
            databasePath,
            authority,
            documentId.toCharArray(),
        )
    }

    private fun observeSelectedDocument(tree: Uri): ReviewedSource? {
        val rootId = rememberTree(tree) ?: return null
        ProviderInventoryCursor(resolver, tree) { hasReadGrant(tree) }.use { cursor ->
            if (!publishInventory(databasePath, rootId, app.cacheDir.path, cursor)) return null
        }
        val document = fixtureDocument(tree) ?: return null
        val uri = document.uri()
        val size = byteDocumentSize(uri) ?: return null
        val documentId = document.id.toCharArray()
        val observed = resolver.openFileDescriptor(uri, "r")?.use { descriptor ->
            observeDocument(databasePath, rootId, documentId, descriptor, size)
        } ?: return null
        val checked = runCatching {
            resolver.openFileDescriptor(uri, "r")?.use { descriptor ->
                identifyDocument(databasePath, rootId, documentId, descriptor, raSystemId)
            }
        }.getOrNull()
        writeReceipt(identityReceipt, checked ?: "null")
        return ReviewedSource(uri, observed)
    }

    private fun fingerprintDocument(document: Uri): String? {
        val size = byteDocumentSize(document) ?: return null
        return resolver.openFileDescriptor(document, "r")?.use { descriptor ->
            val result = fingerprint(descriptor.fd, size) ?: return@use null
            descriptor.checkError()
            result
        }
    }

    private fun byteDocumentSize(document: Uri): Long? =
        resolver.query(
            document,
            ENTRY_COLUMNS,
            null,
            null,
            null,
        )?.use { entry ->
            if (!entry.moveToFirst()) return@use null
            // Rust returns -1 for an unknown size and a lower value for unavailable bytes.
            readByteDocumentSize(entry, Document.MIME_TYPE_DIR, UNAVAILABLE_DOCUMENT_FLAGS).takeIf { it >= -1 }
        }

    private fun fixtureDocument(tree: Uri): DocumentReference? {
        val treeId = DocumentsContract.getTreeDocumentId(tree)
        if (tree.authority != FIXTURE_AUTHORITY || treeId != FIXTURE_TREE) return null
        val root = DocumentReference(tree, treeId)
        val folder = findChild(root, FIXTURE_FOLDER, directory = true) ?: return null
        return findChild(folder, FIXTURE_NAME, directory = false)
    }

    private fun findChild(parent: DocumentReference, name: String, directory: Boolean): DocumentReference? {
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(parent.tree, parent.id)
        val id = resolver.query(
            children,
            ENTRY_COLUMNS + arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME),
            null,
            null,
            null,
        )?.use { entries ->
            if (entries.extras.getBoolean(DocumentsContract.EXTRA_LOADING)) return@use null
            findDocument(entries, name, Document.MIME_TYPE_DIR, directory, UNAVAILABLE_DOCUMENT_FLAGS)
        } ?: return null
        return DocumentReference(parent.tree, id)
    }
}
