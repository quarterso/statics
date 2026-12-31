//! Statics by Quarter: the window. Open a part, measure it, compare it with the one before, and do the sums around it.
//!
//! `statics-app [PART [STEP]|SHEET.check]` opens a part, the sketch of a step in it, or a check sheet with its part. The
//! engine lives in `apps/statics`.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(test)]
mod behind_tests;
mod assemble;
mod check;
mod draw;
mod drawing;
#[cfg(test)]
mod first_tests;
mod mass;
mod sketch;
mod state;
mod stock;
mod stress;
mod sums;
mod view;
mod vn;
mod written;

use std::path::PathBuf;

use gpui::{App, WindowOptions, prelude::*, px, size};
use quarter_settings::Page;
use state::Statics;

pub const PAGES: &[Page] = &[Page { id: "about", title: "About", icon: "info", sections: &[] }];

fn main() {
    quarter_kit::timing::start();
    // `Statics.exe --part ...` is `statics-part`: the geometry engine is shipped once, in this program, and the small
    // `statics-part.exe` beside it passes its words on to here. No window opens.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--part") {
        quarter_launch::use_parent_console();
        std::process::exit(quarter_model::part_cli::run(std::env::args_os().skip(2).map(|a| a.to_string_lossy().into_owned()).collect()) as i32)
    }
    // Kernel and Hub ask what changed in a file of ours as `statics-app --explain NAME BEFORE AFTER`: answered, no window.
    let asked: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if let Some(code) = quarter_explain::serve(&asked, statics::explain::parts, None) {
        std::process::exit(code);
    }
    env_logger::init();
    if let Some(d) = quarter_kit::settings::quarter_dir() {
        quarter_kit::crash::watch(d.join("Statics"), "Statics", env!("CARGO_PKG_VERSION"));
    }
    let file = std::env::args_os().nth(1).map(PathBuf::from).and_then(|f| std::path::absolute(f).ok());
    let step = std::env::args_os().nth(2).and_then(|s| s.into_string().ok());
    gpui_platform::application().with_assets(quarter_kit::Assets(&[])).run(move |cx: &mut App| {
        if let Err(e) = quarter_kit::load_fonts(cx) {
            eprintln!("statics: the fonts did not load: {e}");
        }
        quarter_kit::settings::init("Statics", PAGES, cx);
        quarter_kit::status::set_app_version(env!("CARGO_PKG_VERSION"));
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = quarter_kit::place::window_bounds("Statics", size(px(1360.), px(860.)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(bounds), window_min_size: Some(size(px(960.), px(600.))), ..quarter_kit::window_options("Statics", "quarter.statics") },
            move |window, cx| {
                cx.new(|cx| {
                    quarter_kit::place::remember("Statics", window, cx);
                    let mut s = Statics::new(file, window, cx);
                    if let Some(d) = &mut s.drawing {
                        d.sketch_of = step;
                    }
                    // For a picture of the settings in a room with no pointer: STATICS_OPEN=look (or about) opens them at once.
                    if let Some(page) = std::env::var("STATICS_OPEN").ok().filter(|p| !p.is_empty()) {
                        s.settings(&page, cx);
                    }
                    // For a picture of the list compare: STATICS_LISTS=OLDER.csv:NEWER.csv opens it at once.
                    if let Some((a, b)) = std::env::var("STATICS_LISTS").ok().and_then(|v| v.split_once(':').map(|(a, b)| (PathBuf::from(a), PathBuf::from(b)))) {
                        s.page = state::Page::Lists;
                        s.compare_lists(&a, &b, cx);
                    }
                    s
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(test)]
mod save_tests {
    /// Every save dialog of this app starts where the kit says (next to the open file, then where the last file was used) and
    /// what it writes goes through the kit for its ending: one helper for all apps, in crates/kit/src/save.rs.
    #[test]
    fn every_save_dialog_starts_where_the_kit_says_and_adds_its_ending() {
        for (name, src) in [("assemble.rs", include_str!("assemble.rs")), ("draw.rs", include_str!("draw.rs")), ("drawing.rs", include_str!("drawing.rs")), ("check.rs", include_str!("check.rs")), ("vn.rs", include_str!("vn.rs"))] {
            let src = src.split("#[cfg(test)]").next().unwrap();
            assert_eq!(src.matches("prompt_for_new_path(").count(), src.matches("quarter_kit::save::dir(").count(), "{name}: a dialog starts somewhere else");
            assert!(src.contains("quarter_kit::save::with_extension(") || src.contains("quarter_kit::save::with_one_of(") || src.contains("with_type(") || src.contains("with_end("), "{name}: no ending is added");
        }
    }
}
