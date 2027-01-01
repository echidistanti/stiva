//! Everything that is drawn, one file for each region of the window. The state lives in `app`; the regions read it, and
//! what the user does comes back as an `Action`, carried out here.

mod bottom;
mod dialogs;
mod number;
mod queue;
mod settings;
mod setup;
mod source;
mod top;

use crate::app::{self, Page, QueueTab, Src, Stiva};
use crate::controls;
use crate::look::{Accent, Mode};
use crate::model::{Container, EncodeSettings};
use crate::platform;
use crate::queue::State;
use crate::skin::{self, BG, T_BODY, TEXT, col, u};
use crate::strings as s;
use gpui_kit::component::{
    TitleBar, h_flex,
    input::{Copy, Cut, InputEvent, InputState, Paste},
    scroll::ScrollableElement as _,
    slider::{SliderEvent, SliderState},
    v_flex, window_paddings,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, Entity, EntityId, ExternalPaths, FocusHandle, KeyBinding, KeyDownEvent, Pixels, ScrollHandle, Subscription,
    Task, UniformListScrollHandle, Window, actions, div, linear_color_stop, linear_gradient, point, px,
};
use number::Num;
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How long "Copy log" says "Copied".
pub const COPIED_FOR: Duration = Duration::from_secs(2);
/// From this width of the work area the file and the settings sit side by side.
const WIDE_AT: f32 = 960.0;
/// The margin around the work area.
const MARGIN: f32 = 16.0;
/// Heights of the two bars at the top: the title, and the one with the pages and its rule.
const TITLE: f32 = 34.0;
const TOP_BAR: f32 = 61.0;

actions!(stiva, [OpenFiles, EncodeNow, ToggleOptions, PasteFiles, Larger, Smaller, NormalSize, Dismiss, StepUp, StepDown]);

/// A key together with Ctrl on Windows and Linux, with Command on macOS.
macro_rules! main_key {
    ($key:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $key) } else { concat!("ctrl-", $key) }
    };
}

/// The shortcuts, bound after the ones of the library. A field that has the focus takes what it uses first: Ctrl+V, Escape.
fn keys() -> Vec<KeyBinding> {
    let here = Some("Stiva");
    vec![
        KeyBinding::new(main_key!("o"), OpenFiles, here),
        KeyBinding::new(main_key!("enter"), EncodeNow, here),
        // A field would keep this one for itself, and do nothing with it.
        KeyBinding::new(main_key!("enter"), EncodeNow, Some("Stiva > Input")),
        KeyBinding::new(main_key!(","), ToggleOptions, here),
        KeyBinding::new(main_key!("v"), PasteFiles, here),
        KeyBinding::new(main_key!("="), Larger, here),
        KeyBinding::new(main_key!("+"), Larger, here),
        KeyBinding::new(main_key!("-"), Smaller, here),
        KeyBinding::new(main_key!("0"), NormalSize, here),
        KeyBinding::new("escape", Dismiss, here),
        // A number being typed goes up and down by one step.
        KeyBinding::new("up", StepUp, Some("Number > Input")),
        KeyBinding::new("down", StepDown, Some("Number > Input")),
        // The fields have these already, but a menu shows the last key bound to an action, and that would be Shift+Insert.
        KeyBinding::new(main_key!("x"), Cut, Some("Input")),
        KeyBinding::new(main_key!("c"), Copy, Some("Input")),
        KeyBinding::new(main_key!("v"), Paste, Some("Input")),
    ]
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(keys());
}

pub enum Action {
    OpenPicker,
    CloseSource,
    AddToQueue,
    Encode,
    /// Stop was pressed: ask before the unfinished file is thrown away.
    AskStop,
    Stop,
    KeepEncoding,
    Pause,
    Resume,
    ShowEditor,
    ShowQueue,
    ShowTab(QueueTab),
    ShowSettings(app::Tab),
    ToggleOptions,
    /// Stops the download of ffmpeg at its next chunk.
    CancelDownload,
    RemoveItem(u64),
    RetryItem(u64),
    /// Opens or closes a job on the queue page, to show the tracks it keeps.
    ToggleItem(u64),
    ClearFinished,
    ApplyPreset(String),
    ToggleCustomize,
    SavePreset,
    OpenSaveAs,
    SaveAs,
    CloseSaveAs,
    AskDelete,
    DeletePreset,
    KeepPreset,
    ExportPreset,
    ImportPreset,
    PickOutFolder,
    NextToSource(bool),
    /// Gives every file still waiting the settings of this preset.
    ChangeQueuePreset(String),
    PickToolsDir,
    UseDownloaded,
    /// Use the ffmpeg and ffprobe in this folder, which the system has.
    #[cfg(not(windows))]
    UseToolsDir(PathBuf),
    Redownload,
    RetrySetup,
    Dismiss,
    OpenFile(PathBuf),
    Reveal(PathBuf),
    AskOverwrite,
    AskRename,
    AskCancel,
    Undo,
    DismissUndo,
    DismissRefused,
    DismissToast,
    CancelPower,
    PowerNow,
    SetContainer(Container),
    KeepAudio(usize, bool),
    KeepSubtitle(usize, bool),
    FlipNoCommentary,
    FlipForcedOnly,
    /// Chooses again the tracks of the files waiting, with the track rules.
    ApplyTrackRules,
    Fold(Folded),
    CopyLog,
    Zoom(f32),
    Look(Mode),
    Tint(Accent),
    Quit,
    KeepRunning,
}

/// The parts of the window that fold away and are not remembered.
#[derive(Clone, Copy, PartialEq)]
pub enum Folded {
    /// Why a file could not be read.
    Details,
    /// The tracks and the range of the file, in a narrow window.
    Tracks,
    /// The log of the encode that runs, and the one of the last that ended.
    RunLog,
    LastLog,
}

/// What only the window needs and the settings do not know.
pub struct Parts {
    /// Has the keyboard while no control does, so the shortcuts work from anywhere.
    pub focus: FocusHandle,
    /// Has the keyboard while a question is open, and keeps Tab inside it.
    pub question: FocusHandle,
    /// The question that was open when the window was drawn last.
    asked: Option<dialogs::Question>,
    pub start: Entity<InputState>,
    pub end: Entity<InputState>,
    pub extra: Entity<InputState>,
    pub filter: Entity<InputState>,
    pub audio_langs: Entity<InputState>,
    pub sub_langs: Entity<InputState>,
    pub preset_name: Entity<InputState>,
    /// The field that stands in for a number while it is typed, and which number that is.
    pub typing: Entity<InputState>,
    pub number: Option<Num>,
    /// The focus of each number, in the order of `Num::ALL`: reached with Tab, it opens to be typed.
    boxes: Vec<FocusHandle>,
    /// What the settings said for the first six fields when they were compared last.
    told: [String; 6],
    /// The field that had the keyboard when the window was drawn last.
    lit: Option<EntityId>,
    /// The number being dragged, its value before it is rounded and the place of the pointer, as they were last.
    drag: Option<(Num, f64, Pixels)>,
    pub quality: Entity<SliderState>,
    pub grain: Entity<SliderState>,
    pub gain: Entity<SliderState>,
    pub scroll: ScrollHandle,
    /// Where the Customize row was drawn, to bring it to the top when it opens.
    customize_at: Rc<Cell<Pixels>>,
    pub log: UniformListScrollHandle,
    /// Lines the log had when it was drawn last: it follows the end only when there are more.
    log_lines: usize,
    pub details: bool,
    pub tracks: bool,
    pub run_log: bool,
    pub last_log: Option<bool>,
    pub copied_at: Option<Instant>,
    /// Files are held over the window.
    files_over: bool,
    /// The next wake-up, when something depends on the time alone. Dropped with every change and set again.
    pub tick: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Parts {
    pub fn new(window: &mut Window, cx: &mut Context<Stiva>) -> Parts {
        let field =
            |hint: &'static str, window: &mut Window, cx: &mut Context<Stiva>| cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let start = field("0:00", window, cx);
        let end = field("", window, cx);
        let extra = field(s::EXTRA_VIDEO_EXAMPLE, window, cx);
        let filter = field("eq=brightness=0.05", window, cx);
        let audio_langs = field(s::TRACKS_LANGS_HINT, window, cx);
        let sub_langs = field(s::TRACKS_LANGS_HINT, window, cx);
        let preset_name = field(s::PRESET_NAME_HINT, window, cx);
        let typing = field("", window, cx);
        let quality = cx.new(|_| SliderState::new().min(0.0).max(51.0).step(1.0));
        let grain = cx.new(|_| SliderState::new().min(0.0).max(50.0).step(1.0));
        let gain = cx.new(|_| SliderState::new().min(-20.0).max(20.0).step(0.1));
        let mut subs = vec![
            cx.subscribe_in(&start, window, |app, from, e: &InputEvent, window, cx| {
                let text = from.read(cx).value().to_string();
                app.typed(e, window, cx, |app| {
                    if let Src::Ready(src) = &mut app.src {
                        src.start = text;
                    }
                });
            }),
            cx.subscribe_in(&end, window, |app, from, e: &InputEvent, window, cx| {
                let text = from.read(cx).value().to_string();
                app.typed(e, window, cx, |app| {
                    if let Src::Ready(src) = &mut app.src {
                        src.end = text;
                    }
                });
            }),
            cx.subscribe_in(&extra, window, |app, from, e: &InputEvent, window, cx| {
                let text = from.read(cx).value().to_string();
                app.typed(e, window, cx, |app| app.change(|enc| enc.extra_video = text));
            }),
            cx.subscribe_in(&filter, window, |app, from, e: &InputEvent, window, cx| {
                let text = from.read(cx).value().to_string();
                app.typed(e, window, cx, |app| app.change(|enc| enc.filters.custom = text));
            }),
            cx.subscribe_in(&audio_langs, window, |app, from, e: &InputEvent, window, cx| {
                let text = from.read(cx).value().to_string();
                app.typed(e, window, cx, |app| {
                    app.set.tracks.audio_langs = text;
                    app.track_rules_changed();
                });
            }),
            cx.subscribe_in(&sub_langs, window, |app, from, e: &InputEvent, window, cx| {
                let text = from.read(cx).value().to_string();
                app.typed(e, window, cx, |app| {
                    app.set.tracks.sub_langs = text;
                    app.track_rules_changed();
                });
            }),
            cx.subscribe_in(&preset_name, window, |app, from, e: &InputEvent, window, cx| match e {
                InputEvent::Change if app.preset_name.is_some() => {
                    app.preset_name = Some(from.read(cx).value().to_string());
                    app.settle(window, cx);
                }
                InputEvent::PressEnter { .. } => app.act(Action::SaveAs, window, cx),
                _ => {}
            }),
            cx.subscribe_in(&typing, window, Stiva::number_typed),
        ];
        for (slider, num) in [(&quality, Num::Quality), (&grain, Num::Grain), (&gain, Num::Gain)] {
            subs.push(cx.subscribe_in(slider, window, move |app, _, e: &SliderEvent, window, cx| {
                if let SliderEvent::Change(v) = e {
                    app.set_number(num, f64::from(v.end()), window, cx);
                }
            }));
        }
        subs.push(cx.observe_window_bounds(window, |app, window, cx| {
            app.track_window(window, cx);
            app.settle(window, cx);
        }));
        subs.push(cx.observe_window_activation(window, |app, window, cx| {
            app.focused = window.is_window_active();
            cx.notify();
        }));
        let boxes: Vec<_> = Num::ALL.iter().map(|_| cx.focus_handle()).collect();
        for (num, focus) in Num::ALL.into_iter().zip(&boxes) {
            subs.push(cx.on_focus(focus, window, move |app, window, cx| {
                if window.last_input_was_keyboard() {
                    app.type_number(num, window, cx);
                }
            }));
        }
        // Whatever ends the program: the system closing the session or the Dock, with the window still there, or the
        // window going away without a question. `leaving` does its work once.
        subs.push(cx.on_app_quit(|app, _| {
            app.leaving();
            async {}
        }));
        subs.push(cx.on_release(|app, _| app.leaving()));
        // What had the keyboard is gone from the window: the shortcuts keep working.
        subs.push(cx.on_focus_lost(window, |app, window, cx| app.parts.focus.clone().focus(window, cx)));
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Parts {
            focus,
            question: cx.focus_handle(),
            asked: None,
            start,
            end,
            extra,
            filter,
            audio_langs,
            sub_langs,
            preset_name,
            typing,
            number: None,
            boxes,
            told: Default::default(),
            lit: None,
            drag: None,
            quality,
            grain,
            gain,
            scroll: ScrollHandle::new(),
            customize_at: Rc::default(),
            log: UniformListScrollHandle::new(),
            log_lines: 0,
            details: false,
            tracks: false,
            run_log: false,
            last_log: None,
            copied_at: None,
            files_over: false,
            tick: None,
            _subscriptions: subs,
        }
    }

    /// The text field that has the keyboard.
    fn typing_in(&self, window: &Window, cx: &App) -> Option<EntityId> {
        use gpui_kit::Focusable as _;
        [&self.start, &self.end, &self.extra, &self.filter, &self.audio_langs, &self.sub_langs, &self.preset_name, &self.typing]
            .into_iter()
            .find(|f| f.read(cx).focus_handle(cx).is_focused(window))
            .map(|f| f.entity_id())
    }

    fn field(&self, state: &Entity<InputState>, name: &'static str, width: f32) -> gpui_kit::Div {
        controls::field(state, name, width, self.lit == Some(state.entity_id()))
    }
}

/// Whether the text of a field gives way to `want`, what the settings say; `told` is what they said the time before. The
/// one being typed in is ahead of them while an accent is on its way, and changes only when they did.
fn stale(shown: &str, want: &str, told: &str, typed: bool) -> bool {
    // The settings drop the spaces around a filter; the field keeps them while it is typed.
    shown.trim() != want.trim() && (!typed || want != told)
}

/// The size of the window as it is seen, in points of the text size in use.
#[derive(Clone, Copy)]
struct Frame {
    width: f32,
    height: f32,
}

impl Frame {
    fn of(window: &Window, zoom: f32) -> Frame {
        let (all, around) = (window.viewport_size(), window_paddings(window));
        Frame {
            width: (all.width - around.left - around.right).as_f32() / zoom,
            height: (all.height - around.top - around.bottom).as_f32() / zoom,
        }
    }

    /// The room between the margins of the work area.
    fn work(&self) -> f32 {
        self.width - MARGIN * 2.0
    }

    fn wide(&self) -> bool {
        self.work() >= WIDE_AT
    }
}

/// The click that carries out what `make` gives. The card under a button does not get the click too.
fn on(cx: &Context<Stiva>, make: impl Fn() -> Action + 'static) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |app: &mut Stiva, _: &ClickEvent, window, cx| {
        cx.stop_propagation();
        app.act(make(), window, cx);
    })
}

/// What happens to the files let go on the window, or on something that lies over it.
fn dropped(cx: &Context<Stiva>) -> impl Fn(Vec<PathBuf>, &mut Window, &mut App) + 'static {
    let app = cx.weak_entity();
    move |files, window, cx| {
        let _ = app.update(cx, |app, cx| {
            app.parts.files_over = false;
            app.accept_files(files);
            app.settle(window, cx);
        });
    }
}

/// The same for one line of a list: `make` gets its place.
fn picked(cx: &Context<Stiva>, make: impl Fn(usize) -> Action + 'static) -> impl Fn(usize, &mut Window, &mut App) + 'static {
    let app = cx.weak_entity();
    move |n, window, cx| {
        let _ = app.update(cx, |app, cx| app.act(make(n), window, cx));
    }
}

impl Stiva {
    /// Something was typed in a field: `take` keeps it.
    fn typed(&mut self, e: &InputEvent, window: &mut Window, cx: &mut Context<Self>, take: impl FnOnce(&mut Stiva)) {
        match e {
            InputEvent::Change => {
                take(self);
                self.settle(window, cx);
            }
            // Enter ends the typing, and the shortcuts work again.
            InputEvent::PressEnter { .. } => self.parts.focus.clone().focus(window, cx),
            _ => {}
        }
    }

    /// Changes the settings in the window, and fixes the combinations that cannot be.
    fn change(&mut self, edit: impl FnOnce(&mut EncodeSettings)) {
        let before = self.set.encode.clone();
        edit(&mut self.set.encode);
        self.after_settings_edit(&before);
    }

    /// The same as the click handler of a list or a checkbox: `edit` gets the settings and the place in the list.
    fn edits(
        &self,
        cx: &Context<Self>,
        edit: impl Fn(&mut EncodeSettings, usize) + 'static,
    ) -> impl Fn(usize, &mut Window, &mut App) + 'static {
        let app = cx.weak_entity();
        move |n, window, cx| {
            let _ = app.update(cx, |app, cx| {
                app.change(|enc| edit(enc, n));
                app.settle(window, cx);
            });
        }
    }

    /// The click of a checkbox that turns one setting on or off.
    fn flips(
        &self,
        cx: &Context<Self>,
        edit: impl Fn(&mut EncodeSettings) + 'static,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |app: &mut Stiva, _: &ClickEvent, window, cx| {
            app.change(&edit);
            app.settle(window, cx);
        })
    }

    pub fn act(&mut self, a: Action, window: &mut Window, cx: &mut Context<Self>) {
        self.handle(a, window, cx);
        self.settle(window, cx);
    }

    fn handle(&mut self, a: Action, window: &mut Window, cx: &mut Context<Self>) {
        match a {
            Action::OpenPicker => self.open_picker(cx),
            Action::CloseSource => self.close_source(),
            Action::AddToQueue => {
                self.add_current(false);
            }
            Action::Encode => {
                // The work goes on in the queue, so that is what the window shows from here.
                if self.encode() {
                    self.page = Page::Queue;
                    self.qtab = QueueTab::Queued;
                }
            }
            Action::ToggleItem(id) => {
                if !self.expanded.remove(&id) {
                    self.expanded.insert(id);
                }
            }
            Action::AskStop => self.confirm_stop = true,
            Action::Stop => {
                self.confirm_stop = false;
                self.stop();
            }
            Action::KeepEncoding => self.confirm_stop = false,
            Action::Pause => self.pause(),
            Action::Resume => self.resume(),
            Action::ShowEditor => self.page = Page::Editor,
            Action::CancelDownload => crate::deps::CANCEL.store(true, std::sync::atomic::Ordering::Relaxed),
            Action::ShowQueue => {
                self.page = Page::Queue;
                self.toast = None;
            }
            Action::ShowTab(tab) => self.qtab = tab,
            Action::ShowSettings(tab) => self.tab = tab,
            Action::ToggleOptions => self.show_options = !self.show_options,
            Action::RemoveItem(id) => self.remove_item(id),
            Action::RetryItem(id) => {
                self.queue.retry(id);
                self.queue_save();
                self.qtab = QueueTab::Queued;
            }
            Action::ClearFinished => self.clear_finished(),
            Action::Undo => self.undo(),
            Action::DismissUndo => self.undo = None,
            Action::DismissRefused => self.refused.clear(),
            Action::DismissToast => self.toast = None,
            Action::CancelPower => self.power = None,
            Action::PowerNow => {
                if let Some(p) = &mut self.power {
                    p.at = Instant::now();
                }
            }
            Action::SetContainer(c) => self.change(|enc| enc.container = c),
            Action::KeepAudio(n, on) => {
                if let Src::Ready(src) = &mut self.src {
                    src.audio_on[n] = on;
                }
            }
            Action::KeepSubtitle(n, on) => {
                if let Src::Ready(src) = &mut self.src {
                    src.subs_on[n] = on;
                }
            }
            Action::FlipNoCommentary => {
                self.set.tracks.no_commentary = !self.set.tracks.no_commentary;
                self.track_rules_changed();
            }
            Action::FlipForcedOnly => {
                self.set.tracks.forced_only = !self.set.tracks.forced_only;
                self.track_rules_changed();
            }
            Action::ApplyTrackRules => self.apply_track_rules(),
            Action::ApplyPreset(name) => self.apply_preset(&name),
            Action::ToggleCustomize => {
                self.set.customize = !self.set.customize;
                self.mark_dirty();
                // Opened under a tall grid, the settings would be below the fold: bring them up to the top.
                if self.set.customize {
                    let scroll = &self.parts.scroll;
                    let up = self.parts.customize_at.get() - scroll.bounds().top();
                    scroll.set_offset(point(px(0.0), scroll.offset().y - up));
                }
            }
            Action::SavePreset => self.save_preset_over(),
            Action::OpenSaveAs => {
                let name = self.set.preset.clone().filter(|n| !self.is_builtin(n)).unwrap_or_default();
                self.parts.preset_name.update(cx, |field, cx| field.set_value(name.clone(), window, cx));
                self.preset_name = Some(name);
            }
            Action::SaveAs => {
                if let Some(name) = self.preset_name.clone().filter(|n| self.preset_error(n).is_none()) {
                    match self.save_preset_as(&name) {
                        Ok(()) => self.preset_name = None,
                        Err(e) => self.note = Some(e),
                    }
                }
            }
            Action::CloseSaveAs => self.preset_name = None,
            Action::AskDelete => self.preset_delete = self.set.preset.clone().filter(|n| !self.is_builtin(n)),
            Action::DeletePreset => {
                if let Some(name) = self.preset_delete.take() {
                    self.delete_preset(&name);
                }
            }
            Action::KeepPreset => self.preset_delete = None,
            Action::ExportPreset => self.export_preset(cx),
            Action::ImportPreset => self.import_preset(cx),
            Action::PickOutFolder => self.pick_folder(Some(self.set.out_dir()), app::Msg::PickedFolder, cx),
            Action::NextToSource(next) => {
                self.set.dest_mode = if next { crate::settings::DestMode::NextToSource } else { crate::settings::DestMode::Folder };
                self.mark_dirty();
            }
            Action::ChangeQueuePreset(name) => self.change_waiting_preset(&name),
            Action::PickToolsDir => self.pick_folder(self.set.ffmpeg_dir.clone(), app::Msg::PickedToolsDir, cx),
            Action::UseDownloaded => {
                self.set.ffmpeg_dir = None;
                self.mark_dirty();
                self.start_setup(false);
            }
            #[cfg(not(windows))]
            Action::UseToolsDir(dir) => {
                self.set.ffmpeg_dir = Some(dir);
                self.mark_dirty();
                self.start_setup(false);
            }
            Action::Redownload => self.start_setup(true),
            Action::RetrySetup => self.start_setup(false),
            Action::Dismiss => self.last = None,
            Action::OpenFile(p) => app::open_path(&p),
            Action::Reveal(p) => app::reveal(&p),
            Action::AskOverwrite => {
                if let Some(id) = self.ask.take() {
                    self.launch(id);
                }
            }
            Action::AskRename => {
                if let Some(id) = self.ask.take() {
                    if let Some(item) = self.queue.get_mut(id) {
                        item.job.out = crate::settings::unique(&item.job.out);
                    }
                    self.launch(id);
                }
            }
            Action::AskCancel => {
                if let Some(id) = self.ask.take() {
                    if let Some(item) = self.queue.get_mut(id) {
                        item.state = State::Skipped(item.job.out.clone());
                        let name = item.job.out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        self.last = Some(app::Last { report: app::Report::Skipped(item.job.out.clone()), name, log: vec![] });
                    }
                    self.queue_save();
                    self.start_next();
                }
            }
            Action::Fold(part) => match part {
                Folded::Details => self.parts.details = !self.parts.details,
                Folded::Tracks => self.parts.tracks = !self.parts.tracks,
                Folded::RunLog => self.parts.run_log = !self.parts.run_log,
                Folded::LastLog => self.parts.last_log = Some(!self.last_log_open()),
            },
            Action::CopyLog => self.copy_log(cx),
            Action::Zoom(zoom) => self.set_zoom(zoom, window, cx),
            Action::Look(mode) => {
                self.set.mode = mode;
                self.mark_dirty();
                self.dress(cx);
            }
            Action::Tint(accent) => {
                self.set.accent = accent;
                self.mark_dirty();
                self.dress(cx);
            }
            Action::Quit => self.quit(),
            Action::KeepRunning => self.confirm_quit = false,
        }
    }

    /// Whether a shortcut may act: not while a question is open, nor before there is an ffmpeg.
    fn shortcuts_on(&self) -> bool {
        let question =
            self.ask.is_some() || self.confirm_quit || self.confirm_stop || self.preset_name.is_some() || self.preset_delete.is_some();
        !question && self.tools().is_some()
    }

    /// Escape: the question first, then the options, then the field being typed in.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(q) = self.question() {
            if let Some(no) = q.no() {
                self.act(no, window, cx);
            }
        } else if self.show_options && self.shortcuts_on() {
            self.act(Action::ToggleOptions, window, cx);
        } else if self.parts.typing_in(window, cx).is_some() {
            self.parts.focus.clone().focus(window, cx);
        }
    }

    /// Ctrl+V outside a field: the files copied in a file manager, or the paths in a text, open as a drop would.
    fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut files = skin::clipboard_files(cx);
        if files.is_empty() {
            let text = cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default();
            files = platform::pasted_paths(&text);
        }
        self.accept_files(files);
        self.settle(window, cx);
    }

    /// Space pauses and resumes, unless a control has the keyboard: there it presses the control.
    fn key_down(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let plain = e.keystroke.key == "space" && !e.keystroke.modifiers.modified();
        if plain && self.shortcuts_on() && self.parts.focus.is_focused(window) {
            if let Some(run) = &self.run {
                let a = if run.is_paused() { Action::Resume } else { Action::Pause };
                cx.stop_propagation();
                self.act(a, window, cx);
            }
        }
    }

    /// Brings the fields and the sliders to what the settings say, after something else than them changed it.
    fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (start, end, length) = match &self.src {
            Src::Ready(src) => {
                (src.start.clone(), src.end.clone(), src.info.duration.map(crate::probe::human_duration).unwrap_or_default())
            }
            _ => Default::default(),
        };
        let enc = &self.set.encode;
        let texts = [
            (&self.parts.start, start),
            (&self.parts.end, end),
            (&self.parts.extra, enc.extra_video.clone()),
            (&self.parts.filter, enc.filters.custom.clone()),
            (&self.parts.audio_langs, self.set.tracks.audio_langs.clone()),
            (&self.parts.sub_langs, self.set.tracks.sub_langs.clone()),
        ];
        let typing = self.parts.typing_in(window, cx);
        for ((field, want), told) in texts.into_iter().zip(&mut self.parts.told) {
            let typed = typing == Some(field.entity_id());
            field.update(cx, |field, cx| {
                if stale(&field.value(), &want, told, typed) {
                    field.set_value(want.clone(), window, cx);
                }
            });
            *told = want;
        }
        self.parts.end.update(cx, |field, cx| {
            if field.presentation().placeholder().as_ref() != length {
                field.set_placeholder(length, window, cx);
            }
        });
        let (low, high) = enc.video_codec.crf_range();
        let sliders = [
            (&self.parts.quality, low as f32, high as f32, enc.crf as f32),
            (&self.parts.grain, 0.0, 50.0, enc.film_grain as f32),
            (&self.parts.gain, -20.0, 20.0, enc.gain_db),
        ];
        for (slider, min, max, want) in sliders {
            slider.update(cx, |slider, cx| {
                if slider.min_value() != min || slider.max_value() != max {
                    slider.set_min(min, window, cx);
                    slider.set_max(max, window, cx);
                }
                if slider.value().end() != want {
                    slider.set_value(want, window, cx);
                }
            });
        }
    }

    /// The page between the bars, that scrolls when it is taller than its room.
    fn page(&mut self, frame: Frame, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        let hovering = self.parts.files_over;
        let content = match self.page {
            Page::Editor if frame.wide() => {
                // Side by side: the file on the left, what to do with it on the right, all in view. A file that is open
                // takes a touch more room than an empty card.
                let left = if matches!(self.src, Src::Ready(_)) { source::WIDTH + 4.0 } else { source::WIDTH };
                h_flex()
                    .items_start()
                    .gap(u(12.0))
                    .child(div().flex_shrink_0().w(u(left)).child(self.source_card(hovering, true, cx)))
                    .child(div().flex_1().min_w_0().child(self.settings_card(frame.work() - left - 12.0, 12.0, window, cx)))
            }
            Page::Editor => {
                v_flex().gap(u(18.0)).child(self.source_card(hovering, false, cx)).child(self.settings_card(frame.work(), 8.0, window, cx))
            }
            Page::Queue => self.queue_page(window, cx),
        };
        let scroll = &self.parts.scroll;
        let (above, below) = (scroll.offset().y < px(-1.0), -scroll.offset().y < scroll.max_offset().y - px(1.0));
        // The content fades towards the edge it goes on behind.
        let fade = |angle: f32| {
            let ends = (linear_color_stop(col(BG).opacity(0.0), 0.0), linear_color_stop(col(BG).opacity(0.8), 1.0));
            div().absolute().left_0().right_0().h(u(20.0)).bg(linear_gradient(angle, ends.0, ends.1))
        };
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(div().id("page").size_full().overflow_y_scroll().track_scroll(scroll).child(content))
            .when(above, |s| s.child(fade(0.0).top_0()))
            .when(below, |s| s.child(fade(180.0).bottom_0()))
            .vertical_scrollbar(scroll)
    }
}

impl Render for Stiva {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The fields follow the settings a moment later: they cannot change while the window is drawn.
        cx.defer_in(window, |app, window, cx| app.sync_fields(window, cx));
        self.parts.files_over &= cx.has_active_drag();
        self.focus_question(window, cx);
        self.parts.lit = self.parts.typing_in(window, cx);
        // The field stands in for a number only while it has the keyboard.
        if self.parts.lit != Some(self.parts.typing.entity_id()) {
            self.parts.number = None;
        }
        let frame = Frame::of(window, self.zoom());
        let ready = self.tools().is_some();

        let labels = skin::TitleLabels {
            minimize: s::MINIMIZE.into(),
            maximize: s::MAXIMIZE.into(),
            restore: s::RESTORE.into(),
            close: s::CLOSE_WINDOW.into(),
        };
        let me = cx.weak_entity();
        let title: TitleBar = skin::title_bar(s::APP_NAME, labels, window, move |window, cx| {
            if me.update(cx, |app, cx| app.may_close(cx)).unwrap_or(true) {
                window.remove_window();
            }
        });
        let top = self.top_bar(ready, window, cx);
        let work = v_flex().flex_1().min_h_0().p(u(MARGIN));
        let work = if ready {
            // The banner, the page, then the bars: the keyboard goes through the file and the presets before it reaches
            // the buttons that start the work.
            work.children(self.refused_banner(cx)).child(self.page(frame, window, cx))
        } else {
            work.children(self.setup_card(frame.height - TITLE - TOP_BAR - MARGIN * 2.0, cx))
        };
        let bars = ready.then(|| self.bars(frame, window, cx));
        let options = self.show_options.then(|| self.options_panel(cx));
        let questions = self.questions(cx);

        let root = v_flex()
            .id("stiva")
            .size_full()
            .bg(col(BG))
            .text_size(u(T_BODY))
            .text_color(col(TEXT))
            .line_height(controls::line())
            .key_context("Stiva")
            .track_focus(&self.parts.focus)
            .on_action(cx.listener(|app, _: &OpenFiles, window, cx| {
                if app.shortcuts_on() {
                    app.act(Action::OpenPicker, window, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &EncodeNow, window, cx| {
                if app.shortcuts_on() && app.can_encode() {
                    app.act(Action::Encode, window, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &ToggleOptions, window, cx| {
                if app.shortcuts_on() {
                    app.act(Action::ToggleOptions, window, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &PasteFiles, window, cx| {
                if app.shortcuts_on() {
                    app.paste(window, cx);
                }
            }))
            .on_action(cx.listener(|app, _: &Larger, window, cx| app.act(Action::Zoom(app.zoom() + 0.1), window, cx)))
            .on_action(cx.listener(|app, _: &Smaller, window, cx| app.act(Action::Zoom(app.zoom() - 0.1), window, cx)))
            .on_action(cx.listener(|app, _: &NormalSize, window, cx| app.act(Action::Zoom(1.0), window, cx)))
            .on_action(cx.listener(|app, _: &Dismiss, window, cx| app.escape(window, cx)))
            .on_key_down(cx.listener(Self::key_down))
            // A press takes the keyboard from whatever had it; a field under the pointer takes it for itself right after.
            .capture_any_mouse_down(cx.listener(|app, _, window, cx| app.take_keyboard(window, cx)))
            .on_drag_move(cx.listener(|app, _: &gpui_kit::DragMoveEvent<ExternalPaths>, _, cx| {
                if !app.parts.files_over {
                    app.parts.files_over = true;
                    cx.notify();
                }
            }))
            .on_drag_move(cx.listener(Self::number_dragged))
            .child(title)
            .child(top)
            .child(work)
            .children(bars)
            .children(options)
            .children(questions);
        skin::drop_zone(root, dropped(cx))
    }
}

#[cfg(test)]
mod tests;
