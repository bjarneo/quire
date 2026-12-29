Quire 0.5.12 keeps your place in focus mode on the desktop.

## Download

| Platform | File | How to start it |
| --- | --- | --- |
| Linux, x86-64 | `quire-0.5.12-linux-x86_64.tar.gz` | Unpack it and run `./install.sh`. Then open Quire from the app launcher, or run `quire`. |
| macOS, Apple silicon | `quire-0.5.12-macos-arm64.zip` | Unzip it and move `Quire.app` to Applications. Open it. The app is not notarized, so macOS blocks the first start. Go to **System Settings > Privacy & Security** and select **Open Anyway**. |
| Windows, x86-64 | `quire-0.5.12-windows-x86_64.zip` | Unzip it and run `quire.exe`. The app is not signed, so Windows SmartScreen can warn you. Choose **More info**, then **Run anyway**. |
| Android 8.0 and later | `quire-0.5.12-android.apk` | Open the file on your phone and allow the install. |

The Linux build needs Wayland or X11 with Vulkan. The macOS and Windows builds come from CI and are not tested on those systems yet. If they do not start, open an issue.

With 0.5.4 or later, select **Update** at the top right to install this version. The Android app is the same as in 0.5.11.

If you come from 0.5.9 or earlier, the app also has a new look. The notes of [0.5.10](https://github.com/bjarneo/quire/releases/tag/v0.5.10) and [0.5.11](https://github.com/bjarneo/quire/releases/tag/v0.5.11) tell where to find each function.

## Fixed on the desktop

- **Focus mode keeps your place.** In 0.5.10 and 0.5.11, a long note jumped to its top when focus mode started or ended. Now the line with the caret stays on screen.
- **The caret stays clear of the hint.** In focus mode, the line that you type no longer goes under the words at the bottom of the window.
- **Text shows at once.** When you opened another note or pressed `Enter`, lines slid over each other for a moment. Now each line is in its place at once.
