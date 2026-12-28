//! The questions the window asks: each over everything else, with the safe answer first and the one that throws
//! something away red and last.

use super::source::file_name;
use super::{Action, on};
use crate::after::WhenDone;
use crate::app::Stiva;
use crate::controls::{amber, button, muted, only_if, strong};
use crate::icons::Glyph;
use crate::skin::{Face, Kind, LINE, PANEL, T_TITLE, col, drop_zone, u};
use crate::strings as s;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, BoxShadow, Context, Div, Role, SharedString, Stateful, Window, div, px};

/// The questions there can be, the one in front last.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Question {
    /// The file to write is already there.
    Exists,
    Stop,
    /// The seconds before a sleep or a shutdown, in which it can still be called off.
    Power,
    PresetName,
    PresetDelete,
    Quit,
}

impl Question {
    const ALL: [Question; 6] =
        [Question::Exists, Question::Stop, Question::Power, Question::PresetName, Question::PresetDelete, Question::Quit];

    /// What Escape answers. Quitting wants one of its two buttons.
    pub fn no(self) -> Option<Action> {
        match self {
            Question::Exists => Some(Action::AskCancel),
            Question::Stop => Some(Action::KeepEncoding),
            Question::Power => Some(Action::CancelPower),
            Question::PresetName => Some(Action::CloseSaveAs),
            Question::PresetDelete => Some(Action::KeepPreset),
            Question::Quit => None,
        }
    }
}

impl Stiva {
    fn asks(&self, q: Question) -> bool {
        match q {
            Question::Exists => self.ask.is_some_and(|id| self.queue.get(id).is_some()),
            // The encode may end while the question is open: then there is nothing left to stop.
            Question::Stop => self.confirm_stop && self.run.is_some(),
            Question::Power => self.power.is_some(),
            Question::PresetName => self.preset_name.is_some(),
            Question::PresetDelete => self.preset_delete.is_some(),
            Question::Quit => self.confirm_quit,
        }
    }

    /// The question in front of the others.
    pub(super) fn question(&self) -> Option<Question> {
        Question::ALL.into_iter().rev().find(|q| self.asks(*q))
    }

    /// Gives the keyboard to a question when it opens, and back to the window when it closes.
    pub(super) fn focus_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm_stop &= self.run.is_some();
        let now = self.question();
        if now == self.parts.asked {
            return;
        }
        self.parts.asked = now;
        cx.defer_in(window, |app, window, cx| app.take_keyboard(window, cx));
    }

    /// Gives the keyboard back from whatever control has it: to the question that is open, or to the window.
    pub(super) fn take_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.question() {
            Some(Question::PresetName) => self.parts.preset_name.clone().update(cx, |field, cx| field.focus(window, cx)),
            Some(_) => self.parts.question.clone().focus(window, cx),
            None => self.parts.focus.clone().focus(window, cx),
        }
    }

    pub(super) fn questions(&self, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let q = self.question()?;
        let (width, title, body, answers) = self.question_parts(q, cx)?;
        let sheet = v_flex()
            .id("sheet")
            .role(Role::Dialog)
            .aria_label(title.clone())
            .w(u(width + 14.0))
            .p(u(6.0))
            .rounded(px(10.0))
            .bg(col(PANEL))
            .border_1()
            .border_color(col(LINE))
            .shadow(vec![BoxShadow::new(px(6.0), px(10.0), col(0).opacity(0.4)).blur_radius(px(16.0))])
            .child(strong(title, T_TITLE))
            .children(body)
            .child(h_flex().pt(u(18.0)).gap(u(8.0)).children(answers));
        Some(
            // Files are taken while a question is open too, as they are everywhere else.
            drop_zone(div().id("over-the-window"), super::dropped(cx))
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(col(0).opacity(100.0 / 255.0))
                .child(sheet.focus_trap("question", &self.parts.question)),
        )
    }

    /// Width, title, text and answers of a question.
    fn question_parts(&self, q: Question, cx: &Context<Self>) -> Option<(f32, SharedString, Vec<AnyElement>, Vec<AnyElement>)> {
        let first = |face: Face, a: fn() -> Action| button("answer-safe", face, Kind::Primary, cx).on_click(on(cx, a)).into_any_element();
        let other =
            |id: &'static str, face: Face, a: fn() -> Action| button(id, face, Kind::Soft, cx).on_click(on(cx, a)).into_any_element();
        let red = |glyph, text: &'static str, a: fn() -> Action| {
            button("answer-red", (glyph, text), Kind::Danger, cx).on_click(on(cx, a)).into_any_element()
        };
        let line = |id: &'static str, top: f32, text: String| div().pt(u(top)).child(muted(text).id(id)).into_any_element();
        Some(match q {
            Question::Exists => {
                let out = self.ask.and_then(|id| self.queue.get(id))?.job.out.display().to_string();
                let answers = vec![
                    first((Glyph::CopyPlus, s::ASK_RENAME).into(), || Action::AskRename),
                    other("answer-skip", (Glyph::SkipForward, s::ASK_CANCEL).into(), || Action::AskCancel),
                    red(Glyph::Replace, s::ASK_OVERWRITE, || Action::AskOverwrite),
                ];
                (380.0, s::ASK_TITLE.into(), vec![line("path", 10.0, out)], answers)
            }
            Question::Stop => {
                let mut body = vec![line("file", 10.0, format!("{} {}", s::STOP_BODY, file_name(&self.run.as_ref()?.job.out)))];
                let waiting = self.queue.waiting();
                if waiting > 0 {
                    body.push(line("waiting", 6.0, format!("{waiting} {}", s::STOP_WAITING)));
                }
                let answers = vec![first(s::QUIT_KEEP.into(), || Action::KeepEncoding), red(Glyph::Square, s::STOP_YES, || Action::Stop)];
                (380.0, s::STOP_TITLE.into(), body, answers)
            }
            Question::Power => {
                let (what, left) = self.power_left()?;
                let (title, glyph, now) = match what {
                    WhenDone::Shutdown => (s::POWER_SHUTDOWN, Glyph::Power, s::POWER_NOW_SHUTDOWN),
                    _ => (s::POWER_SLEEP, Glyph::Moon, s::POWER_NOW_SLEEP),
                };
                let answers = vec![
                    first(s::POWER_CANCEL.into(), || Action::CancelPower),
                    other("answer-now", (glyph, now).into(), || Action::PowerNow),
                ];
                (340.0, format!("{title} {left} s").into(), vec![line("power", 10.0, s::POWER_BODY.into())], answers)
            }
            Question::PresetName => {
                let name = self.preset_name.as_deref()?;
                let error = self.preset_error(name);
                let replaces = self.user_presets.iter().any(|p| p.name.eq_ignore_ascii_case(name.trim()));
                let said = error.clone().or(replaces.then(|| s::PRESET_REPLACES.to_string()));
                let mut body =
                    vec![div().pt(u(14.0)).child(self.parts.field(&self.parts.preset_name, s::PRESET_NAME_HINT, 380.0)).into_any_element()];
                body.extend(said.map(|t| div().pt(u(10.0)).child(amber(t)).into_any_element()));
                let answers = vec![
                    only_if(error.is_none(), button("answer-safe", (Glyph::Save, s::PRESET_SAVE), Kind::Primary, cx), Kind::Primary)
                        .on_click(on(cx, || Action::SaveAs))
                        .into_any_element(),
                    button("answer-cancel", s::CANCEL, Kind::Ghost, cx).on_click(on(cx, || Action::CloseSaveAs)).into_any_element(),
                ];
                (380.0, s::PRESET_SAVE_TITLE.into(), body, answers)
            }
            Question::PresetDelete => {
                let name = self.preset_delete.clone()?;
                let answers = vec![
                    first(s::PRESET_DELETE_NO.into(), || Action::KeepPreset),
                    red(Glyph::Trash, s::PRESET_DELETE_YES, || Action::DeletePreset),
                ];
                (380.0, s::PRESET_DELETE_TITLE.into(), vec![line("preset", 10.0, name)], answers)
            }
            Question::Quit => {
                let answers = vec![
                    first((Glyph::LogOut, s::QUIT_STOP).into(), || Action::Quit),
                    other("answer-keep", s::QUIT_KEEP.into(), || Action::KeepRunning),
                ];
                (380.0, s::QUIT_TITLE.into(), vec![line("quit", 10.0, s::QUIT_BODY.into())], answers)
            }
        })
    }
}
