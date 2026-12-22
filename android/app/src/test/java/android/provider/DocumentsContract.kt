package android.provider

import android.content.ContentResolver
import android.content.Context
import android.net.Uri

/** Builds and reads the addresses of documents as Android does, and sends the changes to the phone of the test. */
@Suppress("unused", "UNUSED_PARAMETER")
object DocumentsContract {
    private fun uri(tree: Uri, vararg more: String) =
        Uri.parse("content://${tree.getAuthority()}/tree/${Uri.encode(getTreeDocumentId(tree))}" + more.joinToString("") { "/" + Uri.encode(it) })

    @JvmStatic
    fun getTreeDocumentId(uri: Uri): String = uri.getPathSegments().let { p ->
        if (p.size >= 2 && p[0] == "tree") p[1] else throw IllegalArgumentException("Invalid URI: $uri")
    }

    @JvmStatic
    fun getDocumentId(uri: Uri): String = uri.getPathSegments().let { p ->
        if (p.size >= 4 && p[2] == "document") p[3] else throw IllegalArgumentException("Invalid URI: $uri")
    }

    @JvmStatic
    fun isDocumentUri(ctx: Context, uri: Uri?): Boolean = uri != null && uri.getPathSegments().getOrNull(2) == "document"

    @JvmStatic
    fun buildDocumentUriUsingTree(tree: Uri, id: String): Uri = uri(tree, "document", id)

    @JvmStatic
    fun buildChildDocumentsUriUsingTree(tree: Uri, id: String): Uri = uri(tree, "document", id, "children")

    @JvmStatic
    fun createDocument(cr: ContentResolver, parent: Uri, mime: String, name: String): Uri? =
        buildDocumentUriUsingTree(parent, cr.phone.create(getDocumentId(parent), mime, name))

    @JvmStatic
    fun renameDocument(cr: ContentResolver, uri: Uri, name: String): Uri? =
        buildDocumentUriUsingTree(uri, cr.phone.rename(getDocumentId(uri), name))

    @JvmStatic
    fun moveDocument(cr: ContentResolver, uri: Uri, from: Uri, to: Uri): Uri? =
        buildDocumentUriUsingTree(uri, cr.phone.move(getDocumentId(uri), getDocumentId(to)))

    @JvmStatic
    fun deleteDocument(cr: ContentResolver, uri: Uri): Boolean = cr.phone.delete(getDocumentId(uri))
}
