//! The bars at the bottom of the window: how the encode goes and its log, what a click just did, where the files go and
//! the button that starts the work.

use super::source::file_name;
use super::{Action, COPIED_FOR, Folded, Frame, on};
use crate::after::WhenDone;
use crate::app::{Last, Page, Report, Run, Src, Stiva};
use crate::brand::ACCENT;
use crate::controls::{ROW, button, card, check, choice, close, fold, folded, level, muted, only_if, pick, pill, say, strong};
use crate::icons::Glyph;
use crate::probe::{human_change, human_duration, human_size};
use crate::skin::{
    CARD, DANGER, Ink, Kind, LINE, MUTED, PANEL, SUCCESS, T_BODY, T_CAPTION, T_SMALL, T_TITLE, TEXT, WARN, bar, col, u, whole_on_hover,
};
use crate::strings as s;
use gpui_kit::base::SelectableText;
use gpui_kit::component::{ActiveTheme as _, h_flex, scroll::ScrollableElement as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{ClipboardItem, Context, Div, ScrollStrategy, SharedString, Stateful, Window, div, uniform_list};
use std::time::Instant;

/// Height of a line of the log.
const LOG_ROW: f32 = 14.0;

/// One of the bars: the whole width, its own background and a line along its top.
fn bar_box(color: Ink, margin: f32) -> Div {
    v_flex().flex_shrink_0().w_full().px(u(16.0)).pt(u(margin - 1.0)).pb(u(margin)).bg(col(color)).border_t_1().border_color(col(LINE))
}

/// A line of text that stops at the edge instead of pushing the buttons away, and shows whole under the pointer when it
/// was cut.
fn clipped(id: &'static str, text: impl Into<SharedString>, color: Ink) -> Stateful<Div> {
    let text: SharedString = text.into();
    let line = h_flex().flex_1().min_w_0().h(u(ROW)).child(say(text.clone(), T_CAPTION, color).min_w_0().truncate());
    whole_on_hover(line, id, text, T_CAPTION)
}

impl Stiva {
    pub(super) fn bars(&mut self, frame: Frame, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let log = self.log_box(frame, window, cx);
        let strip = (self.run.is_some() || self.last.is_some()).then(|| bar_box(CARD, 10.0).child(self.strip(cx)).children(log));
        let notices = self.undo.is_some() || self.toast.is_some();
        v_flex()
            .flex_shrink_0()
            .children(strip)
            .children(notices.then(|| bar_box(PANEL, 6.0).children(self.toast_line(cx)).children(self.undo_line(cx))))
            .child(bar_box(PANEL, 10.0).child(self.destination_bar(cx)))
    }

    /// Files of a batch that did not go into the queue, and why. It stays until the user closes it.
    pub(super) fn refused_banner(&self, cx: &Context<Self>) -> Option<Div> {
        const SHOWN: usize = 6;
        let n = self.refused.len();
        if n == 0 {
            return None;
        }
        let title = if n == 1 { s::REFUSED_ONE.to_string() } else { format!("{n} {}", s::REFUSED_MANY) };
        let lines = self
            .refused
            .iter()
            .take(SHOWN)
            .enumerate()
            .map(|(n, (name, why))| muted(format!("{name}: {}", why.lines().next().unwrap_or_default())).id(("refused", n)));
        let more = (n > SHOWN).then(|| muted(format!("and {} {}", n - SHOWN, s::REFUSED_MORE)));
        // The text first and the button that closes it after, as they are read.
        Some(
            card(WARN).flex_shrink_0().mb(u(18.0)).child(
                h_flex()
                    .items_start()
                    .gap(u(8.0))
                    .child(v_flex().flex_1().min_w_0().gap(u(6.0)).child(say(title, T_BODY, WARN)).children(lines).children(more))
                    .child(close("dismiss-refused", s::DISMISS).on_click(on(cx, || Action::DismissRefused))),
            ),
        )
    }

    /// What to do when the queue has run dry: its name, then the list. The same in the strip and on the queue page.
    pub(super) fn when_done_box(&self, id: &'static str, cx: &Context<Self>) -> Div {
        let app = cx.weak_entity();
        let ways = WhenDone::ALL.iter().map(|w| choice(w.label(), *w == self.when_done)).collect();
        h_flex().flex_shrink_0().gap(u(8.0)).child(muted(s::WHEN_DONE)).child(pick(
            id,
            s::WHEN_DONE,
            self.when_done.label(),
            150.0,
            ways,
            cx,
            move |n, window, cx| {
                let _ = app.update(cx, |app, cx| {
                    app.when_done = WhenDone::ALL[n];
                    app.settle(window, cx);
                });
            },
        ))
    }

    /// How the encode goes, or how the last one ended.
    fn strip(&self, cx: &Context<Self>) -> Div {
        if let Some(run) = &self.run {
            return self.run_strip(run, cx);
        }
        let Some(Last { report, name, .. }) = &self.last else { return div() };
        let row = h_flex().items_start().gap(u(8.0));
        let row = match report {
            Report::Done { out, from, bytes, elapsed } => {
                let (show, play) = (out.clone(), out.clone());
                let what = format!("{name} · {} · {}", human_change(*from, *bytes), human_duration(elapsed.as_secs_f64()));
                row.child(level(say(s::DONE, T_BODY, SUCCESS)))
                    .child(clipped("last-what", what, MUTED))
                    .child(
                        button("last-reveal", (Glyph::FolderSearch, s::SHOW_IN_FOLDER), Kind::Soft, cx)
                            .on_click(on(cx, move || Action::Reveal(show.clone()))),
                    )
                    .child(
                        button("last-play", (Glyph::Play, s::PLAY), Kind::Primary, cx)
                            .on_click(on(cx, move || Action::OpenFile(play.clone()))),
                    )
            }
            Report::Failed { code, tail } => {
                let why = tail.last().cloned().unwrap_or_else(|| format!("ffmpeg stopped with code {}", code.unwrap_or(-1)));
                row.child(level(say(s::FAILED, T_BODY, DANGER))).child(clipped("last-error", why, DANGER))
            }
            Report::Cancelled => row.child(clipped("last-stopped", s::STOPPED, MUTED)),
            Report::Skipped(p) => {
                row.child(level(say(s::SKIPPED, T_CAPTION, WARN))).child(clipped("last-skipped", p.display().to_string(), MUTED))
            }
        };
        row.child(
            h_flex()
                .h(u(if matches!(report, Report::Done { .. }) { 34.25 } else { ROW }))
                .child(close("dismiss-last", s::DISMISS).on_click(on(cx, || Action::Dismiss))),
        )
    }

    fn run_strip(&self, run: &Run, cx: &Context<Self>) -> Div {
        // The queue page has its own choice of what to do when done, so it is never there twice.
        let editor = self.page == Page::Editor;
        let state = if run.is_paused() { say(s::PAUSED, T_BODY, WARN) } else { strong(s::ENCODING, T_BODY) };
        let head = h_flex()
            .items_start()
            .gap(u(8.0))
            .child(level(state))
            .child(clipped("run-name", file_name(&run.job.out), MUTED))
            .when(editor, |r| r.child(self.when_done_box("when-done-strip", cx)));
        // On the queue page the card of the file being encoded has the progress: here only the log, once.
        if !editor {
            return head;
        }
        let frac = run.progress.and_then(|p| p.fraction(run.job.span()));
        let mut parts = vec![];
        if let Some(p) = &run.progress {
            if p.passes > 1 {
                parts.push(format!("pass {} of {}", p.pass, p.passes));
            }
            if let Some(f) = frac {
                parts.push(format!("{}%", (f * 100.0).floor() as u32));
            }
            if p.fps > 0.0 {
                parts.push(format!("{:.1} fps", p.fps));
            }
            if p.speed > 0.0 {
                parts.push(format!("{:.2}x", p.speed));
            }
        }
        parts.push(format!("{} elapsed", human_duration(run.active().as_secs_f64())));
        if let Some(eta) = run.eta() {
            parts.push(format!("{} left", human_duration(eta)));
        }
        if let Some(p) = &run.progress {
            if p.kbps > 0.0 {
                parts.push(format!("{:.0} kb/s", p.kbps));
            }
            if p.size > 0 {
                parts.push(human_size(p.size));
            }
        }
        let waiting = self.queue.waiting();
        if waiting > 0 {
            parts.push(format!("{waiting} {}", s::MORE_WAITING));
        }
        v_flex()
            .child(head)
            .child(div().pt(u(4.0)).child(bar("run-progress", frac, ACCENT, cx)))
            .child(div().pt(u(2.0)).child(muted(parts.join(" · "))))
    }

    /// The log that belongs in the strip: of the encode that runs, or of the last that ended.
    fn log_lines(&self) -> &[String] {
        match (&self.run, &self.last) {
            (Some(run), _) => &run.log,
            (None, Some(last)) => &last.log,
            _ => &[],
        }
    }

    /// The log of an encode that failed is open unless it was closed.
    pub(super) fn last_log_open(&self) -> bool {
        self.parts.last_log.unwrap_or(matches!(&self.last, Some(Last { report: Report::Failed { .. }, .. })))
    }

    pub(super) fn copy_log(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.log_lines().join("\n")));
        self.parts.copied_at = Some(Instant::now());
    }

    fn log_box(&mut self, frame: Frame, _: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let lines = self.log_lines().len();
        if lines == 0 {
            self.parts.log_lines = 0;
            return None;
        }
        let running = self.run.is_some();
        let open = if running { self.parts.run_log } else { self.last_log_open() };
        let part = if running { Folded::RunLog } else { Folded::LastLog };
        let id = if running { "log-run" } else { "log-last" };
        let head = fold(id, s::LOG, T_CAPTION, MUTED, open).on_click(on(cx, move || Action::Fold(part)));
        if !open {
            self.parts.log_lines = 0;
            return Some(v_flex().child(head));
        }
        // It follows the end while the end is in sight, as a terminal does.
        let log = &self.parts.log;
        if self.parts.log_lines == 0 || (lines > self.parts.log_lines && log.is_scrolled_to_end() != Some(false)) {
            log.scroll_to_item(lines - 1, ScrollStrategy::Bottom);
        }
        self.parts.log_lines = lines;
        // A quarter of the window at most, so a small window or large text never leaves the editor without room.
        let most = (frame.height * 0.25).clamp(48.0, 150.0);
        // The box shows a few lines in small type; the copy is all of it, to read or send somewhere else.
        let copied = self.parts.copied_at.is_some_and(|at| at.elapsed() < COPIED_FOR);
        let copy =
            pill("copy-log", if copied { (Glyph::Check, s::LOG_COPIED) } else { (Glyph::Copy, s::COPY_LOG) }, Kind::Soft, T_CAPTION, cx)
                .tooltip(s::COPY_LOG_TIP)
                .on_click(on(cx, || Action::CopyLog));
        let list = uniform_list(
            "log-lines",
            lines,
            cx.processor(|app: &mut Stiva, range: std::ops::Range<usize>, _, _| {
                let lines = app.log_lines().get(range.clone()).unwrap_or_default();
                let line = |(n, l): (usize, &String)| {
                    div().h(u(LOG_ROW)).whitespace_nowrap().child(SelectableText::new(n, l.clone()).in_paint_order())
                };
                range.zip(lines).map(line).collect()
            }),
        )
        .size_full()
        .track_scroll(&self.parts.log);
        Some(
            v_flex().child(head).child(folded(
                v_flex().items_start().child(copy).child(
                    div()
                        .relative()
                        .w_full()
                        .h(u((lines as f32 * 16.0).min(most)))
                        .overflow_hidden()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(u(T_SMALL))
                        .text_color(col(MUTED))
                        .line_height(u(LOG_ROW))
                        .child(list)
                        .vertical_scrollbar(&self.parts.log),
                ),
            )),
        )
    }

    /// What a click just did.
    fn toast_line(&self, cx: &Context<Self>) -> Option<Div> {
        let t = self.toast.as_ref()?;
        let view = t.view_queue && self.page == Page::Editor;
        let row = h_flex()
            .items_start()
            .gap(u(8.0))
            .child(level(say(t.title.clone(), T_BODY, if t.warn { WARN } else { SUCCESS })))
            .child(clipped("toast-detail", t.detail.clone(), MUTED))
            .when(view, |r| {
                r.child(button("view-queue", (Glyph::ListVideo, s::VIEW_QUEUE), Kind::Soft, cx).on_click(on(cx, || Action::ShowQueue)))
            });
        Some(self.line_end(row, view, close("dismiss-toast", s::DISMISS).on_click(on(cx, || Action::DismissToast))))
    }

    /// One line that gives back what was just taken away.
    fn undo_line(&self, cx: &Context<Self>) -> Option<Div> {
        let row = h_flex()
            .items_start()
            .gap(u(8.0))
            .child(clipped("undo-text", self.undo_text()?, MUTED))
            .child(button("undo", (Glyph::Undo2, s::UNDO), Kind::Soft, cx).on_click(on(cx, || Action::Undo)));
        Some(self.line_end(row, true, close("dismiss-undo", s::DISMISS).on_click(on(cx, || Action::DismissUndo))))
    }

    /// Ends a line with the "x" that closes it, level with the button before it when there is one.
    fn line_end(&self, row: Div, beside_button: bool, x: impl IntoElement) -> Div {
        row.child(h_flex().h(u(if beside_button { 34.25 } else { ROW })).child(x))
    }

    /// Where the files go, at the left; the action of the window at the bottom right, where the eye ends up. Built in
    /// the order it is read, so the keyboard reaches the path and its choices before the button that starts the work.
    fn destination_bar(&self, cx: &Context<Self>) -> Div {
        let paused = self.run.as_ref().map(Run::is_paused);
        let waiting = self.queue.waiting();
        let file_open = matches!(self.src, Src::Ready(_));
        // Says which files the button takes: the one in the window and the ones that wait.
        let encode = match (file_open, waiting) {
            (true, w) if w > 0 => format!("{} {w} {}", s::ENCODE_THIS_AND, s::ENCODE_WAITING),
            (false, w) if w > 1 => format!("{} {w} files", s::ENCODE),
            _ => s::ENCODE.to_string(),
        };
        let next = self.dest_mode_next();
        let path = self.out_dir_for_display().display().to_string();
        let row = h_flex()
            .items_start()
            .gap(u(8.0))
            .h(u(40.0))
            // Where the file goes, as one group on the left: the path and what to do with it. The path is cut at its
            // end when there is no room for all of it.
            .child(level(muted(s::SAVE_TO)).flex_shrink_0())
            .child(whole_on_hover(
                h_flex().h(u(ROW)).min_w(u(80.0)).child(say(path.clone(), T_CAPTION, TEXT).min_w_0().truncate()),
                "destination",
                path,
                T_CAPTION,
            ))
            .child(
                only_if(!next, button("change-folder", (Glyph::FolderPen, s::CHANGE), Kind::Soft, cx), Kind::Soft)
                    .on_click(on(cx, || Action::PickOutFolder)),
            )
            .child(
                check("next-to-source", s::NEXT_TO_SOURCE, s::NEXT_TO_SOURCE, next, true)
                    .flex_shrink_0()
                    .h(u(34.25))
                    .on_click(on(cx, move || Action::NextToSource(!next))),
            )
            .child(div().flex_1())
            // Next to the action of the window: the file in it goes into the queue instead, and the next one can be set up.
            .when(self.page == Page::Editor, |r| {
                r.child(
                    only_if(file_open, button("add-to-queue", (Glyph::ListPlus, s::ADD_TO_QUEUE), Kind::Soft, cx), Kind::Soft)
                        .tooltip(if file_open { s::TIP_ADD } else { s::TIP_ADD_DISABLED })
                        .on_click(on(cx, || Action::AddToQueue)),
                )
            });
        // While a file is being encoded, Stop and then Pause. Pause takes the corner where Encode was, so a second click
        // on the same spot pauses, which can be undone, and never throws the work away.
        match paused {
            Some(paused) => {
                let (face, tip) = if paused { ((Glyph::Play, s::RESUME), s::TIP_RESUME) } else { ((Glyph::Pause, s::PAUSE), s::TIP_PAUSE) };
                row.child(
                    pill("stop", (Glyph::Square, s::STOP), Kind::Soft, T_TITLE, cx)
                        .tooltip(s::TIP_STOP)
                        .on_click(on(cx, || Action::AskStop)),
                )
                .child(
                    pill("pause", face, Kind::Primary, T_TITLE, cx)
                        .tooltip(tip)
                        .on_click(on(cx, move || if paused { Action::Resume } else { Action::Pause })),
                )
            }
            None => row.child(
                only_if(self.can_encode(), pill("encode", (Glyph::Film, encode), Kind::Primary, T_TITLE, cx), Kind::Primary)
                    .tooltip(s::TIP_ENCODE)
                    .on_click(on(cx, || Action::Encode)),
            ),
        }
    }
}
