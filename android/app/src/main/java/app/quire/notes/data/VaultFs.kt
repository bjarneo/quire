package app.quire.notes.data

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.webkit.MimeTypeMap
import androidx.documentfile.provider.DocumentFile
import app.quire.notes.core.Md
import app.quire.notes.core.Paths
import java.io.File
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.io.IOException
import java.util.Collections
import java.util.concurrent.ConcurrentHashMap

/** The size and the change time in milliseconds of a file, to tell when it changed. */
data class Stamp(val size: Long, val time: Long)

/**
 * A loaded vault: the text of each note, the folders, and the image files with their stamps.
 * With [trash], the vault has a `.trash` folder, so Quire deleted something in it.
 */
class Loaded(
    val files: Map<String, String>,
    val folders: Set<String>,
    val images: Map<String, Stamp> = emptyMap(),
    val trash: Boolean = false,
)

/**
 * Reads and writes the .md files of one vault. Paths are relative to the vault root and use "/".
 * All calls block. The view model calls them on one background thread, in order.
 */
interface VaultFs {
    val displayPath: String

    /** The name that this storage gives a new file or folder with the name [name]. */
    fun nameFor(name: String): String = name

    fun load(): Loaded

    /**
     * Writes a note and makes its folders. The answer is the path that the note has now. It is
     * another path when the storage did not take the name, for example because another app made a
     * file with it. [writeBytes], [rename], [move] and [mkdirs] answer in the same way.
     */
    fun write(path: String, content: String): String

    /** The bytes of a file, such as an image. */
    fun readBytes(path: String): ByteArray

    /** Writes the bytes of a file, such as an image, and makes its folders. */
    fun writeBytes(path: String, bytes: ByteArray): String
    fun rename(from: String, to: String): String
    fun delete(path: String)
    fun mkdirs(dir: String): String

    /** Moves a note into another folder. Fails when a file with that name is already there. */
    fun move(from: String, to: String): String

    /**
     * Moves the folder [dir] with all its files and subfolders into .trash, under the name from
     * [Md.trashDirName]. Files that are not notes move too.
     */
    fun deleteDir(dir: String)
}

/** Keeps line endings and a byte order mark the way the file had them. The editor sees "\n" only. */
abstract class BaseFs : VaultFs {
    private val crlf: MutableSet<String> = Collections.synchronizedSet(HashSet())
    private val bom: MutableSet<String> = Collections.synchronizedSet(HashSet())

    protected fun decode(path: String, raw: String): String {
        var t = raw
        if (t.startsWith('﻿')) {
            bom.add(path)
            t = t.substring(1)
        } else {
            bom.remove(path)
        }
        if (t.contains("\r\n")) {
            crlf.add(path)
            t = t.replace("\r\n", "\n")
        } else {
            crlf.remove(path)
        }
        return t
    }

    protected fun encode(path: String, text: String): String {
        var t = text
        if (path in crlf) t = t.replace("\n", "\r\n")
        if (path in bom) t = "﻿" + t
        return t
    }

    protected fun moveFlags(from: String, to: String) {
        if (crlf.remove(from)) crlf.add(to)
        if (bom.remove(from)) bom.add(to)
    }

    protected fun skip(name: String) = name.startsWith(".") || name == "node_modules"

    /** Drops the line-ending flags of the notes in [dir], after the folder went away. */
    protected fun forgetDir(dir: String) {
        crlf.removeAll { Md.inDir(it, dir) }
        bom.removeAll { Md.inDir(it, dir) }
    }
}

/** A vault in the app's own storage, for example files/vaults/Field Notes. */
class LocalFs(private val root: File) : BaseFs() {
    override val displayPath: String = root.absolutePath

    override fun load(): Loaded {
        if (!root.isDirectory) throw FileNotFoundException("The folder ${root.absolutePath} does not exist.")
        val files = LinkedHashMap<String, String>()
        val folders = LinkedHashSet<String>()
        val images = LinkedHashMap<String, Stamp>()
        fun walk(dir: File, rel: String) {
            val kids = dir.listFiles() ?: return
            for (k in kids.sortedBy { it.name }) {
                if (skip(k.name)) continue
                val r = Md.join(rel, k.name)
                if (k.isDirectory) {
                    folders.add(r)
                    walk(k, r)
                } else if (Md.isNote(k.name)) {
                    files[r] = decode(r, k.readText())
                } else if (Md.isImage(k.name)) {
                    images[r] = Stamp(k.length(), k.lastModified())
                }
            }
        }
        walk(root, "")
        return Loaded(files, folders, images, File(root, ".trash").isDirectory)
    }

    override fun readBytes(path: String): ByteArray = File(root, path).readBytes()

    override fun writeBytes(path: String, bytes: ByteArray): String {
        val f = File(root, path)
        f.parentFile?.mkdirs()
        val tmp = File(f.parentFile, ".${f.name}.tmp")
        tmp.writeBytes(bytes)
        if (!tmp.renameTo(f)) {
            f.writeBytes(bytes)
            tmp.delete()
        }
        return path
    }

    override fun write(path: String, content: String): String = writeBytes(path, encode(path, content).toByteArray(Charsets.UTF_8))

    override fun rename(from: String, to: String): String {
        val a = File(root, from)
        val b = File(root, to)
        // The file system would put the note over a file that Quire does not know.
        if (b.exists()) throw IOException("${b.name} is already in ${Md.dir(to).ifEmpty { "the folder root" }}.")
        b.parentFile?.mkdirs()
        if (!a.renameTo(b)) throw IOException("Could not rename $from")
        moveFlags(from, to)
        return to
    }

    /** Moves the file to `.trash` inside the folder, so a mistaken delete can be undone. The name keeps its extension. */
    override fun delete(path: String) {
        val src = File(root, path)
        if (!src.exists()) return
        val trash = File(root, ".trash")
        trash.mkdirs()
        val dst = File(trash, Md.trashFileName(path) { File(trash, it).exists() })
        if (!src.renameTo(dst)) {
            src.copyTo(dst)
            src.delete()
        }
    }

    override fun mkdirs(dir: String): String {
        val d = File(root, dir)
        if (!d.isDirectory && !d.mkdirs()) throw IOException("Quire cannot create $dir")
        return dir
    }

    override fun move(from: String, to: String): String {
        val a = File(root, from)
        val b = File(root, to)
        if (b.exists()) throw IOException("${b.name} is already in ${Md.dir(to).ifEmpty { "the folder root" }}.")
        b.parentFile?.mkdirs()
        if (!a.renameTo(b)) throw IOException("Could not move $from")
        moveFlags(from, to)
        return to
    }

    override fun deleteDir(dir: String) {
        val src = File(root, dir)
        if (dir.isEmpty() || !src.isDirectory) return
        val trash = File(root, ".trash")
        trash.mkdirs()
        val dst = File(trash, Md.trashDirName(dir) { File(trash, it).exists() })
        if (!src.renameTo(dst)) {
            src.copyRecursively(dst)
            if (!src.deleteRecursively()) throw IOException("Could not remove $dir after the copy to .trash")
        }
        forgetDir(dir)
    }
}

/** A vault in a folder that the person picked with the Storage Access Framework. */
class SafFs(private val ctx: Context, private val tree: Uri) : BaseFs() {
    private val cr = ctx.contentResolver
    private val rootId: String = DocumentsContract.getTreeDocumentId(tree)
    private val rootUri: Uri = DocumentsContract.buildDocumentUriUsingTree(tree, rootId)

    // The address of each document, by its path. A load fills a new map and puts it in place at
    // the end. So another thread can read an image at any time, and a load that fails changes nothing.
    @Volatile
    private var docs = ConcurrentHashMap<String, Uri>()

    // The description runs a provider query, so the view model reads it on the background thread first.
    override val displayPath: String by lazy { describe(ctx, tree) }

    /** A file or a folder inside a folder. */
    private inner class Kid(val id: String, val name: String, val mime: String, val size: Long, val time: Long) {
        val uri: Uri get() = DocumentsContract.buildDocumentUriUsingTree(tree, id)
        val isDir: Boolean get() = mime == Document.MIME_TYPE_DIR
    }

    private fun kids(dirId: String): List<Kid> {
        val kids = ArrayList<Kid>()
        val cursor = cr.query(
            DocumentsContract.buildChildDocumentsUriUsingTree(tree, dirId),
            arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE, Document.COLUMN_LAST_MODIFIED),
            null, null, null
        ) ?: throw IOException("Quire cannot read this folder.")
        cursor.use { c ->
            while (c.moveToNext()) {
                val size = if (c.isNull(3)) -1L else c.getLong(3)
                val time = if (c.isNull(4)) 0L else c.getLong(4)
                kids.add(Kid(c.getString(0), c.getString(1) ?: "", c.getString(2) ?: "", size, time))
            }
        }
        return kids
    }

    private fun kids(dir: Uri): List<Kid> = kids(DocumentsContract.getDocumentId(dir))

    override fun load(): Loaded {
        val found = ConcurrentHashMap<String, Uri>()
        val files = LinkedHashMap<String, String>()
        val folders = LinkedHashSet<String>()
        val images = LinkedHashMap<String, Stamp>()
        var trash = false
        fun walk(docId: String, rel: String) {
            for (k in kids(docId).sortedBy { it.name }) {
                if (rel.isEmpty() && k.isDir && k.name == ".trash") trash = true
                if (skip(k.name)) continue
                val r = Md.join(rel, k.name)
                if (k.isDir) {
                    folders.add(r)
                    found[r] = k.uri
                    walk(k.id, r)
                } else if (Md.isNote(k.name)) {
                    found[r] = k.uri
                    files[r] = decode(r, read(k.uri, r).toString(Charsets.UTF_8))
                } else if (Md.isImage(k.name)) {
                    found[r] = k.uri
                    images[r] = Stamp(k.size, k.time)
                }
            }
        }
        walk(rootId, "")
        docs = found
        return Loaded(files, folders, images, trash)
    }

    override fun readBytes(path: String): ByteArray = read(docs[path] ?: throw FileNotFoundException("No file at $path"), path)

    /** The bytes of a document. No stream is an error: an empty note would look like a deleted text. */
    private fun read(uri: Uri, path: String): ByteArray =
        cr.openInputStream(uri)?.use { it.readBytes() } ?: throw IOException("Quire cannot read $path.")

    // Other providers have rules of their own, which Quire learns from the answer.
    override fun nameFor(name: String): String = if (tree.authority == PHONE) Paths.onPhone(name) else name

    private fun displayName(uri: Uri): String? =
        cr.query(uri, arrayOf(Document.COLUMN_DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }

    private fun exists(uri: Uri): Boolean = try {
        displayName(uri) != null
    } catch (e: Exception) {
        false
    }

    /** The file or the folder [name] in [dir]. A phone does not tell "ideas" from "Ideas", so the exact name only comes first. */
    private fun child(dir: Uri, name: String): Kid? {
        val same = kids(dir).filter { it.name.equals(name, ignoreCase = true) }
        return same.find { it.name == name } ?: same.firstOrNull()
    }

    private fun create(dir: Uri, mime: String, name: String): Uri =
        DocumentsContract.createDocument(cr, dir, mime, name) ?: throw IOException("Quire cannot create $name.")

    private fun renamed(uri: Uri, name: String): Uri = DocumentsContract.renameDocument(cr, uri, name) ?: uri

    /** The folder [dir] with the path that it really has. It makes the folder when it is missing. */
    private fun folder(dir: String): Pair<String, Uri> {
        if (dir.isEmpty()) return "" to rootUri
        docs[dir]?.takeIf { exists(it) }?.let { return dir to it }
        val (parent, parentUri) = folder(Md.dir(dir))
        val name = dir.substringAfterLast('/')
        val there = child(parentUri, name)?.takeIf { it.isDir }
        val uri = there?.uri ?: create(parentUri, Document.MIME_TYPE_DIR, name)
        val real = Md.join(parent, there?.name ?: displayName(uri) ?: name)
        docs[real] = uri
        return real to uri
    }

    /** Makes a file with [bytes] in [dir]. The answer is the name that the storage gave it, and its address. */
    private fun newFile(dir: Uri, name: String, bytes: ByteArray): Pair<String, Uri> {
        var uri = create(dir, mimeOf(name), name)
        try {
            var got = displayName(uri) ?: name
            // A name with "_" for "?", or with a number, is right. Only another extension is not.
            if (!got.substringAfterLast('.').equals(name.substringAfterLast('.'), ignoreCase = true)) {
                uri = renamed(uri, name)
                got = displayName(uri) ?: name
            }
            fill(uri, bytes, name)
            return got to uri
        } catch (e: Exception) {
            // The file has no text or half of it, so it must not stay beside the notes.
            runCatching { DocumentsContract.deleteDocument(cr, uri) }
            throw e
        }
    }

    override fun write(path: String, content: String): String {
        val real = put(path, encode(path, content).toByteArray(Charsets.UTF_8))
        if (real != path) moveFlags(path, real)
        return real
    }

    override fun writeBytes(path: String, bytes: ByteArray): String = put(path, bytes)

    private fun put(path: String, bytes: ByteArray): String {
        docs[path]?.let { known ->
            try {
                fill(known, bytes, path)
                return path
            } catch (e: Exception) {
                // Another app deleted the file, so the text goes to a new one. All else is a failed save.
                if (exists(known)) throw e
            }
        }
        val (dir, dirUri) = folder(Md.dir(path))
        val (name, uri) = newFile(dirUri, path.substringAfterLast('/'), bytes)
        val real = Md.join(dir, name)
        docs.remove(path)
        docs[real] = uri
        return real
    }

    private fun fill(uri: Uri, bytes: ByteArray, path: String) {
        val cut = try {
            cr.openOutputStream(uri, "wt")
        } catch (e: Exception) {
            null
        }
        val out = cut ?: cr.openOutputStream(uri, "w") ?: throw IOException("Quire cannot write $path.")
        out.use {
            it.write(bytes)
            // Without the "t", the end of a longer old text can stay in the file.
            if (cut == null && it is FileOutputStream) runCatching { it.channel.truncate(bytes.size.toLong()) }
        }
    }

    override fun rename(from: String, to: String): String {
        val uri = docs[from] ?: throw IOException("Quire cannot find $from")
        val old = from.substringAfterLast('/')
        val name = nameFor(to.substringAfterLast('/'))
        if (name == old) return from
        // On a phone the note "ideas" has the name "Ideas" too, so it goes there over a third name.
        val step = if (name.equals(old, ignoreCase = true)) renamed(uri, "${Md.stripExt(name)} -.md") else uri
        val now = try {
            renamed(step, name)
        } catch (e: Exception) {
            if (step != uri) docs[from] = renamed(step, old)
            throw e
        }
        val real = Md.join(Md.dir(from), displayName(now) ?: name)
        docs.remove(from)
        docs[real] = now
        moveFlags(from, real)
        return real
    }

    /** Copies the file into `.trash` inside the folder, then removes it, so it can come back. The name keeps its extension. */
    override fun delete(path: String) {
        val uri = docs[path] ?: return
        val bytes = read(uri, path)
        val (_, trash) = folder(".trash")
        val taken = kids(trash).map { it.name }
        newFile(trash, Md.trashFileName(path) { Paths.taken(it, taken) }, bytes)
        docs.remove(path)
        DocumentsContract.deleteDocument(cr, uri)
    }

    /** A known type for the extension keeps providers from adding a second extension. */
    private fun mimeOf(name: String): String =
        MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase()) ?: "application/octet-stream"

    override fun mkdirs(dir: String): String = folder(dir).first

    /**
     * Moves the document with the provider's own move when it has one. Otherwise Quire copies
     * the bytes into a new document and deletes the old one.
     */
    override fun move(from: String, to: String): String {
        val uri = docs[from] ?: throw IOException("Quire cannot find $from")
        val name = to.substringAfterLast('/')
        val (_, srcParent) = folder(Md.dir(from))
        val (dir, dstParent) = folder(Md.dir(to))
        if (child(dstParent, name) != null) throw IOException("$name is already in ${dir.ifEmpty { "the folder root" }}.")
        val moved: Uri? = try {
            DocumentsContract.moveDocument(cr, uri, srcParent, dstParent)
        } catch (e: Exception) {
            null
        }
        val (got, now) = if (moved != null) {
            (displayName(moved) ?: name) to moved
        } else {
            newFile(dstParent, name, read(uri, from)).also { DocumentsContract.deleteDocument(cr, uri) }
        }
        val real = Md.join(dir, got)
        docs.remove(from)
        docs[real] = now
        moveFlags(from, real)
        return real
    }

    override fun deleteDir(dir: String) {
        if (dir.isEmpty()) return
        val uri = docs[dir] ?: return
        val (_, trash) = folder(".trash")
        val taken = kids(trash).map { it.name }
        val name = Md.trashDirName(dir) { Paths.taken(it, taken) }
        val (_, parent) = folder(Md.dir(dir))
        val moved: Uri? = try {
            DocumentsContract.moveDocument(cr, uri, parent, trash)
        } catch (e: Exception) {
            null
        }
        if (moved != null) {
            if (displayName(moved) != name) renamed(moved, name)
        } else {
            // The provider has no move, so Quire copies the folder and then deletes it.
            copyTree(uri, create(trash, Document.MIME_TYPE_DIR, name))
            DocumentsContract.deleteDocument(cr, uri)
        }
        docs.keys.removeAll { it == dir || Md.inDir(it, dir) }
        forgetDir(dir)
    }

    private fun copyTree(src: Uri, dst: Uri) {
        for (k in kids(src)) {
            if (k.isDir) {
                copyTree(k.uri, create(dst, Document.MIME_TYPE_DIR, k.name))
            } else {
                (cr.openInputStream(k.uri) ?: throw IOException("Quire cannot read ${k.name}.")).use { input ->
                    val made = create(dst, k.mime.ifEmpty { "application/octet-stream" }, k.name)
                    (cr.openOutputStream(made, "w") ?: throw IOException("Quire cannot write ${k.name}.")).use { input.copyTo(it) }
                }
            }
        }
    }

    companion object {
        /** The provider for the storage of the phone. */
        private const val PHONE = "com.android.externalstorage.documents"

        /** A readable location for a picked folder, for example /sdcard/Documents/Notes. */
        fun describe(ctx: Context, tree: Uri): String {
            val id = try {
                DocumentsContract.getTreeDocumentId(tree)
            } catch (e: Exception) {
                return tree.toString()
            }
            if (tree.authority == PHONE) {
                val vol = id.substringBefore(':')
                val rest = id.substringAfter(':', "")
                return if (vol == "primary") "/sdcard/$rest".trimEnd('/') else "/storage/$vol/$rest".trimEnd('/')
            }
            val label = try {
                ctx.packageManager.resolveContentProvider(tree.authority ?: "", 0)?.loadLabel(ctx.packageManager)?.toString()
            } catch (e: Exception) {
                null
            }
            val name = DocumentFile.fromTreeUri(ctx, tree)?.name ?: id
            return if (label != null) "$label/$name" else name
        }
    }
}
