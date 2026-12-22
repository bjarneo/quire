package app.quire.notes.state

import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.Delay
import kotlinx.coroutines.DisposableHandle
import kotlinx.coroutines.InternalCoroutinesApi
import kotlinx.coroutines.MainCoroutineDispatcher
import kotlinx.coroutines.Runnable
import java.util.PriorityQueue
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.resume

/**
 * The main thread of the tests: a queue that a test runs by hand, on its own thread. Its clock
 * moves only in [pass], so a delay of 500 ms takes no time and always ends in the same order.
 */
@OptIn(InternalCoroutinesApi::class)
object MainQueue : MainCoroutineDispatcher(), Delay {
    private class Task(val at: Long, val n: Long, val block: Runnable)

    private val tasks = PriorityQueue<Task>(compareBy<Task> { it.at }.thenBy { it.n })
    var now = 0L; private set
    private var count = 0L
    private var thread: Thread = Thread.currentThread()

    /** Forgets the work of the test before, and makes the caller the main thread. */
    @Synchronized
    fun reset() {
        tasks.clear()
        now = 0
        thread = Thread.currentThread()
    }

    /** True when work from another thread waits for the main thread. */
    @Synchronized
    fun due(): Boolean = tasks.peek()?.let { it.at <= now } == true

    /** Runs the first piece of work that is due now. False when nothing is. */
    fun step(): Boolean {
        val t = synchronized(this) { if (due()) tasks.poll() else null } ?: return false
        t.block.run()
        return true
    }

    /** Runs all that is due now. False when nothing was. */
    fun run(): Boolean {
        var ran = false
        while (step()) ran = true
        return ran
    }

    /** Moves the clock on by [ms] and runs what comes due, in the order of time. */
    fun pass(ms: Long, idle: () -> Unit) {
        val end = now + ms
        while (true) {
            idle()
            val next = synchronized(this) { tasks.peek()?.at }
            if (next == null || next > end) break
            now = maxOf(now, next)
        }
        now = end
        idle()
    }

    @Synchronized
    private fun post(ms: Long, block: Runnable): DisposableHandle {
        val t = Task(now + ms, count++, block)
        tasks.add(t)
        return DisposableHandle { synchronized(this) { tasks.remove(t) } }
    }

    override fun dispatch(context: CoroutineContext, block: Runnable) {
        post(0, block)
    }

    override fun scheduleResumeAfterDelay(timeMillis: Long, continuation: CancellableContinuation<Unit>) {
        val h = post(timeMillis) { continuation.resume(Unit) }
        continuation.invokeOnCancellation { h.dispose() }
    }

    override fun invokeOnTimeout(timeMillis: Long, block: Runnable, context: CoroutineContext): DisposableHandle = post(timeMillis, block)

    /** As on a phone, work on the main thread that asks for the main thread runs at once. */
    override val immediate: MainCoroutineDispatcher get() = Now

    private object Now : MainCoroutineDispatcher(), Delay by MainQueue {
        override val immediate: MainCoroutineDispatcher get() = this
        override fun isDispatchNeeded(context: CoroutineContext) = Thread.currentThread() !== thread
        override fun dispatch(context: CoroutineContext, block: Runnable) = MainQueue.dispatch(context, block)
    }
}
