package android.webkit

/** The file types of a phone, for the files that the tests use. */
@Suppress("unused")
class MimeTypeMap private constructor() {
    fun getMimeTypeFromExtension(ext: String): String? = types[ext]

    companion object {
        private val types = mapOf("md" to "text/markdown", "png" to "image/png", "jpg" to "image/jpeg", "txt" to "text/plain")
        private val one = MimeTypeMap()

        @JvmStatic
        fun getSingleton() = one
    }
}
