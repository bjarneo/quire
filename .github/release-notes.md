Quire 0.5.10 has a new look on the desktop, keeps your words when a save fails, and makes sync safer.

## Download

| Platform | File | How to start it |
| --- | --- | --- |
| Linux, x86-64 | `quire-0.5.10-linux-x86_64.tar.gz` | Unpack it and run `./install.sh`. Then open Quire from the app launcher, or run `quire`. |
| macOS, Apple silicon | `quire-0.5.10-macos-arm64.zip` | Unzip it and move `Quire.app` to Applications. Open it. The app is not notarized, so macOS blocks the first start. Go to **System Settings > Privacy & Security** and select **Open Anyway**. |
| Windows, x86-64 | `quire-0.5.10-windows-x86_64.zip` | Unzip it and run `quire.exe`. The app is not signed, so Windows SmartScreen can warn you. Choose **More info**, then **Run anyway**. |
| Android 8.0 and later | `quire-0.5.10-android.apk` | Open the file on your phone and allow the install. |

The Linux build needs Wayland or X11 with Vulkan. The macOS and Windows builds come from CI and are not tested on those systems yet. If they do not start, open an issue.

With 0.5.4 or later, select **Update** at the top right to install this version.

## New desktop look

The desktop app has a new interface with fewer parts. Each function is still there, and the shortcuts are the same. Your notes, settings and sync do not change.

- **One surface.** The window has one colour, without lines between its parts. The names of the open notes stand over the text.
- **One line under the note.** It has the format buttons and the number of words. It replaces the floating toolbar and the status bar.
- **One menu for a note.** To open it, select `⋯` at the top right, or right-click a tab or a note in the tree.
- **Search in the sidebar.** The search takes the place of the file tree. While the field is empty, the sidebar lists your tags.
- **Settings.** Each setting is one line, with its name at the left and its control at the right.
- **Small windows.** In a window narrower than 800 points, the sidebar opens over the note.

| To do this | Do this now |
| --- | --- |
| Pin, lock, rename or delete the open note | Select `⋯` at the top right. |
| Add strikethrough, a numbered list, a quote, code or a note link | Select `⋯` next to the format buttons. |
| Make a folder, switch to another folder or open the settings | Select the folder name at the top left. |
| See the tags | Select the search button, or press `Ctrl+Shift+F`. |
| See the headings and the notes that link to the open note | Select `⋯` at the top right, then **Show outline**. |
| See the line, the column, the reading time and the last sync | Point at the number of words under the note. |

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

## Easier to read

- Small text has more contrast in every theme, on the desktop and on Android.
- Code blocks have round corners.
- On the desktop, the note and the lists have a thin scroll bar.
- On Android, the menus, the dialogs, the toolbar and the notices share one style. The layout is the same as before.

## Notes

- `quire mcp` now returns an error while **MCP server** is off in the settings. If an AI app starts `quire mcp`, turn the server on.
- On Linux, **Update** replaces only the program. To get the new entry for the app launcher too, unpack the archive and run `./install.sh`.
