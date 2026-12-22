package android.net

import java.net.URLDecoder
import java.net.URLEncoder

/** The part of a Uri that the tests need. */
@Suppress("unused")
class Uri private constructor(private val text: String) {
    override fun toString() = text
    override fun equals(other: Any?) = other is Uri && other.text == text
    override fun hashCode() = text.hashCode()

    fun getAuthority(): String = text.substringAfter("://").substringBefore('/')
    fun getPathSegments(): List<String> = text.substringAfter("://").split('/').drop(1).map { decode(it) }
    fun getLastPathSegment(): String? = getPathSegments().lastOrNull()

    companion object {
        @JvmStatic
        fun parse(s: String) = Uri(s)

        @JvmStatic
        fun encode(s: String): String = URLEncoder.encode(s, "UTF-8").replace("+", "%20")

        @JvmStatic
        fun decode(s: String): String = URLDecoder.decode(s.replace("+", "%2B"), "UTF-8")
    }
}
