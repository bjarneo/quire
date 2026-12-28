//! Checks of what the window draws, in a headless runtime.

use rune::{Env, Runtime};

use crate::app::App;

type Rt = Runtime<App>;

/// The sample folder in a home of its own, in source mode, in a window of this size.
fn window(name: &str, w: f32, h: f32, set: impl FnOnce(&mut App)) -> (Rt, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("quire-look-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: each test holds the ENV lock, which keeps other readers of these variables out.
    unsafe {
        std::env::set_var("HOME", &dir);
        std::env::set_var("XDG_CONFIG_HOME", dir.join("cfg"));
        std::env::set_var("XDG_DATA_HOME", dir.join("data"));
    }
    let mut s = crate::app::init();
    s.mode = crate::app::Mode::Source;
    s.persist.settings.theme = "light".into();
    set(&mut s);
    let mut rt = Runtime::new(s, crate::ui::view, (w, h), Env { system_dark: false, scale: 1.0 });
    run(&mut rt, 4);
    (rt, dir)
}

fn run(rt: &mut Rt, frames: usize) {
    for _ in 0..frames {
        rt.frame(1.0 / 60.0);
    }
}

/// Where an element shows: x, y, width and height.
fn place(rt: &Rt, key: &str) -> Option<[f32; 4]> {
    rt.presented(key).map(|p| p.0)
}

/// The colours that one line of the open note is drawn with, each once.
fn colours(rt: &Rt, key: &str) -> Vec<[u32; 4]> {
    let [x, y, w, h] = place(rt, key).expect("the line is on screen");
    let mut out: Vec<[u32; 4]> = rt
        .instances
        .iter()
        .filter(|i| {
            let (cx, cy) = (i.rect[0] + i.rect[2] / 2.0, i.rect[1] + i.rect[3] / 2.0);
            i.rect[3] < h * 1.5 && cx > x && cx < x + w && cy > y && cy < y + h
        })
        .map(|i| i.fill.map(f32::to_bits))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

const NOTE: &str = "# On slow software\n\n#draft with a [[Reading list]] link\n\n- one\n1. two";

fn note(s: &mut App) {
    let a = s.active.clone().unwrap();
    s.set_text(&a, NOTE.to_string());
}

#[test]
fn a_new_theme_or_accent_recolours_the_open_note() {
    let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
    let solarized = |s: &mut App| s.persist.settings.light_theme = Some("solarized-light".into());
    let orange = |s: &mut App| s.persist.settings.accent = "#b4531a".into();
    let (mut rt, dir) = window("switch", 1280.0, 800.0, note);
    let lines = ["ln-0", "ln-2", "ln-4", "ln-5"];
    let paper = lines.map(|l| colours(&rt, l));

    rt.update(|s, _| solarized(s));
    run(&mut rt, 60);
    let switched = lines.map(|l| colours(&rt, l));
    let (fresh, dir2) = window("fresh", 1280.0, 800.0, |s| {
        note(s);
        solarized(s);
    });
    assert_eq!(switched, lines.map(|l| colours(&fresh, l)), "the open note has the colours of the new theme");
    assert!(switched.iter().zip(&paper).all(|(a, b)| a != b), "each line changes");

    rt.update(|s, _| orange(s));
    run(&mut rt, 60);
    // The caret in the first line, the tag and the link have the accent colour. The marks of a
    // list are muted.
    let accent = lines.map(|l| colours(&rt, l));
    assert_eq!([0, 1, 2, 3].map(|i| accent[i] != switched[i]), [true, true, false, false], "a new accent changes the caret, the tag and the link");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

/// Every format button stays inside the note's area, down to the smallest window, and the count
/// of words stands beside the buttons.
#[test]
fn the_window_parts_fit_at_every_width() {
    let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
    let (mut rt, dir) = window("fit", 1280.0, 800.0, |_| {});
    for w in [520.0, 560.0, 620.0, 679.0, 680.0, 720.0, 800.0, 960.0, 1099.0, 1100.0, 1440.0] {
        rt.set_viewport((w, 600.0), 1.0);
        run(&mut rt, 30);
        let left = place(&rt, "sidebar").map_or(0.0, |r| r[0] + r[2]);
        let right = place(&rt, "outline").map_or(w, |r| r[0]);
        let bar = place(&rt, "toolbar").expect("the toolbar shows");
        assert!(bar[0] >= left && bar[0] + bar[2] <= right, "the toolbar {bar:?} is between {left} and {right} at {w}");
        let words = place(&rt, "words").expect("the count of words shows");
        assert!(words[0] >= bar[0] + bar[2] && words[0] + words[2] <= right, "the count {words:?} is beside {bar:?} at {w}");
        for k in ["fmt-bold", "fmt-image", "fmt-more"] {
            let b = place(&rt, k).unwrap_or_else(|| panic!("{k} shows at {w}"));
            assert!(b[0] >= bar[0] && b[0] + b[2] <= bar[0] + bar[2] + 0.5, "{k} {b:?} is inside the toolbar {bar:?} at {w}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The settings and the palette fit the smallest window that the app allows, and no control
/// covers the text beside it.
#[test]
fn the_dialogs_fit_a_small_window() {
    let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
    let (mut rt, dir) = window("dialogs", 520.0, 400.0, |s| s.settings_open = true);
    for w in [520.0, 600.0, 667.0, 700.0, 747.0, 748.0, 900.0, 1280.0] {
        rt.set_viewport((w, 400.0), 1.0);
        run(&mut rt, 30);
        let page = place(&rt, "set-content").expect("the settings show");
        let row = place(&rt, "theme").expect("the mode row shows");
        let control = place(&rt, "theme-seg").expect("the mode control shows");
        assert!(control[0] >= page[0] && control[0] + control[2] <= row[0] + row[2], "{control:?} is inside {page:?} at {w}");
        if let Some(text) = place(&rt, "text").filter(|t| t[1] < control[1] + control[3] && control[1] < t[1] + t[3]) {
            assert!(text[0] + text[2] <= control[0] && text[2] > 150.0, "the text {text:?} has room beside {control:?} at {w}");
        }
    }
    rt.update(|s, tx| {
        s.settings_open = false;
        s.open_palette(crate::app::PalMode::Commands, tx);
    });
    rt.set_viewport((520.0, 400.0), 1.0);
    run(&mut rt, 60);
    let palette = place(&rt, "palette").expect("the palette shows");
    assert!(palette[0] >= 0.0 && palette[0] + palette[2] <= 520.0 && palette[1] + palette[3] <= 400.0, "the palette {palette:?} is inside the window");
    let _ = std::fs::remove_dir_all(&dir);
}
