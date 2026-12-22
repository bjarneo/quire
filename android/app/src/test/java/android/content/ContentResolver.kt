package android.content

import android.database.Cursor
import android.net.Uri
import app.quire.notes.data.Phone
import java.io.InputStream
import java.io.OutputStream

/** Sends the questions of the app to the files of a [Phone]. */
@Suppress("unused", "UNUSED_PARAMETER")
class ContentResolver(val phone: Phone) {
    fun query(uri: Uri, columns: Array<String>?, selection: String?, args: Array<String>?, order: String?): Cursor? = phone.query(uri, columns!!)
    fun openInputStream(uri: Uri): InputStream? = phone.read(uri)
    fun openOutputStream(uri: Uri, mode: String): OutputStream? = phone.write(uri, mode)
    fun getType(uri: Uri): String? = phone.type(uri)
    fun releasePersistableUriPermission(uri: Uri, flags: Int) = phone.release()
}
