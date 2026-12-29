# Quire website

This folder is the promotional site for Quire. It is plain HTML, CSS and JavaScript with no build step. GitHub Pages serves it as it is.

## Files

| Path | Content |
| --- | --- |
| `index.html` | The page. |
| `styles.css` | All styles. Colours and type follow `design/Quire.dc.html`. |
| `site.js` | The theme switch, the screenshot switches, the copy button and the start of the video. |
| `favicon.svg` | The app icon. It is `icon-paper.svg` in a light theme and `icon-ink.svg` in a dark theme. A media query inside the SVG switches them. |
| `favicon-32.png` | A 32 x 32 PNG of `icon-paper.svg`, for browsers without SVG icons. |
| `apple-touch-icon.png` | A 180 x 180 PNG of `icon-paper.svg` on white, for the iOS home screen. |
| `fonts/` | WOFF2 fonts and their SIL Open Font License files. |
| `assets/` | Screenshots, the video and the social image. |
| `.nojekyll` | Stops Jekyll from processing the files on a branch deploy. |

## Preview locally

Run this command from the repository root:

```sh
python3 -m http.server -d site 8000
```

Then open <http://localhost:8000>. You can also open `site/index.html` directly in a browser.

## Change the repository or the site address

`index.html` holds two full URLs:

- `https://github.com/bjarneo/quire`, in the links to the source, the releases and the issues. The download buttons open `/releases/latest` under it.
- `https://bjarneo.github.io/quire/`, in the `canonical`, `og:url`, `og:image` and `twitter:image` tags. Crawlers need full URLs there.

To serve the site from a fork, replace both. This example uses `you` as the account name:

```sh
sed -i \
  -e 's#https://github.com/bjarneo/quire#https://github.com/you/quire#g' \
  -e 's#https://bjarneo.github.io/quire#https://you.github.io/quire#g' \
  site/index.html
```

## Deploy with GitHub Pages

### With the workflow

The workflow is `.github/workflows/pages.yml`. It uses `actions/upload-pages-artifact` and `actions/deploy-pages` to publish the `site/` folder.

1. Push the repository to GitHub.
2. In the repository, open **Settings > Pages**.
3. Set **Source** to **GitHub Actions**.
4. Push a change under `site/` to `main`, or run the workflow from the **Actions** tab.

The workflow runs when files in `site/` or the workflow file change on `main`. If the default branch has another name, change `branches` in the workflow.

### With a gh-pages branch

1. Push the `site/` folder as the root of the `gh-pages` branch:

   ```sh
   git subtree push --prefix site origin gh-pages
   ```

2. In **Settings > Pages**, set **Source** to **Deploy from a branch**.
3. Select the `gh-pages` branch and the `/ (root)` folder.

## Screenshots

The desktop screenshots are headless renders of the app with its sample notes. The window is 1280 x 800 points, and the files are at 2x, so they stay sharp on a dense screen. To replace one, save the new image over the file with the same name.

This example makes `preview-light.png` again. Run it from the repository root. The empty home folder keeps your own settings out of the picture.

```sh
(cd desktop && cargo build --release)
H=$(mktemp -d)
HOME="$H" XDG_CONFIG_HOME="$H/.config" XDG_DATA_HOME="$H/.local/share" \
  desktop/target/release/quire --snap "$H/shot.png" --size 1280x800 --scale 2 --scene preview
magick "$H/shot.png" -strip site/assets/preview-light.png
rm -r "$H"
```

[`desktop/README.md`](../desktop/README.md) lists the other scenes and tells how to play input events before a render.

Keep the desktop screenshots at 2560 x 1600. If you use another size, keep the 16:10 ratio, or change the `width` and `height` attributes of that image in `index.html`.

The 4 settings screenshots show only the settings window. This command cuts it out of a full screenshot, `shot.png`:

```sh
magick shot.png -crop 1440x1152+560+224 +repage -strip site/assets/settings-mcp.png
```

| File | What it shows |
| --- | --- |
| `assets/editor-light.png` | The main window in the light theme, with a note open in source mode. The file tree is on the left. The format buttons and the number of words are under the note. The hero and the "Source" view of the editing section use it. |
| `assets/editor-dark.png` | The same view in the dark theme. |
| `assets/preview-light.png` | The same note in preview mode, light theme. |
| `assets/preview-dark.png` | The same note in preview mode, dark theme. |
| `assets/preview-image.png` | The sample note Garden plan in preview, with a drawing of the three spring beds in `attachments/garden-beds.png`. The "Image" view of the editing section uses it. |
| `assets/outline.png` | The main window with the outline and "Linked from" on the right. Light theme. |
| `assets/tags.png` | The search with an empty field. It lists each tag with a count. Light theme. |
| `assets/search.png` | The search with a query and its results. Light theme. |
| `assets/quick-switcher.png` | The quick switcher open on `Ctrl+O`, with a short query and fuzzy matches. Light theme. |
| `assets/command-palette.png` | The command palette open on `Ctrl+P`. Light theme. |
| `assets/focus-mode.png` | Focus mode in the light theme, with the caret in the second paragraph. The image has the paper colour of the page, `#f8f5ef`, so keep the light theme. The page crops part of the empty space above the text. |
| `assets/settings-appearance.png` | **Settings > Appearance**, with the list of dark themes open. Light theme. |
| `assets/settings-mcp.png` | **Settings > MCP**: Read & write access, the tool list with rename and delete off, Ask before changes off, and the folders that apps see. Light theme. |
| `assets/settings-sync.png` | **Settings > Sync & backup**, with the list of storage providers open. Light theme. The "Storage" view of the sync section uses it. |
| `assets/settings-sync-2.png` | **Settings > Sync & backup** with Hetzner Object Storage: the bucket, the access keys, When to sync, Encrypt before upload, Test connection, Sync now and the status "Connected. Last synced 2m ago." Light theme. The "Options" view of the sync section uses it. |
| `assets/welcome.png` | The welcome screen with the lockup, the folder Field Notes, **Open a folder…** and **New folder…**. Light theme. |
| `assets/phone-editor.png` | Android: a note in source mode, with the format buttons above the keyboard. |
| `assets/phone-preview.png` | Android: a note in preview, with an image. |
| `assets/phone-files.png` | Android: the drawer with the folder name, the search button and the file tree. |

These files have another source:

| File | What it shows | How it is made |
| --- | --- | --- |
| `assets/og.png` | The social image, 1200 x 630. It shows the lockup, the tagline and `editor-light.png`, like the hero. | With Chromium and ImageMagick. See "Make the social image again". |
| `assets/quire.mp4` | The promo video, 46 seconds at 2560x1600 and 60 fps. It has no captions. It ends on the lockup and the address of the repository. The "See it work" section and the root README use it. | Recorded with `quire --script promo.json --video raw.mp4 --fps 60 --scale 2 --size 1280x800 --realtime --pointer`. `ffmpeg` then adds the mouse pointer and the end card. `promo.json` is not in this repository. |
| `assets/quire.gif` | The same video at 960x600 and 12 fps, for the root README. | From `quire.mp4` with `palettegen` and `paletteuse`. |
| `assets/quire-poster.webp` | The poster frame of the video: the new note in preview, with its image. | A frame of the raw recording at 13.9 seconds, at 2560x1600. |

An image with the class `zoom` shows one part of its screenshot, so the text stays readable. The `style` attribute of the image in `index.html` sets the zoom:

- `--z` is the scale and `--at` is the fixed point. They apply at all widths. The welcome figure uses them.
- `--z-sm` and `--at-sm` apply at 640 px and narrower. Most figures use them.

After you replace a screenshot, check that each zoom still frames the correct part of the window.

### Make the social image again

After you replace `assets/editor-light.png`, run these commands from the repository root. Chromium renders the card, because the wordmark needs weight 600 of the variable Instrument Sans font. ImageMagick then saves the card as an 8-bit PNG.

```sh
R=$PWD
T=$(mktemp -d)
cat > "$T/og.html" <<EOF
<!doctype html>
<meta charset="utf-8">
<style>
  @font-face { font-family: "Instrument Sans"; src: url("$R/site/fonts/instrument-sans.woff2"); font-weight: 400 700; }
  html, body { margin: 0; width: 1200px; height: 630px; overflow: hidden; background: #f8f5ef; }
  .desk { position: absolute; left: 0; right: 0; top: 380px; bottom: 0; background: #dcd6ca; }
  .lockup { position: absolute; left: 60px; top: 52px; display: flex; align-items: center; gap: calc(0.923em / 4);
    font: 600 112px/0.9 "Instrument Sans"; letter-spacing: -0.05em; color: #2a2723; }
  .lockup svg { width: 0.923em; height: 0.923em; }
  .tagline { position: absolute; left: 66px; top: 184px; font: 26px "Instrument Sans"; color: #5b554d; }
  .shot { position: absolute; left: 64px; top: 252px; width: 1072px; border-radius: 10px; overflow: hidden;
    box-shadow: 0 0 0 1px rgba(30,20,5,.1), 0 30px 70px -20px rgba(40,28,10,.4), 0 8px 20px -8px rgba(40,28,10,.18); }
  .shot img { display: block; width: 100%; }
</style>
<div class="desk"></div>
<div class="lockup"><svg viewBox="0 0 100 100"><rect x="38" y="10" width="46" height="60" rx="6" fill="#e1dbcf"/><rect x="27" y="20" width="46" height="60" rx="6" fill="#c9bfae"/><rect x="16" y="30" width="46" height="60" rx="6" fill="#7a4fba"/></svg>quire</div>
<div class="tagline">A plain editor for folders of Markdown files.</div>
<div class="shot"><img src="$R/site/assets/editor-light.png"></div>
EOF
chromium --headless --disable-gpu --hide-scrollbars --no-first-run --user-data-dir="$T/profile" \
  --window-size=1200,630 --virtual-time-budget=3000 --screenshot="$T/og.png" "file://$T/og.html"
magick "$T/og.png" -crop 1200x630+0+0 +repage -strip -depth 8 site/assets/og.png
rm -r "$T"
```

### Make the icons again

If the brand files in `assets/brand/` change, run these commands from the repository root. Then copy the new colours into `site/favicon.svg` by hand.

```sh
magick -background none -density 960 assets/brand/icon-paper.svg -resize 32x32 -strip site/favicon-32.png
magick -background white -density 1728 assets/brand/icon-paper.svg -resize 180x180 -flatten -strip site/apple-touch-icon.png
```

### Phone screenshots

The page shows 3 Android screenshots. They are portrait images at 1080 x 2400. To replace one, save the new image over the file with the same name.

If the new images have another size, change the `width` and `height` attributes of the 3 `<img>` elements in that section.

On screens of 520 px and narrower, the page shows only the first 2 screenshots.

To hide the section, change `data-phone-shots="on"` to `data-phone-shots="off"` in `index.html`.

## Brand

The logo comes from `assets/brand/`. The page draws the mark as inline SVG in the header, the hero and the footer, so it follows the theme. The sheet colours are the `--mark-front`, `--mark-mid` and `--mark-back` tokens in `styles.css`. The dark values come from `mark-on-ink.svg`.

The `.lockup` rule in `styles.css` sets the proportions. The mark box is `0.923em` of the wordmark size, and the gap is a quarter of the mark. To change the size of the mark, change `--mark` in that rule.

## Fonts

The page uses Newsreader, Instrument Sans and IBM Plex Mono. The font specimens use Courier Prime and Spline Sans Mono. The WOFF2 files come from the TTF files in `assets/fonts/`, converted with `woff2_compress` and not subset. Each font has its licence file in `fonts/`.

## Text style

Write new copy in short, active sentences in the present tense. Do not use em dashes, semicolons or exclamation marks. Claim only features that the app has today.
