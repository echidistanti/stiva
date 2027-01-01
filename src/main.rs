#![cfg_attr(windows, windows_subsystem = "windows")]

mod after;
mod app;
mod brand;
mod caps;
mod controls;
mod deps;
mod encode;
mod filters;
mod icon;
mod icons;
mod model;
mod platform;
mod presets;
mod probe;
mod queue;
mod settings;
// The same files in three repositories, each with its own width of the lines.
#[rustfmt::skip]
mod look;
#[rustfmt::skip]
mod skin;
mod strings;
mod view;

use gpui_kit::QuitMode;
use gpui_kit::prelude::*;

fn main() {
    let set = settings::Settings::load();
    // Files given on the command line, as when Windows opens them with this program.
    let open: Vec<std::path::PathBuf> = std::env::args_os().skip(1).map(std::path::PathBuf::from).filter(|p| p.is_file()).collect();
    let app = gpui_kit::application().with_assets(icons::AppAssets).with_quit_mode(QuitMode::LastWindowClosed);
    app.run(move |cx| {
        gpui_kit::init(cx);
        skin::apply(set.mode, set.accent, app::zoom_of(&set), cx);
        skin::use_system_font(cx);
        controls::prepare(cx);
        view::bind_keys(cx);
        let window = gpui_kit::open_window(app::window_options(&set, cx), cx, move |window, cx| {
            let stiva = cx.new(|cx| app::Stiva::new(set, open, window, cx));
            let me = stiva.downgrade();
            window.on_window_should_close(cx, move |_, cx| me.update(cx, |app, cx| app.may_close(cx)).unwrap_or(true));
            stiva
        });
        cx.spawn(async move |cx| match window.await {
            Ok((_window, _stiva)) => {
                #[cfg(target_os = "macos")]
                cx.update(|cx| menu(_window, _stiva.downgrade(), cx));
            }
            Err(e) => {
                eprintln!("Stiva: the window did not open: {e:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}

/// The menu every program has on a Mac, with its shortcuts. Quitting asks first while a file is being encoded, as
/// closing the window does.
#[cfg(target_os = "macos")]
fn menu(window: gpui_kit::AnyWindowHandle, stiva: gpui_kit::WeakEntity<app::Stiva>, cx: &mut gpui_kit::App) {
    use gpui_kit::{KeyBinding, Menu, MenuItem};
    gpui_kit::actions!(stiva_menu, [Hide, HideOthers, ShowAll, Quit]);
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(move |_: &Quit, cx| {
        let stiva = stiva.clone();
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                if stiva.update(cx, |app, cx| app.may_close(cx)).unwrap_or(true) {
                    window.remove_window();
                }
            });
        });
    });
    cx.bind_keys([
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("cmd-q", Quit, None),
    ]);
    let name = strings::APP_NAME;
    cx.set_menus([Menu::new(name).items([
        MenuItem::action(format!("Hide {name}"), Hide),
        MenuItem::action("Hide Others", HideOthers),
        MenuItem::action("Show All", ShowAll),
        MenuItem::separator(),
        MenuItem::action(format!("Quit {name}"), Quit),
    ])]);
}
