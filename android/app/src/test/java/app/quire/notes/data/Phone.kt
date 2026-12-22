package app.quire.notes.data

import android.database.Cursor
import android.net.Uri
import android.provider.DocumentsContract
import android.webkit.MimeTypeMap
import java.io.File
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.io.RandomAccessFile
import java.lang.reflect.Proxy

/**
 * The shared storage of a phone, as the Storage Access Framework gives it. The files are real
 * files in [root]. It follows ExternalStorageProvider and FileUtils of Android:
 *
 * - A name keeps its letter case, but "ideas" and "Ideas" are one file.
 * - The characters " * : < > ? | and \ become "_" in a new name, and a name longer than 255
 *   bytes loses its middle.
 * - A new name that is taken gets a number: "Ideas (1).md".
 */
class Phone(private val root: File) {
    /** A file that another app shares, such as a picked photo. */
    class Shared(val name: String?, val type: String?, val bytes: ByteArray)

    val shared = HashMap<Uri, Shared>()

    /** Names of files whose stream is null, as when the app behind them stopped. */
    val dead = HashSet<String>()

    /** False for an app that can't move documents, such as a cloud drive. */
    var canMove = true

    /** False for an app that does not know the mode "wt". */
    var canCut = true

    /** The room for new text, in bytes. */
    @Volatile
    var room = Long.MAX_VALUE

    /** Runs before each read of a file, with its name. */
    @Volatile
    var onRead: (String) -> Unit = {}

    /** The permission for the folder is there. */
    @Volatile
    var allowed = true

    fun tree(folder: String): Uri = Uri.parse("content://com.android.externalstorage.documents/tree/" + Uri.encode("primary:$folder"))

    private fun child(dir: File, name: String): File? = dir.listFiles()?.find { it.name.equals(name, ignoreCase = true) }

    private fun file(id: String): File {
        if (!allowed) throw SecurityException("Permission Denial: opening provider requires that you obtain access using ACTION_OPEN_DOCUMENT")
        var f = root
        for (p in id.removePrefix("primary:").split('/').filter { it.isNotEmpty() }) {
            f = child(f, p) ?: throw IllegalArgumentException("Failed to determine if $id is child of the tree: java.io.FileNotFoundException: Missing file for $id")
        }
        return f
    }

    private fun id(f: File): String = "primary:" + f.relativeTo(root).path

    private fun mime(f: File): String =
        if (f.isDirectory) DIR else MimeTypeMap.getSingleton().getMimeTypeFromExtension(f.extension.lowercase()) ?: UNKNOWN

    /** The name that Android gives to a new file. */
    private fun valid(name: String): String {
        val s = StringBuilder(name.map { if (it in "\"*/:<>?\\|\u007f" || it < ' ') '_' else it }.joinToString(""))
        fun bytes() = s.toString().toByteArray().size
        if (bytes() <= 255) return s.toString()
        while (bytes() > 252) s.deleteCharAt(s.length / 2)
        return s.insert(s.length / 2, "...").toString()
    }

    private fun unique(dir: File, name: String, folder: Boolean): File {
        val dot = if (folder) -1 else name.lastIndexOf('.')
        val stem = if (dot >= 0) name.substring(0, dot) else name
        val ext = if (dot >= 0) name.substring(dot) else ""
        var n = 0
        while (true) {
            val cand = if (n == 0) stem + ext else "$stem ($n)$ext"
            if (child(dir, cand) == null) return File(dir, cand)
            n++
        }
    }

    fun create(parent: String, mime: String, name: String): String {
        val dir = file(parent)
        val f = unique(dir, valid(name), mime == DIR)
        if (mime == DIR) f.mkdir() else f.createNewFile()
        return id(f)
    }

    fun rename(id: String, name: String): String {
        val f = file(id)
        val to = unique(f.parentFile!!, valid(name), folder = false)
        if (!f.renameTo(to)) throw IllegalStateException("Failed to rename to $to")
        return id(to)
    }

    fun move(id: String, parent: String): String {
        if (!canMove) throw UnsupportedOperationException("Move not supported")
        val f = file(id)
        val dir = file(parent)
        if (child(dir, f.name) != null) throw IllegalStateException("Already exists ${f.name}")
        val to = File(dir, f.name)
        if (!f.renameTo(to)) throw IllegalStateException("Failed to move to $to")
        return id(to)
    }

    fun delete(id: String): Boolean = file(id).deleteRecursively()

    fun type(uri: Uri): String? = shared[uri]?.type

    fun release() {
        allowed = false
    }

    fun read(uri: Uri): InputStream? {
        shared[uri]?.let { return it.bytes.inputStream() }
        val f = file(DocumentsContract.getDocumentId(uri))
        onRead(f.name)
        return if (f.name in dead) null else f.inputStream()
    }

    fun write(uri: Uri, mode: String): OutputStream? {
        val f = file(DocumentsContract.getDocumentId(uri))
        if (!f.canWrite()) throw FileNotFoundException("open failed: EACCES (Permission denied)")
        if ('t' in mode && !canCut) throw IllegalArgumentException("Bad mode: $mode")
        // Since Android 10, "w" keeps what is behind the new bytes.
        val r = RandomAccessFile(f, "rw")
        if ('t' in mode) r.setLength(0)
        return object : FileOutputStream(r.fd) {
            override fun write(b: ByteArray) {
                val n = minOf(room, b.size.toLong()).toInt()
                super.write(b, 0, n)
                if (n < b.size) throw IOException("write failed: ENOSPC (No space left on device)")
            }

            override fun close() = r.close()
        }
    }

    /** The columns are the ones of DocumentsContract.Document and OpenableColumns, which have the same names. */
    fun query(uri: Uri, columns: Array<String>): Cursor? {
        val rows: List<Map<String, Any?>> = shared[uri]?.let { listOf(mapOf("_display_name" to it.name, "_size" to it.bytes.size.toLong())) } ?: run {
            val f = file(DocumentsContract.getDocumentId(uri))
            val all = if (uri.getPathSegments().last() == "children") f.listFiles()!!.toList() else listOf(f)
            all.map { mapOf("document_id" to id(it), "_display_name" to it.name, "mime_type" to mime(it), "_size" to it.length(), "last_modified" to it.lastModified()) }
        }
        var at = -1
        return Proxy.newProxyInstance(Cursor::class.java.classLoader, arrayOf(Cursor::class.java)) { _, m, args ->
            when (m.name) {
                "moveToNext" -> ++at < rows.size
                "moveToFirst" -> rows.isNotEmpty().also { at = 0 }
                "getString" -> rows[at][columns[args[0] as Int]]?.toString()
                "getLong" -> rows[at][columns[args[0] as Int]] as? Long ?: 0L
                "isNull" -> rows[at][columns[args[0] as Int]] == null
                "close" -> null
                else -> throw UnsupportedOperationException(m.name)
            }
        } as Cursor
    }

    private companion object {
        const val DIR = "vnd.android.document/directory"
        const val UNKNOWN = "application/octet-stream"
    }
}
