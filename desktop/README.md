# Quire for the desktop

Quire is a plain editor for folders of Markdown files. Each note is a `.md` file on your disk, so any other app can open it. This is the desktop app, built with [Rune](https://github.com/anomalyco/rune), a GPU-rendered Rust UI framework.

## Build and run

You need the Rust toolchain and a C compiler. `rust-toolchain.toml` pins the Rust version that Rune uses, and `rustup` installs it on the first build. On Linux, the build needs no development packages. Quire loads Vulkan and the Wayland or X11 libraries when it starts.

```sh
cargo run --release              # opens the last folder, or the sample notes on the first start
cargo run --release -- ~/notes   # opens a folder
cargo run --release -- note.md   # opens a note in its folder
```

To install Quire for your user, with a launcher entry and an icon, run:

```sh
./install.sh
```

The script puts the binary in `~/.local/bin/quire`, the icon in `~/.local/share/icons` and `quire.desktop` in `~/.local/share/applications`.

## What it does

### Writing

- Quire edits the `.md` files of a folder. It saves a note half a second after a change, also while you type, and on quit.
- `Ctrl+E` switches between source, with live Markdown highlighting, and a rendered preview. The preview keeps each line break as you typed it, in paragraphs, quotes and list items.
- In source mode, the format buttons stand on the line under the note. They are bold, italic, heading, bulleted list, task, link and image. The `⋯` button next to them opens a menu with strikethrough, numbered list, quote, code and note link. On macOS and Omarchy, a microphone button starts the dictation of the system. To hide the buttons, turn off **Format buttons under the note** in **Settings > Editor**.
- The line under the note shows the number of words. Point at the number to see the line, the column and the reading time.
- `Ctrl+B`, `Ctrl+I` and `Ctrl+K` make bold text, italic text and a link.
- Focus mode hides everything but the text. Use `Ctrl+.` or the focus button in the title bar.
- Quire turns formatted text that you paste into Markdown. A copy from a web page, a document or a mail app keeps its headings, bold, italic, links, lists, quotes, code blocks and tables. A copy with no formatting, such as one from a code editor, pastes as plain text. Every paste inside a code block is plain text.
- A web address that you paste over selected text makes a link: `[text](https://…)`.

### Locked notes

Quire can lock a note with its own password. Select **Lock with a password…** in the menu of the note, or **Lock note with a password…** in the command palette.

- Quire encrypts the note with AES-256-GCM and a key from the password. The file on disk, search, the link index and sync see only the encrypted text. [`../SYNC.md`](../SYNC.md) describes the format.
- To read the note, enter the password. Each save encrypts the note again.
- The note locks again when you close its tab or select **Lock now** in its menu.
- To save the note as plain text again, select **Remove password** in its menu or in the command palette.
- If you forget the password, nobody can open the note.

### Images

- The preview shows `![alt](path)` images relative to the note, `![[name.png]]` images from anywhere in the folder, and `https://` images. PNG, JPEG, GIF, WebP, BMP and SVG work.
- An image shows when its line holds only images. In the middle of a sentence, the preview shows the text of the image in its place.
- To add an image, drop it on a note, paste it, or pick it with the image button under the note or with `Ctrl+Shift+I`. Quire copies an image from outside the folder into `attachments/`. It saves a pasted screenshot as `attachments/Pasted image <date> <time>.png`.
- File drops work on Wayland too. Rune's winit gets no file drops from Wayland, so `vendor/winit` adds them. See `vendor/winit/src/platform_impl/linux/wayland/dnd.rs`.

### Links and search

- `[[Note name]]` links to a note. To follow a link, `Ctrl`-click it, or press `Ctrl+Enter` with the caret in it. A link to a missing note creates the note.
- When you rename a note, Quire rewrites the links to it in the other notes.
- `Ctrl+Shift+F` or the search button searches every note. While the search field is empty, the sidebar lists every `#tag`.
- The outline on the right shows the headings of the note and the notes that link to it. To open it, select **Show outline** in the menu of the note.
- `Ctrl+O` opens the quick switcher, which finds any note. `Ctrl+P` opens the command palette, which runs any command.
- **Open today's journal entry** in the command palette opens the note `Journal/<year>-<month>-<day>.md`. Quire makes the note if it is not there.

### Notes and folders

- To open the menu of the note on screen, select `⋯` at the top right. To open the menu of another note, right-click its tab or its row in the tree. The menus have **Rename**, **Pin** and **Delete note**.
- To rename a note, double-click its tab, or select **Rename** in its menu.
- To make a folder, select the folder name at the top left and then **New folder**. You can also use **New folder** in the command palette, or right-click a folder.
- To make a note inside a folder, use the `+` on the folder's row, right-click the folder, or type `Folder/Name` in the quick switcher. A path creates the folders it names.
- To move a note into a folder, drag it onto the folder. To move it to the root, drop it on the folder name or on empty space. Links that spell out the old folder follow the note.
- To delete a note or a folder, right-click it. It moves to `.trash` inside the notes folder, so you can get it back. A folder moves with every file in it. Quire asks first when the folder holds notes.
- To pin a note to the Pinned group at the top of the tree, select **Pin** in its menu. You can also drag it onto the group, or use **Pin note** in the command palette.
- A pinned note stays in its folder. When two pinned notes have the same name, the tree shows the folder name next to each one. Pins sync with the notes folder when sync is on. Without sync, Quire saves them in `state.json`.
- Quire shows the changes that other apps make to the folder while it is open.

### Look

- **Settings > Appearance** has 14 themes: 6 for light mode and 8 for dark mode. You pick one for each mode, and **Match system** switches between them.
- You can pick the accent colour from 9 swatches, or type a `#rrggbb` value. An accent that is too dark to read on a dark theme gets lighter for text.
- On Omarchy, both lists offer the current Omarchy theme, and Quire follows theme switches while it runs. If you pick no theme, **Match system** uses the Omarchy theme.

### Window

- In a window narrower than 800 points, the sidebar opens over the note. It closes when you open a note.
- On Linux, the title bar has no window buttons. The window manager closes and places the window. To quit, press `Ctrl+Q` or use **Quit** in the command palette.
- On Wayland, a touchpad swipe scrolls a note as far as Chromium scrolls a web page. Rune's winit applies the touchpad value 1:1, so `vendor/winit` multiplies it by 5.3.
- On macOS, the shortcuts use `⌘` in place of `Ctrl`.

### Files

On the first start, Quire writes a sample folder, Field Notes, to your documents folder, for example `~/Documents/Field Notes`. If that folder already exists, the sample goes to Quire's data folder instead. A folder that you create on the welcome screen also goes to the documents folder.

Settings and open tabs are in `state.json` in Quire's config folder, `~/.config/quire/` on Linux. They are never in a notes folder.

### Updates

- Quire asks GitHub for the latest release when it starts and every 6 hours. When a newer version is out, an **Update** button shows at the top right of the title bar.
- Select **Update**, and Quire downloads the release file for your system. It runs the new binary once to check it. Then it puts the new version in place of the old one and restarts.
  - On Linux, Quire replaces the `quire` binary.
  - On macOS, it replaces `Quire.app`.
  - On Windows, it replaces `quire.exe`.
- If Quire cannot write to its own folder, for example `/usr/bin`, **Update** opens the release page.
- To turn off the check, turn off **Check for updates** in **Settings > Files & links**. **Check now** on the same page asks at once. The request holds nothing from your notes or settings. Its user agent is `quire-updater`.
- To print the version, run `quire --version`.

## MCP server

Quire can serve a folder to AI apps that speak the Model Context Protocol, such as Claude Desktop or Cursor. Turn it on in **Settings > MCP**. The page also shows the client configuration to copy.

With the stdio transport, the AI app starts Quire's helper itself:

```json
{ "mcpServers": { "quire": { "command": "quire", "args": ["mcp", "--folder", "/path/to/notes"] } } }
```

With the HTTP transport, Quire serves `http://127.0.0.1:3917/mcp` while the app is open. Each request needs the access token from that page as a `Bearer` token in the `Authorization` header.

Access is read-only by default. You pick the tools that an app can use. Hidden folders stay out of listings and search.

To let an AI app create and change notes, select **Read & write** and turn off **Ask before changes**. While that option is on, the tools that write return an error, because this version cannot show the approval prompt yet. `rename_note` and `delete_note` are off until you turn them on.

## Sync

**Settings > Sync & backup** connects a notes folder to a bucket. **Test connection** reads the remote folder and reports what it holds. After it passes, **When to sync** sets when Quire syncs:

- **On save** syncs 1.5 seconds after a note is on disk.
- **Every 5 min** syncs every 5 minutes.
- **Manually** syncs only when you select **Sync now**.

With the first two, Quire also syncs when the folder opens and when you pin or unpin a note. The line under the note tells when a sync runs or fails. Select these words to open the sync settings. Point at the number of words to see the time of the last sync.

- Each notes folder has its own **Remote folder**. Without a value, it is `quire/<folder name>/`.
- Notes, folders and images up to 50 MB sync. A file that you delete on one device moves to `.trash` on the others.
- When the service is busy or the connection fails, Quire tries the request again up to 4 times. Transfers run 8 at a time.

Quire keeps a record of the last sync for each folder and bucket in `sync/` in its config folder. The record lets Quire tell an edit from a delete. See [`../SYNC.md`](../SYNC.md) for the format.

## Not in this version

- Text appears more slowly in long notes. A keystroke takes about 2.5 ms at 400 lines, 6 ms at 1,000 lines and 30 ms at 3,000 lines. The text field lays out the whole note on each edit.
- Quire saves the passphrase and the keys in `state.json`, which only your user can read. It does not use the system keychain.
- The settings on Linux have no **Spell check**. On macOS and Windows, Quire uses the spell checker of the system.
- The preview shows no AVIF images. You can still add one to a note, and it syncs.
- The macOS and Windows builds come from CI and are not tested on those systems yet.

## Develop

```sh
cargo test                                               # unit tests
cargo run -- --snap shot.png --size 1280x800 --scale 2   # render a frame headless
cargo run -- --snap shot.png --scene dark                # scenes: welcome, preview, dark, focus, settings
cargo run -- --script events.json --snap shot.png --at mark:end   # play input events, then render
```

- A headless run opens the folder in `QUIRE_FOLDER`. Set `HOME`, `XDG_CONFIG_HOME` and `XDG_DATA_HOME` to an empty folder, so the run does not touch your own settings.
- The sync tests run two devices against an S3 test server in the test process. Three more tests check a real store, and they only run when you ask for them. Each one reads the settings file in `QUIRE_LIVE_STATE`, and none of them prints a key:

  ```sh
  QUIRE_LIVE_STATE=~/.config/quire/state.json cargo test sync::tests::live_ -- --ignored --nocapture
  ```

  `live_store_check` also writes and deletes one small object, `.quire/probe.txt`.
- One more test needs the network. `cargo test live_update -- --ignored` downloads the latest Linux release into a scratch folder and checks that it starts.
- To compare renders, set `QUIRE_SMOOTHING` to another text rasterizer: `on`, `off`, `hinted`, `hinted-gpu`, `slug`, `windfoil` or `windfoil-chromium`. `ref/` holds renders of the first design in Chromium. The app started from that design and does not follow it any more.
- `vendor/winit` is Rune's winit with Wayland file drops and the touchpad scroll scale added. `Cargo.toml` points the `winit` patch at it.
