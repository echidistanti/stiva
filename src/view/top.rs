//! The bar under the title, with the pages of the window, and the panel of the options that hangs from it.

use super::{Action, TITLE, on};
use crate::app::{Page, Stiva};
use crate::controls::{ROW, Tabs, button, choice, chosen, muted, only_if, pick, tab, tip};
use crate::icons::Glyph;
use crate::look::Mode;
use crate::settings::OnExists;
use crate::skin::{CARD, Kind, LINE, PANEL, col, drop_zone, segmented, shade, swatches, u};
use crate::strings as s;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{BoxShadow, Context, Div, Stateful, Window, div, px};

impl Stiva {
    /// Open files, then the two pages of the window as tabs that stay where they are, then the options at the right.
    /// Built in the order it is read, so the keyboard goes from left to right.
    pub(super) fn top_bar(&self, ready: bool, window: &Window, cx: &Context<Self>) -> Div {
        let flash = self.flash_level(cx.reduce_motion());
        if flash > 0.0 {
            window.request_animation_frame();
        }
        let options = if self.show_options {
            chosen("options", (Glyph::Settings, s::OPTIONS), cx)
        } else {
            button("options", (Glyph::Settings, s::OPTIONS), Kind::Soft, cx)
        };
        h_flex()
            .flex_shrink_0()
            .px(u(16.0))
            .py(u(12.0))
            .gap(u(8.0))
            .bg(col(PANEL))
            .border_b_1()
            .border_color(col(LINE))
            .child(
                only_if(ready, button("open", (Glyph::FolderOpen, s::OPEN_FILE), Kind::Soft, cx), Kind::Soft)
                    .tooltip(s::TIP_OPEN)
                    .on_click(on(cx, || Action::OpenPicker)),
            )
            .child(
                tip(tab("page-file", s::PAGE_FILE, Tabs::Page, self.page == Page::Editor, 0, 0.0, ready).ml(u(12.0)), s::TIP_PAGE_FILE)
                    .on_click(on(cx, || Action::ShowEditor)),
            )
            .child(
                tip(tab("page-queue", s::PAGE_QUEUE, Tabs::Page, self.page == Page::Queue, self.queue.open(), flash, ready), s::TIP_QUEUE)
                    .on_click(on(cx, || Action::ShowQueue)),
            )
            .child(div().flex_1())
            .child(options.tooltip(s::TIP_OPTIONS).on_click(on(cx, || Action::ToggleOptions)))
    }

    /// The options float over the window, under their button, so the rest does not jump when they open.
    pub(super) fn options_panel(&self, cx: &Context<Self>) -> Stateful<Div> {
        let row = |name: &'static str, id: &'static str| {
            h_flex().items_start().gap(u(18.0)).child(div().flex_shrink_0().w(u(112.0)).pt(u(6.0)).child(muted(name).id(id)))
        };
        let exists = pick(
            "exists",
            s::OPT_EXISTS,
            self.set.on_exists.label(),
            226.0,
            OnExists::ALL.iter().map(|o| choice(o.label(), *o == self.set.on_exists)).collect(),
            cx,
            {
                let app = cx.weak_entity();
                move |n, window, cx| {
                    let _ = app.update(cx, |app, cx| {
                        app.set.on_exists = OnExists::ALL[n];
                        app.mark_dirty();
                        app.settle(window, cx);
                    });
                }
            },
        );
        let app = cx.weak_entity();
        let looks = segmented(
            "look",
            &s::OPT_LOOKS,
            Mode::ALL.iter().position(|m| *m == self.set.mode).unwrap_or(0),
            true,
            move |n, window, cx| {
                let _ = app.update(cx, |app, cx| app.act(Action::Look(Mode::ALL[n]), window, cx));
            },
        );
        let app = cx.weak_entity();
        let tints = swatches("tint", s::OPT_TINTS, self.set.accent, move |accent, window, cx| {
            let _ = app.update(cx, |app, cx| app.act(Action::Tint(accent), window, cx));
        });
        let zoom = self.zoom();
        let sizes = h_flex()
            .gap(u(8.0))
            .child(
                button("smaller", (Glyph::AArrowDown, s::OPT_SMALLER), Kind::Soft, cx).on_click(on(cx, move || Action::Zoom(zoom - 0.1))),
            )
            .child(button("larger", (Glyph::AArrowUp, s::OPT_LARGER), Kind::Soft, cx).on_click(on(cx, move || Action::Zoom(zoom + 0.1))))
            .child(button("normal", s::OPT_TEXT_NORMAL, Kind::Soft, cx).on_click(on(cx, || Action::Zoom(1.0))))
            .child(muted(format!("{}%", (zoom * 100.0).round() as u32)));
        // It hides what is under it from the pointer, so it takes the files let go on it by itself.
        drop_zone(div().id("options-panel"), super::dropped(cx))
            .absolute()
            .top(u(TITLE + 62.0))
            .right(u(16.0))
            .w(u(634.0))
            .p(u(16.0))
            .occlude()
            .rounded(px(14.0))
            .bg(col(CARD))
            .border_1()
            .border_color(col(LINE))
            .shadow(vec![BoxShadow::new(px(0.0), px(6.0), shade(0.5)).blur_radius(px(24.0))])
            .child(
                v_flex()
                    .gap(u(12.0))
                    .child(row(s::OPT_EXISTS, "name-exists").items_center().child(exists))
                    .child(row(s::OPT_LOOK, "name-look").items_center().child(looks.w(u(226.0))))
                    .child(row(s::OPT_TINT, "name-tint").items_center().child(tints))
                    .child(
                        row(s::OPT_TEXT_SIZE, "name-size")
                            .child(v_flex().flex_1().min_w_0().gap(u(6.0)).child(sizes).child(muted(s::OPT_TEXT_HINT))),
                    )
                    .child(row(s::OPT_FFMPEG, "name-ffmpeg").child(self.ffmpeg_options(cx))),
            )
    }

    /// Which ffmpeg is used, and the ways to have another.
    fn ffmpeg_options(&self, cx: &Context<Self>) -> Div {
        let version = self.caps.as_ref().map(|c| c.version.clone()).unwrap_or_default();
        #[cfg(windows)]
        let origin = if self.using_custom_tools() { s::OPT_FFMPEG_CUSTOM } else { s::OPT_FFMPEG_OWN };
        #[cfg(not(windows))]
        let origin = match (self.using_custom_tools(), self.using_system_tools()) {
            (true, true) => s::OPT_FFMPEG_SYSTEM,
            (true, false) => s::OPT_FFMPEG_CUSTOM,
            _ => s::OPT_FFMPEG_OWN,
        };
        // Outside Windows there may be no downloaded copy to go back to, and there is the system's own.
        let downloaded = cfg!(windows) || crate::deps::downloaded().is_some();
        let mut ways =
            vec![button("tools-folder", (Glyph::FolderCog, s::CHOOSE_FOLDER), Kind::Soft, cx).on_click(on(cx, || Action::PickToolsDir))];
        #[cfg(not(windows))]
        if let Some(dir) = self.system_tools.as_ref().filter(|_| !self.using_system_tools()).and_then(|t| t.ffmpeg.parent()) {
            let dir = dir.to_path_buf();
            ways.push(
                button("tools-system", (Glyph::HardDrive, s::OPT_USE_SYSTEM), Kind::Soft, cx)
                    .on_click(on(cx, move || Action::UseToolsDir(dir.clone()))),
            );
        }
        if self.set.ffmpeg_dir.is_some() && downloaded {
            ways.push(
                button("tools-own", (Glyph::HardDriveDownload, s::OPT_USE_DOWNLOADED), Kind::Soft, cx)
                    .on_click(on(cx, || Action::UseDownloaded)),
            );
        }
        if self.set.ffmpeg_dir.is_none() || !downloaded {
            #[cfg(windows)]
            let label = s::OPT_UPDATE;
            #[cfg(not(windows))]
            let label = if downloaded { s::OPT_UPDATE } else { s::OPT_DOWNLOAD };
            ways.push(
                button("tools-again", (Glyph::Download, label), Kind::Soft, cx)
                    .tooltip(s::OPT_UPDATE_TIP)
                    .on_click(on(cx, || Action::Redownload)),
            );
        }
        v_flex()
            .flex_1()
            .min_w_0()
            .gap(u(8.0))
            .child(muted(format!("{origin}. {version}")))
            .child(h_flex().flex_wrap().gap_x(u(8.0)).gap_y(u(6.0)).min_h(u(ROW)).children(ways))
    }
}
