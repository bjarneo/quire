package kotlinx.coroutines.test.internal

import app.quire.notes.state.MainQueue
import kotlinx.coroutines.InternalCoroutinesApi
import kotlinx.coroutines.MainCoroutineDispatcher
import kotlinx.coroutines.internal.MainDispatcherFactory

/**
 * Gives the tests a main thread. On a class path with Android on it, kotlinx.coroutines asks a
 * class with this name for the main dispatcher, so the tests need no other library for it.
 */
@OptIn(InternalCoroutinesApi::class)
@Suppress("unused")
class TestMainDispatcherFactory : MainDispatcherFactory {
    override val loadPriority: Int get() = Int.MAX_VALUE
    override fun createDispatcher(allFactories: List<MainDispatcherFactory>): MainCoroutineDispatcher = MainQueue
}
