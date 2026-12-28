package app.quire.notes.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.quire.notes.state.QuireViewModel

private fun password(action: ImeAction) = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Password, imeAction = action)

/** In place of the text of a locked note: the password field and the Unlock button. */
@Composable
fun LockPanel(vm: QuireViewModel) {
    val c = LocalQ.current
    var pass by remember(vm.active) { mutableStateOf("") }
    val err = vm.unlockError
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = TOP_PAD)) {
        Txt("This note is locked.", BODY, c.ink, weight = FontWeight.W500, lineHeight = 22.sp)
        Row(Modifier.padding(top = 16.dp).widthIn(max = 400.dp).fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Field(
                pass, "Password", "Password", Modifier.weight(1f), bad = err != null, secret = true,
                keyboard = password(ImeAction.Done), actions = KeyboardActions(onDone = { vm.unlock(pass) }),
            ) { pass = it }
            PrimaryButton(if (vm.lockBusy) "Unlocking…" else "Unlock") { vm.unlock(pass) }
        }
        if (err != null) Txt(err, BODY, c.err, Modifier.padding(top = 12.dp), lineHeight = 22.sp)
    }
}

/** The dialog that locks the active note with a new password. */
@Composable
fun LockDialog(vm: QuireViewModel) {
    val c = LocalQ.current
    var pass by rememberSaveable { mutableStateOf("") }
    var repeat by rememberSaveable { mutableStateOf("") }
    val err = vm.lockError
    val first = remember { FocusRequester() }
    BackHandler { vm.lockDialog = false }
    LaunchedEffect(Unit) {
        try {
            first.requestFocus()
        } catch (e: IllegalStateException) {
            // Not attached yet.
        }
    }
    Box(
        Modifier
            .fillMaxSize()
            .background(c.scrim)
            .clickable(interactionSource = null, indication = null) { vm.lockDialog = false }
            .imePadding()
            .padding(16.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            Modifier
                .widthIn(max = 400.dp)
                .fillMaxWidth()
                .floating(RoundedCornerShape(16.dp), 16.dp)
                .clickable(interactionSource = null, indication = null) {}
                .semantics { paneTitle = "Lock this note" }
                .verticalScroll(rememberScrollState())
                .padding(20.dp),
        ) {
            Txt("Lock this note", TITLE, c.ink, Modifier.semantics { heading() }, weight = FontWeight.W600)
            Txt(
                "Quire encrypts the note with this password. If you forget it, nobody can open the note.",
                BODY, c.hint, Modifier.padding(top = 8.dp, bottom = 20.dp), lineHeight = 22.sp,
            )
            Field(
                pass, "Password", "Password, at least 8 characters", Modifier.fillMaxWidth(), bad = err != null, secret = true,
                keyboard = password(ImeAction.Next), focus = first,
            ) { pass = it }
            Field(
                repeat, "The same password again", "The same password again", Modifier.padding(top = 8.dp).fillMaxWidth(), bad = err != null, secret = true,
                keyboard = password(ImeAction.Done), actions = KeyboardActions(onDone = { vm.lockNote(pass, repeat) }),
            ) { repeat = it }
            if (err != null) Txt(err, BODY, c.err, Modifier.padding(top = 12.dp), lineHeight = 22.sp)
            Row(Modifier.fillMaxWidth().padding(top = 20.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                QuietButton("Cancel") { vm.lockDialog = false }
                PrimaryButton(if (vm.lockBusy) "Locking…" else "Lock") { vm.lockNote(pass, repeat) }
            }
        }
    }
}
