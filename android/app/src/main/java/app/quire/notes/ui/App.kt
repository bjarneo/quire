package app.quire.notes.ui

import android.app.Activity
import android.graphics.Color as AColor
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.LocalActivity
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.ui.Alignment
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import app.quire.notes.core.Themes
import app.quire.notes.state.QuireViewModel
import app.quire.notes.state.Screen

@Composable
fun QuireApp(vm: QuireViewModel) {
    val sysDark = isSystemInDarkTheme()
    LaunchedEffect(sysDark) { vm.systemDark = sysDark }
    val dark = vm.settings.theme == "dark" || (vm.settings.theme == "system" && sysDark)
    // The theme of the current mode, with the accent from the settings.
    val themeId = vm.themeId(dark)
    val accent = vm.settings.accent
    val c = remember(themeId, dark, accent) { QColors.of(Themes.themed(themeId, dark, accent)) }
    val activity = LocalActivity.current
    LaunchedEffect(dark, activity) { activity?.let { setBars(it, dark) } }
    val scheme = if (dark) {
        darkColorScheme(primary = c.acc, background = c.bg, surface = c.bg, onSurface = c.ink, onBackground = c.ink, surfaceContainerLow = c.raised)
    } else {
        lightColorScheme(primary = c.acc, background = c.bg, surface = c.bg, onSurface = c.ink, onBackground = c.ink, surfaceContainerLow = c.raised)
    }
    CompositionLocalProvider(
        LocalQ provides c,
        LocalTextSelectionColors provides TextSelectionColors(handleColor = c.acc, backgroundColor = c.sel),
    ) {
        MaterialTheme(colorScheme = scheme) {
            CompositionLocalProvider(LocalTextSelectionColors provides TextSelectionColors(handleColor = c.acc, backgroundColor = c.sel)) {
                Box(Modifier.fillMaxSize().background(c.bg)) {
                    when (vm.screen) {
                        Screen.Loading -> Unit
                        Screen.Welcome -> WelcomeScreen(vm)
                        Screen.Vault -> VaultScreen(vm)
                    }
                    if (vm.screen == Screen.Vault && vm.settingsOpen) Layer("Settings") { SettingsScreen(vm) }
                    val pal = vm.palette
                    if (vm.screen == Screen.Vault && pal != null) {
                        Layer(if (pal.mode == "commands") "Run a command" else "Open a note") { PaletteScreen(vm) }
                    }
                    vm.notice?.let { Toast(it) }
                }
            }
        }
    }
}

/** A layer over the whole screen. The touches and TalkBack stay in it, and do not reach the screen under it. */
@Composable
private fun Layer(title: String, content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize().semantics { paneTitle = title }.pointerInput(Unit) {}) { content() }
}

/** Transparent system bars with icons that match the Quire theme, not the system theme. */
private fun setBars(activity: Activity, dark: Boolean) {
    val a = activity as? ComponentActivity ?: return
    val style = if (dark) SystemBarStyle.dark(AColor.TRANSPARENT) else SystemBarStyle.light(AColor.TRANSPARENT, AColor.TRANSPARENT)
    a.enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
}

/** A short message near the bottom, above the drawer and the keyboard. It does not take touches. */
@Composable
private fun Toast(msg: String) {
    val c = LocalQ.current
    Box(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .padding(start = 24.dp, end = 24.dp, bottom = 64.dp),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Box(
            Modifier
                .widthIn(max = 420.dp)
                .floating(ROUND, 12.dp)
                .semantics { liveRegion = LiveRegionMode.Polite }
                .padding(horizontal = 16.dp, vertical = 12.dp)
        ) { Txt(msg, BODY, c.ink, lineHeight = 21.sp) }
    }
}
