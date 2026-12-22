package android.os

import app.quire.notes.state.MainQueue

/** The clock of the phone in the tests. It moves with [MainQueue.pass]. */
@Suppress("unused")
object SystemClock {
    @JvmStatic
    fun elapsedRealtime(): Long = MainQueue.now
}
