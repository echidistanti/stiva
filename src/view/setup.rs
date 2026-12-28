//! What the window shows while there is no ffmpeg yet: the search, the choice, the download, what went wrong.

use super::{Action, on};
use crate::app::{SETUP_QUIET, Setup, Stiva};
use crate::brand::ACCENT;
use crate::controls::{ROW, button, card, muted, say, strong};
use crate::icons::Glyph;
use crate::skin::{DANGER, DANGER_DIM, Kind, LINE, MUTED, ON_ACCENT, T_BODY, T_HEADING, bar, col, u};
use crate::strings as s;
use gpui_kit::component::{Sizable as _, h_flex, spinner::Spinner};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, div, px};

impl Stiva {
    /// `room` is the height of the work area, in points: the card sits a little above its middle.
    pub(super) fn setup_card(&self, room: f32, cx: &Context<Self>) -> Option<Div> {
        let buttons = || h_flex().flex_wrap().gap_x(u(8.0)).gap_y(u(6.0)).pt(u(8.0));
        let folder =
            || button("setup-folder", (Glyph::FolderCog, s::CHOOSE_FOLDER), Kind::Soft, cx).on_click(on(cx, || Action::PickToolsDir));
        let inside = match &self.setup {
            // Usually over in a moment: the card shows only if it takes long enough to be noticed.
            Setup::Checking if self.setup_started.elapsed() < SETUP_QUIET => return None,
            Setup::Checking => card(LINE).child(
                h_flex()
                    .h(u(ROW))
                    .gap(u(8.0))
                    .child(Spinner::new().with_size(px(T_BODY * self.zoom())).color(col(MUTED)))
                    .child(muted(s::SETUP_CHECKING)),
            ),
            Setup::Downloading { status, frac } => card(LINE)
                .gap(u(6.0))
                .child(strong(s::SETUP_TITLE, T_HEADING))
                .child(muted(s::SETUP_BODY))
                .child(div().pt(u(8.0)).child(bar("download", *frac, ACCENT, cx)))
                .child(muted(status.clone()))
                // Only while bytes arrive: checking and unpacking take seconds and cannot be stopped halfway.
                .when(frac.is_some(), |c| {
                    c.child(
                        h_flex()
                            .pt(u(6.0))
                            .child(button("setup-cancel", s::CANCEL, Kind::Soft, cx).on_click(on(cx, || Action::CancelDownload))),
                    )
                }),
            #[cfg(not(windows))]
            Setup::Choose { system: Some((tools, version)) } => {
                let dir = tools.ffmpeg.parent().map(|d| d.to_path_buf());
                card(LINE)
                    .gap(u(6.0))
                    .child(strong(s::SETUP_FOUND_TITLE, T_HEADING))
                    .child(muted(format!("{} · {}", tools.ffmpeg.display(), version.strip_prefix("ffmpeg ").unwrap_or(version))))
                    .child(muted(s::SETUP_FOUND_BODY))
                    .child(
                        buttons()
                            .children(dir.map(|dir| {
                                button("setup-system", (Glyph::Check, s::SETUP_USE_THIS), Kind::Primary, cx)
                                    .on_click(on(cx, move || Action::UseToolsDir(dir.clone())))
                            }))
                            .child(
                                button("setup-download", (Glyph::Download, s::SETUP_DOWNLOAD_FULL), Kind::Soft, cx)
                                    .on_click(on(cx, || Action::Redownload)),
                            )
                            .child(folder()),
                    )
            }
            #[cfg(not(windows))]
            Setup::Choose { system: None } => {
                card(LINE).gap(u(6.0)).child(strong(s::SETUP_NONE_TITLE, T_HEADING)).child(muted(s::SETUP_NONE_BODY)).child(
                    buttons()
                        .child(
                            button("setup-download", (Glyph::Download, s::SETUP_DOWNLOAD), Kind::Primary, cx)
                                .on_click(on(cx, || Action::Redownload)),
                        )
                        .child(folder())
                        .child(button("setup-retry", (Glyph::RotateCw, s::RETRY), Kind::Soft, cx).on_click(on(cx, || Action::RetrySetup))),
                )
            }
            Setup::Failed(why) => {
                // A download the user called off is not an error.
                let cancelled = why == crate::deps::CANCELLED;
                let (title, color, edge) =
                    if cancelled { (s::SETUP_CANCELLED, ON_ACCENT, LINE) } else { (s::SETUP_FAILED, DANGER, DANGER_DIM) };
                card(edge).gap(u(6.0)).child(say(title, T_HEADING, color)).child(muted(why.clone())).child(
                    buttons()
                        .child(
                            button("setup-retry", (Glyph::RotateCw, s::RETRY), Kind::Primary, cx).on_click(on(cx, || Action::RetrySetup)),
                        )
                        .child(folder()),
                )
            }
            Setup::Ready(_) => return None,
        };
        Some(inside.mt(u((room * 0.18).max(10.0))))
    }
}
