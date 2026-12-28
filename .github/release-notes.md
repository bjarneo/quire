Quire 0.5.11 brings the new look of the desktop app to Android.

## Download

| Platform | File | How to start it |
| --- | --- | --- |
| Linux, x86-64 | `quire-0.5.11-linux-x86_64.tar.gz` | Unpack it and run `./install.sh`. Then open Quire from the app launcher, or run `quire`. |
| macOS, Apple silicon | `quire-0.5.11-macos-arm64.zip` | Unzip it and move `Quire.app` to Applications. Open it. The app is not notarized, so macOS blocks the first start. Go to **System Settings > Privacy & Security** and select **Open Anyway**. |
| Windows, x86-64 | `quire-0.5.11-windows-x86_64.zip` | Unzip it and run `quire.exe`. The app is not signed, so Windows SmartScreen can warn you. Choose **More info**, then **Run anyway**. |
| Android 8.0 and later | `quire-0.5.11-android.apk` | Open the file on your phone and allow the install. |

The Linux build needs Wayland or X11 with Vulkan. The macOS and Windows builds come from CI and are not tested on those systems yet. If they do not start, open an issue.

With 0.5.4 or later, select **Update** at the top right to install this version. The desktop app is the same as in 0.5.10.

## New look on Android

The Android app has a new interface with fewer parts. Each function is still there. Your notes, settings and sync do not change.

- **One surface.** The note has the whole screen, without lines between its parts. The names of the open notes stand in one line at the top.
- **One menu for a note.** Select `⋯` at the top right. The menu also shows the number of words, the time to read the note, and the last sync.
- **A calm drawer.** It has the folder name, the search button and the file tree. The search takes the place of the tree. While the field is empty, the drawer lists your tags.
- **Format buttons that fit.** Each button is wide enough for a finger, and the buttons do not scroll. `⋯` at the end has the other formats.
- **Settings on one page.** Each setting is one line, with its name at the left and its control at the right.

| To do this | Do this now |
| --- | --- |
| Rename the open note | Tap its name. |
| Close a note | Select `⋯` at the top right, or long-press the name of the note. Then select **Close**. |
| Pin, lock, move, share or delete the open note | Select `⋯` at the top right. |
| See the headings and the notes that link to the open note | Select `⋯` at the top right, then **Show outline**. |
| Make a folder, switch to another folder, see all commands or open the settings | Open the drawer and select the folder name. |
| See the tags | Open the drawer and select the search button. |
| Open the link under the caret | Select **Open** at the bottom right, or tap the link again. |

## Better on Android

- **Write at once.** After you give a new note its name, the caret goes on to the text. The keyboard stays open.
- **Landscape.** The text gets all the room that the keyboard leaves. Before, the bars covered it.
- **Large text.** The menus and the settings fit on a narrow phone with large text.
- **Sync errors.** A red dot on `⋯` tells you that the last sync failed. Select **Sync failed** in the menu to see the reason.
- **Pins.** A note that you pin shows at the top of the drawer at once.
