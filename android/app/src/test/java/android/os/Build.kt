package android.os

/** The phone of the tests. The android.jar of the unit tests has no values here. */
@Suppress("unused", "ClassName")
class Build {
    companion object {
        @JvmField
        val MODEL: String = "Test phone"
    }

    class VERSION {
        companion object {
            @JvmField
            val SDK_INT: Int = 36
        }
    }
}
