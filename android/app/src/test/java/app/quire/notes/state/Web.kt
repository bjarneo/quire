package app.quire.notes.state

import java.io.ByteArrayInputStream
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLConnection
import java.net.URLStreamHandler
import java.net.UnknownHostException

/** Every https address of the tests, so no test reaches the network. It is offline until a test gives an [answer]. */
object Web : URLStreamHandler() {
    /** The addresses that the app asked for. */
    val asked: MutableList<String> = java.util.Collections.synchronizedList(ArrayList())

    /** What an address answers. Null is offline, where a phone finds no host. */
    @Volatile
    var answer: ((String) -> InputStream)? = null

    init {
        URL.setURLStreamHandlerFactory { if (it == "https") this else null }
    }

    fun reset() {
        asked.clear()
        answer = null
    }

    fun text(s: String): InputStream = ByteArrayInputStream(s.toByteArray())

    override fun openConnection(u: URL): URLConnection = object : HttpURLConnection(u) {
        private val body by lazy {
            asked.add(u.toString())
            (answer ?: throw UnknownHostException(u.host))(u.toString())
        }
        override fun connect() = Unit
        override fun disconnect() = Unit
        override fun usingProxy() = false
        override fun getResponseCode(): Int = body.let { 200 }
        override fun getInputStream(): InputStream = body
    }
}
