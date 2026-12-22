Quire 0.5.10 keeps your words when a save fails, makes sync safer, and has a calmer look.

## Download

| Platform | File | How to start it |
| --- | --- | --- |
| Linux, x86-64 | `quire-0.5.10-linux-x86_64.tar.gz` | Unpack it and run `./install.sh`. Then open Quire from the app launcher, or run `quire`. |
| macOS, Apple silicon | `quire-0.5.10-macos-arm64.zip` | Unzip it and move `Quire.app` to Applications. Open it. The app is not notarized, so macOS blocks the first start. Go to **System Settings > Privacy & Security** and select **Open Anyway**. |
| Windows, x86-64 | `quire-0.5.10-windows-x86_64.zip` | Unzip it and run `quire.exe`. The app is not signed, so Windows SmartScreen can warn you. Choose **More info**, then **Run anyway**. |
| Android 8.0 and later | `quire-0.5.10-android.apk` | Open the file on your phone and allow the install. |

The Linux build needs Wayland or X11 with Vulkan. The macOS and Windows builds come from CI and are not tested on those systems yet. If they do not start, open an issue.

With 0.5.4 or later, select **Update** at the top right to install this version.

## Fixed

- **A failed save keeps your text.** The disk can be full, or the folder can be away. Quire keeps the text and tries the save again. The desktop app tries every 5 seconds and when you quit.
- **Two apps, one note.** On the desktop, another app can change a note while it has unsaved text in Quire. Quire then keeps both texts and names both files.
- **Sync deletes nothing by mistake.** A file that Quire cannot read is not a deleted file. An empty folder, such as a drive or a card that is away, deletes nothing from your storage.
- **A rename changes the right links.** It changes only the links that open that note. That includes links with a folder and links in a table. A note that moves to another folder keeps its images.
- **An unlocked note locks again** when you open another folder.
- **Restore keeps your own notes.** It puts the sample notes back. A sample note that you changed goes to `.trash`.
- **Format buttons work both ways.** Press a button or its shortcut again to take the marks away. Tags can have all letters, such as `#språk`.
- **Desktop.** Tab moves the selected lines. Before, it deleted them. A bold mark after a letter such as "æ" or "å" no longer closes the app.
- **Android.** The drawer stays above the keyboard. Settings and the quick switcher take each touch. A search no longer stops the app at a letter such as "İ". Quire looks for a new version by itself.
- **MCP server.** Locked notes, hidden folders and linked folders stay away from AI apps. Changes that come at the same time are all kept.
- **Speed.** Quire does less work for each key press in a long note, and for the preview, the tags and the search.

## New look

- Menus, dialogs, the palette, the toolbar and the notices share one style.
- Small text is easier to read in every theme.
- On the desktop, the note and the lists have a thin scroll bar, and the text fades out before it reaches the toolbar.
- Code blocks have round corners.

## Notes

- `quire mcp` now returns an error while **MCP server** is off in the settings. If an AI app starts `quire mcp`, turn the server on.
- On Linux, **Update** replaces only the program. To get the new entry for the app launcher too, unpack the archive and run `./install.sh`.
