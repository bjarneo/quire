package org.json

import app.quire.notes.core.sync.Json

/*
 * The part of org.json that Quire uses. The android.jar of the unit tests has only empty shells
 * of these classes. They convert values the way Android does: getString makes text of a number,
 * and getJSONObject fails on any other type.
 */

class JSONException(message: String) : Exception(message)

private fun wrap(v: Any?): Any? = when (v) {
    null -> JSONObject.NULL
    is Map<*, *> -> JSONObject().also { o -> v.forEach { (k, x) -> o.map[k as String] = wrap(x)!! } }
    is List<*> -> JSONArray().also { a -> v.forEach { a.list.add(wrap(it)) } }
    is Long -> if (v in Int.MIN_VALUE..Int.MAX_VALUE) v.toInt() else v
    else -> v
}

private fun unwrap(v: Any?): Any? = when (v) {
    JSONObject.NULL -> null
    is JSONObject -> v.map.mapValues { unwrap(it.value) }
    is JSONArray -> v.list.map { unwrap(it) }
    else -> v
}

private fun parse(s: String): Any? = try {
    wrap(Json.parse(s))
} catch (e: IllegalArgumentException) {
    throw JSONException(e.message ?: "")
}

class JSONObject() {
    internal val map = LinkedHashMap<String, Any>()

    constructor(json: String) : this() {
        map.putAll((parse(json) as? JSONObject ?: throw JSONException("Not an object")).map)
    }

    fun put(name: String, value: Boolean): JSONObject = apply { map[name] = value }
    fun put(name: String, value: Int): JSONObject = apply { map[name] = value }
    fun put(name: String, value: Long): JSONObject = apply { map[name] = value }

    /** A null takes the name away, as on Android. */
    fun put(name: String, value: Any?): JSONObject = apply { if (value == null) map.remove(name) else map[name] = value }

    fun keys(): Iterator<String> = map.keys.iterator()
    fun isNull(name: String): Boolean = map[name].let { it == null || it === NULL }
    fun getJSONObject(name: String): JSONObject = map[name] as? JSONObject ?: throw JSONException("$name is not an object")
    fun getString(name: String): String = map[name]?.toString() ?: throw JSONException("No value for $name")
    fun optJSONObject(name: String): JSONObject? = map[name] as? JSONObject
    fun optJSONArray(name: String): JSONArray? = map[name] as? JSONArray
    fun optString(name: String): String = optString(name, "")
    fun optString(name: String, fallback: String): String = map[name]?.toString() ?: fallback
    fun optInt(name: String): Int = optInt(name, 0)
    fun optInt(name: String, fallback: Int): Int = when (val v = map[name]) {
        is Number -> v.toInt()
        is String -> v.toDoubleOrNull()?.toInt() ?: fallback
        else -> fallback
    }
    fun optLong(name: String, fallback: Long): Long = when (val v = map[name]) {
        is Number -> v.toLong()
        is String -> v.toDoubleOrNull()?.toLong() ?: fallback
        else -> fallback
    }
    fun optBoolean(name: String, fallback: Boolean): Boolean = when (val v = map[name]) {
        is Boolean -> v
        is String -> v.lowercase().toBooleanStrictOrNull() ?: fallback
        else -> fallback
    }

    override fun toString(): String = Json.write(unwrap(this))

    companion object {
        @JvmField
        val NULL: Any = object : Any() {
            override fun toString() = "null"
        }
    }
}

class JSONArray() {
    internal val list = ArrayList<Any?>()

    constructor(json: String) : this() {
        list.addAll((parse(json) as? JSONArray ?: throw JSONException("Not an array")).list)
    }

    fun put(value: Any?): JSONArray = apply { list.add(value) }
    fun length(): Int = list.size
    fun getString(i: Int): String = list.getOrNull(i)?.toString() ?: throw JSONException("No value at $i")
    fun optJSONObject(i: Int): JSONObject? = list.getOrNull(i) as? JSONObject
    fun getJSONObject(i: Int): JSONObject = list.getOrNull(i) as? JSONObject ?: throw JSONException("Value at $i is not an object")
    override fun toString(): String = Json.write(unwrap(this))
}
