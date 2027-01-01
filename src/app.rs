//! The state of the window and what happens when the user does something.
//! Work that takes time (finding ffmpeg, reading a file, encoding) runs on threads that report
//! through a channel; a task of the window waits on it, takes in what arrives and draws again.

use crate::after::{self, Batch, TaskbarState, WhenDone};
use crate::caps::Capabilities;
use crate::deps::{self, Tools};
use crate::encode::{self, Event, Handle, Job, Outcome, Progress};
use crate::model::{Container, EncodeSettings, VideoCodec};
use crate::platform;
use crate::presets::{self, Preset};
use crate::probe::{self, SourceInfo};
use crate::queue::{Item, Queue, State};
use crate::settings::{self, DestMode, Resolution, Settings, TrackRules, WindowGeom};
use crate::skin::SHADOW;
use crate::view::Parts;
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui_kit::{Bounds, Context, Pixels, Window, WindowBounds, point, px, size};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const MIN_SIZE: [f32; 2] = [900.0, 600.0];
/// The text sizes the window can be set to: below this the letters are too small, above it nothing fits.
pub const ZOOM_RANGE: std::ops::RangeInclusive<f32> = 0.8..=2.0;
pub const START_SIZE: [f32; 2] = [1100.0, 760.0];
const LOG_LINES: usize = 4000;
/// How long the settings wait after the last change before they are written.
const SAVE_AFTER: Duration = Duration::from_millis(800);
/// The search for ffmpeg is usually over in a moment: the window says it is searching only past this.
pub const SETUP_QUIET: Duration = Duration::from_millis(400);

/// The text size of the settings, held within what the window can show.
pub fn zoom_of(set: &Settings) -> f32 {
    set.zoom.filter(|z| z.is_finite()).unwrap_or(1.0).clamp(*ZOOM_RANGE.start(), *ZOOM_RANGE.end())
}

/// The smallest window the layout fits in at a text size, but never more than the screen holds.
pub fn least_size(zoom: f32, screen: Option<gpui_kit::Size<Pixels>>) -> gpui_kit::Size<Pixels> {
    let room = screen.map_or([f32::INFINITY; 2], |s| [s.width.as_f32() * 0.92, s.height.as_f32() * 0.92]);
    size(px((MIN_SIZE[0] * zoom).min(room[0])), px((MIN_SIZE[1] * zoom).min(room[1])))
}

/// Whether a window differs from the size it was asked for by the room of the shadow and nothing else. Any other
/// difference is the choice of the desktop, and stays.
fn off_by_the_shadow(off: [f32; 2]) -> bool {
    SHADOW > 0.0 && off.iter().all(|d| (d.abs() - SHADOW).abs() < 1.0) && off[0].signum() == off[1].signum()
}

type Screen = std::rc::Rc<dyn gpui_kit::PlatformDisplay>;

/// The screen that has the middle of a window left at `pos`. On Windows, screens with different scales can both seem to
/// have it: then the one that has more of the window.
fn screen_with<T>(pos: [f32; 2], room: [f32; 2], screens: impl IntoIterator<Item = (T, Bounds<Pixels>)>) -> Option<T> {
    let window = Bounds::new(point(px(pos[0]), px(pos[1])), size(px(room[0]), px(room[1])));
    let mut best: Option<(T, f32)> = None;
    for (screen, area) in screens.into_iter().filter(|(_, area)| area.contains(&window.center())) {
        let shared = area.intersect(&window).size;
        let shared = shared.width.as_f32() * shared.height.as_f32();
        if best.as_ref().is_none_or(|(_, most)| shared > *most) {
            best = Some((screen, shared));
        }
    }
    best.map(|(screen, _)| screen)
}

/// The place the window was left at and the screen that has it; none when that screen is gone, or nothing is kept.
fn kept_place(set: &Settings, cx: &gpui_kit::App) -> Option<([f32; 2], Screen)> {
    let g = set.window.as_ref()?;
    let pos = g.pos.filter(|p| p[0] > -10000.0 && p[1] > -10000.0 && p[0] < 20000.0 && p[1] < 20000.0)?;
    let areas = cx.displays().into_iter().map(|d| {
        let area = d.bounds() + platform::screen_corner(&*d);
        (d, area)
    });
    Some((pos, screen_with(pos, g.size, areas)?))
}

/// The size the window opens with, as it is seen, and the smallest it can have.
fn opening_size(set: &Settings, cx: &gpui_kit::App) -> ([f32; 2], [f32; 2]) {
    let screen = kept_place(set, cx).map(|(_, screen)| screen).or_else(|| cx.primary_display());
    let least = least_size(zoom_of(set), screen.map(|d| d.bounds().size));
    let least = [least.width.as_f32(), least.height.as_f32()];
    let want = set.window.as_ref().map_or(START_SIZE, |g| g.size);
    ([want[0].max(least[0]), want[1].max(least[1])], least)
}

/// How the window opens: where and as large as it was left, or in the middle of the screen the first time and when the
/// screen it was on is not there any more.
pub fn window_options(set: &Settings, cx: &gpui_kit::App) -> gpui_kit::WindowOptions {
    let (frame, least) = opening_size(set, cx);
    let kept = set.window.as_ref();
    let mut options = crate::skin::window_options("stiva", crate::strings::APP_NAME, frame, least, cx);
    if let Some(g) = kept {
        let mut bounds = options.window_bounds.map(|b| b.get_bounds()).unwrap_or_default();
        if let Some((p, screen)) = kept_place(set, cx) {
            // The place kept is the one of the frame; around it there is the shadow.
            bounds.origin = point(px(p[0] - SHADOW / 2.0), px(p[1] - SHADOW / 2.0)) - platform::screen_corner(&*screen);
            options.display_id = Some(screen.id());
        }
        options.window_bounds = Some(if g.maximized { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) });
    }
    options.icon = crate::icon::rgba().map(std::sync::Arc::new);
    options
}

pub enum Msg {
    Tools(Result<Tools, String>),
    /// Nothing is chosen or downloaded yet: the ffmpeg the system has, with its version, or none.
    #[cfg(not(windows))]
    Choose(Option<(Tools, String)>),
    Setup(String, Option<f32>),
    Caps(Result<Capabilities, String>),
    Picked(Vec<PathBuf>),
    PickedFolder(PathBuf),
    PickedToolsDir(PathBuf),
    Probed(PathBuf, Result<SourceInfo, String>),
    /// One file of several dropped or chosen together, read, with the settings at that moment.
    Batch(PathBuf, Result<SourceInfo, String>, Box<EncodeSettings>),
    PresetImported(Result<Preset, String>),
    /// A short message for the amber line under the settings.
    Said(String),
    Enc(u64, Event),
}

pub enum Setup {
    Checking,
    Downloading {
        status: String,
        frac: Option<f32>,
    },
    /// Outside Windows nothing is downloaded before the user has said so. Holds the ffmpeg the system has, if any.
    #[cfg(not(windows))]
    Choose {
        system: Option<(Tools, String)>,
    },
    Ready(Tools),
    Failed(String),
}

pub struct Source {
    pub info: SourceInfo,
    pub audio_on: Vec<bool>,
    /// Which subtitle tracks to keep; those the container cannot hold are left out when the job is made.
    pub subs_on: Vec<bool>,
    pub start: String,
    pub end: String,
}

impl Source {
    fn new(info: SourceInfo, rules: &TrackRules) -> Source {
        let mut src = Source { info, audio_on: vec![], subs_on: vec![], start: String::new(), end: String::new() };
        src.pick_tracks(rules);
        src
    }

    /// Ticks the tracks the rules choose; the boxes can still be changed by hand after.
    pub fn pick_tracks(&mut self, rules: &TrackRules) {
        let on = |n: usize, keep: Vec<usize>| (0..n).map(|i| keep.contains(&i)).collect();
        self.audio_on = on(self.info.audio.len(), rules.audio(&self.info.audio).0);
        self.subs_on = on(self.info.subs.len(), rules.subs(&self.info.subs).0);
    }

    /// The part of the file to encode, from the two text boxes.
    pub fn range(&self) -> Result<Option<(f64, f64)>, &'static str> {
        use crate::strings as s;
        let (st, en) = (self.start.trim(), self.end.trim());
        if st.is_empty() && en.is_empty() {
            return Ok(None);
        }
        let a = if st.is_empty() { 0.0 } else { probe::parse_time(st).ok_or(s::RANGE_BAD_START)? };
        let b = if en.is_empty() { self.info.duration.unwrap_or(a + 1e9) } else { probe::parse_time(en).ok_or(s::RANGE_BAD_END)? };
        let b = self.info.duration.map_or(b, |d| b.min(d));
        Ok(Some((a, b)))
    }

    pub fn audio_selection(&self) -> Vec<usize> {
        self.audio_on.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| i).collect()
    }

    pub fn subtitle_selection(&self) -> Vec<usize> {
        self.subs_on.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| i).collect()
    }
}

pub enum Src {
    Empty,
    Scanning(PathBuf),
    Failed(PathBuf, String),
    Ready(Source),
}

/// What the main area shows: the file being set up, or the list of jobs.
#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Editor,
    Queue,
}

#[derive(Clone, Copy, PartialEq)]
pub enum QueueTab {
    Queued,
    Completed,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Output,
    Video,
    Audio,
    Filters,
    Tracks,
}

pub struct Run {
    pub id: u64,
    /// The job in the queue this run belongs to.
    pub item: u64,
    pub handle: Handle,
    pub job: Job,
    pub progress: Option<Progress>,
    pub started: Instant,
    pub log: Vec<String>,
    pub paused_at: Option<Instant>,
    pub paused_before: Duration,
}

impl Run {
    pub fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    /// Time spent encoding, without the time spent paused.
    pub fn active(&self) -> Duration {
        let paused = self.paused_before + self.paused_at.map_or(Duration::ZERO, |t| t.elapsed());
        self.started.elapsed().saturating_sub(paused)
    }

    /// Seconds left: by the pace of the whole run so far, which pauses do not upset, or ffmpeg's own speed at the start.
    pub fn eta(&self) -> Option<f64> {
        let span = self.job.span();
        let p = self.progress?;
        match p.fraction(span) {
            Some(f) if f >= 0.02 => Some(self.active().as_secs_f64() * (1.0 - f as f64) / f as f64),
            _ => p.eta(span),
        }
    }
}

pub enum Report {
    Done {
        out: PathBuf,
        /// Size of the source, to show what the encode did to it.
        from: u64,
        bytes: u64,
        elapsed: Duration,
    },
    Failed {
        code: Option<i32>,
        tail: Vec<String>,
    },
    Cancelled,
    Skipped(PathBuf),
}

/// A line over the progress strip that says what a click just did: a file joined the queue, or could not.
/// It has a life of its own, so it shows while an encode is running too.
pub struct Toast {
    pub title: String,
    pub detail: String,
    pub warn: bool,
    /// Offers a button that opens the queue.
    pub view_queue: bool,
    pub until: Instant,
}

/// How long a toast stays.
pub const TOAST_FOR: Duration = Duration::from_secs(9);
/// How long the queue button glows after a job joined.
pub const FLASH_FOR: Duration = Duration::from_millis(1800);

pub struct Last {
    pub report: Report,
    pub name: String,
    pub log: Vec<String>,
}

/// A sleep or a shutdown that is counting down, so the user can still say no.
pub struct Power {
    pub what: WhenDone,
    pub at: Instant,
}

/// Something the user took away and can have back for a few seconds.
pub enum Undo {
    Item(Item, usize),
    Finished(Vec<(Item, usize)>),
    Source(Box<Src>),
}

/// How long the Undo line stays.
pub const UNDO_FOR: Duration = Duration::from_secs(10);

pub struct Stiva {
    pub tx: UnboundedSender<Msg>,
    /// Taken by the task that waits on it when the window opens.
    rx: Option<UnboundedReceiver<Msg>>,
    /// What only the window needs: fields, scroll positions, what is folded open.
    pub parts: Parts,
    pub set: Settings,
    pub setup: Setup,
    pub caps: Option<Capabilities>,
    pub src: Src,
    pub tab: Tab,
    pub page: Page,
    pub qtab: QueueTab,
    /// The jobs on the queue page that are opened up to show their tracks.
    pub expanded: std::collections::HashSet<u64>,
    pub queue: Queue,
    /// The queue is being worked through: when a job ends, the next one starts.
    pub processing: bool,
    pub builtin: Vec<Preset>,
    pub user_presets: Vec<Preset>,
    /// The name being typed in the "Save as" box, while it is open.
    pub preset_name: Option<String>,
    pub preset_delete: Option<String>,
    pub run: Option<Run>,
    pub last: Option<Last>,
    next_run: u64,
    pub show_options: bool,
    /// The job in the queue that waits for the user to say what to do with a file that exists.
    pub ask: Option<u64>,
    /// The window was asked to close during an encode, and the question is on screen.
    pub confirm_quit: bool,
    pub quit_confirmed: bool,
    /// Stop was pressed: the question whether to throw away the unfinished file is open.
    pub confirm_stop: bool,
    /// The window has the keyboard focus, so the user is looking at it.
    pub focused: bool,
    /// The window has the size it opens with: from here on, a new size is the user's and is worth keeping.
    opened: bool,
    /// The window closes when the step in hand is over.
    leave: bool,
    /// What there is to do before the program ends is done.
    left: bool,
    /// When the search for ffmpeg began, so a quick one does not flash a card on the screen.
    pub setup_started: Instant,
    /// A line in amber under the settings, about something the program changed by itself.
    pub note: Option<String>,
    /// Files of the last batch that could not be added, with the reason; shown until dismissed.
    pub refused: Vec<(String, String)>,
    /// The last thing taken away, and until when it can be put back.
    pub undo: Option<(Undo, Instant)>,
    pub toast: Option<Toast>,
    /// What to do when the queue runs dry. Not saved: it starts as "Do nothing" every time.
    pub when_done: WhenDone,
    /// What the current run of the queue has done so far.
    pub batch: Batch,
    pub power: Option<Power>,
    pub taskbar: platform::Taskbar,
    /// The ffmpeg the system has, found at start and at each look for ffmpeg, for the options.
    #[cfg(not(windows))]
    pub system_tools: Option<Tools>,
    /// When a job last joined the queue; the queue button glows for a moment after.
    pub queue_flash: Option<Instant>,
    geom: Option<WindowGeom>,
    dirty: bool,
    last_save: Instant,
    /// Files named on the command line (Open with, Send to), opened as soon as ffmpeg is ready.
    pending_open: Vec<PathBuf>,
    /// Debug builds only: start the encode as soon as the file is read, to look at the progress.
    auto_encode: bool,
    /// Files of the last batch without the languages the track rules ask for.
    lang_missed: usize,
    /// Debug builds only: open this file once an encode is running, to look at adding during one.
    debug_second: Option<PathBuf>,
}

/// What the file picker offers first. Any other file can still be chosen: ffprobe decides.
const MEDIA_EXTS: [&str; 24] = [
    "mp4", "m4v", "mkv", "webm", "avi", "mov", "wmv", "flv", "ts", "m2ts", "mts", "mpg", "mpeg", "ogv", "3gp", "mp3", "m4a", "aac", "flac",
    "wav", "ogg", "opus", "wma", "mka",
];

impl Stiva {
    pub fn new(mut set: Settings, open: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Stiva>) -> Stiva {
        let (tx, rx) = unbounded();
        set.encode.normalize();
        let mut app = Stiva {
            tx,
            rx: Some(rx),
            parts: Parts::new(window, cx),
            geom: set.window.clone(),
            set,
            setup: Setup::Checking,
            caps: None,
            src: Src::Empty,
            tab: match (cfg!(debug_assertions), std::env::var("STIVA_TAB").as_deref()) {
                (true, Ok("audio")) => Tab::Audio,
                (true, Ok("video")) => Tab::Video,
                (true, Ok("filters")) => Tab::Filters,
                (true, Ok("tracks")) => Tab::Tracks,
                _ => Tab::Output,
            },
            page: Page::Editor,
            qtab: QueueTab::Queued,
            expanded: Default::default(),
            queue: Queue::load(&queue_file()),
            processing: false,
            builtin: presets::builtin(),
            user_presets: presets::load_dir(&presets::dir()).into_iter().map(|(_, p)| p).collect(),
            preset_name: None,
            preset_delete: None,
            run: None,
            last: None,
            next_run: 1,
            show_options: cfg!(debug_assertions) && std::env::var_os("STIVA_SHOW_OPTIONS").is_some(),
            ask: None,
            confirm_quit: false,
            quit_confirmed: false,
            confirm_stop: false,
            focused: true,
            opened: false,
            leave: false,
            left: false,
            setup_started: Instant::now(),
            note: None,
            refused: vec![],
            undo: None,
            toast: None,
            // Debug builds only: STIVA_WHENDONE=sleep|shutdown|close|folder, to look at the choices without clicking.
            when_done: if cfg!(debug_assertions) {
                match std::env::var("STIVA_WHENDONE").as_deref() {
                    Ok("sleep") => WhenDone::Sleep,
                    Ok("shutdown") => WhenDone::Shutdown,
                    Ok("close") => WhenDone::CloseApp,
                    Ok("folder") => WhenDone::OpenFolder,
                    _ => WhenDone::default(),
                }
            } else {
                WhenDone::default()
            },
            batch: Batch::default(),
            power: None,
            taskbar: platform::Taskbar::default(),
            #[cfg(not(windows))]
            system_tools: deps::system(),
            queue_flash: None,
            dirty: false,
            last_save: Instant::now(),
            pending_open: open,
            auto_encode: cfg!(debug_assertions) && std::env::var_os("STIVA_AUTOENCODE").is_some(),
            lang_missed: 0,
            debug_second: if cfg!(debug_assertions) { std::env::var_os("STIVA_SECOND").map(PathBuf::from) } else { None },
        };
        // The first start begins from the preset most people want, so a preset is chosen before anything is touched.
        if app.set.fresh {
            app.apply_preset("Web 1080p");
            app.set.fresh = false;
        }
        // The tests say what there is by themselves: nothing to look for on the machine, nothing to download.
        if !cfg!(test) {
            app.start_setup(false);
        }
        cx.observe_window_appearance(window, |app, _, cx| app.dress(cx)).detach();
        app.listen(window, cx);
        app.settle_size(window, cx);
        app
    }

    /// Waits for what the threads report, for as long as the window is open.
    fn listen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut rx) = self.rx.take() else { return };
        cx.spawn_in(window, async move |this, cx| {
            while let Some(first) = rx.next().await {
                // Whatever else has come in the meantime goes with it, so many lines of a log cost one drawing.
                let mut all = vec![first];
                while let Ok(more) = rx.try_recv() {
                    all.push(more);
                }
                let open = cx.update(|window, cx| {
                    this.update(cx, |app, cx| {
                        for m in all {
                            app.take(m);
                        }
                        app.settle(window, cx);
                    })
                });
                if !matches!(open, Ok(Ok(()))) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Ends every step that may have changed something: the taskbar, the next wake-up, the drawing.
    pub fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.update_taskbar(window);
        if self.leave {
            self.leaving();
            window.remove_window();
            return;
        }
        self.parts.tick = self.next_wake().map(|wait| {
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = cx.update(|window, cx| this.update(cx, |app, cx| app.tick(window, cx)));
            })
        });
        cx.notify();
    }

    /// Looks after what depends on the time alone.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tick_power();
        self.expire_notices();
        self.save_if_due(false);
        self.settle(window, cx);
    }

    /// When the window has something to do next although nothing happens; `None` while it can rest.
    fn next_wake(&self) -> Option<Duration> {
        let now = Instant::now();
        let until = |at: Instant| at.saturating_duration_since(now) + Duration::from_millis(20);
        let mut waits = vec![];
        // The elapsed time goes on between two reports of ffmpeg.
        if self.run.as_ref().is_some_and(|r| !r.is_paused()) {
            waits.push(Duration::from_millis(500));
        }
        if self.power.is_some() {
            waits.push(Duration::from_millis(250));
        }
        waits.extend(self.undo.as_ref().map(|(_, at)| until(*at)));
        waits.extend(self.toast.as_ref().map(|t| until(t.until)));
        waits.extend(self.parts.copied_at.map(|at| until(at + crate::view::COPIED_FOR)).filter(|w| *w > Duration::from_millis(20)));
        if matches!(self.setup, Setup::Checking) && self.setup_started.elapsed() < SETUP_QUIET {
            waits.push(until(self.setup_started + SETUP_QUIET));
        }
        if self.dirty {
            waits.push(until(self.last_save + SAVE_AFTER));
        }
        waits.into_iter().min()
    }

    /// The window is closing or the program ends: keep the settings and leave nothing half done. The ways out cross, so
    /// it comes here more than once and acts the first time.
    pub fn leaving(&mut self) {
        if std::mem::replace(&mut self.left, true) {
            return;
        }
        self.save_if_due(true);
        self.shutdown();
    }

    /// Whether the window may close now. While a file is being encoded it asks first: ffmpeg must not be left running
    /// without a window.
    pub fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.run.is_some() && !self.quit_confirmed {
            self.confirm_quit = true;
            cx.notify();
            return false;
        }
        self.leaving();
        true
    }

    /// The user said yes to the question `may_close` asks.
    pub fn quit(&mut self) {
        self.quit_confirmed = true;
        self.confirm_quit = false;
        self.leave = true;
    }

    /// Finds ffmpeg, or downloads it. `force` downloads even when a copy is there.
    pub fn start_setup(&mut self, force: bool) {
        self.setup = Setup::Checking;
        self.setup_started = Instant::now();
        deps::CANCEL.store(false, std::sync::atomic::Ordering::Relaxed);
        #[cfg(not(windows))]
        {
            self.system_tools = deps::system();
        }
        let tx = self.tx.clone();
        let custom = self.set.ffmpeg_dir.clone();
        std::thread::spawn(move || {
            let found = if force { None } else { deps::locate(custom.as_deref()) };
            // The copy an earlier Stiva downloaded was the "essentials" build, which has no SVT-AV1: replace it.
            let stale = cfg!(windows) && custom.is_none() && found.as_ref().is_some_and(deps::is_essentials);
            let result = match found {
                Some(t) if !stale => Ok(t),
                old => {
                    // Outside Windows nothing is downloaded before the user has said so: ask, offering the ffmpeg the
                    // system has. "Download" comes back here with `force` set.
                    #[cfg(not(windows))]
                    if !force && old.is_none() {
                        let system = deps::system().map(|t| {
                            let version = deps::version(&t.ffmpeg);
                            (t, version)
                        });
                        let _ = tx.unbounded_send(Msg::Choose(system));
                        return;
                    }
                    let _ = tx.unbounded_send(Msg::Setup("Starting...".into(), None));
                    let fetched = deps::download(&mut |m, f| {
                        let _ = tx.unbounded_send(Msg::Setup(m.to_string(), f));
                    });
                    // Offline with an older copy at hand: use it, and try again at the next start.
                    fetched.or_else(|e| old.ok_or(e))
                }
            };
            let _ = tx.unbounded_send(Msg::Tools(result));
        });
    }

    pub fn tools(&self) -> Option<&Tools> {
        match &self.setup {
            Setup::Ready(t) => Some(t),
            _ => None,
        }
    }

    /// Takes in one thing the threads have reported.
    fn take(&mut self, m: Msg) {
        if self.run.is_some() && matches!(self.src, Src::Empty) {
            if let Some(p) = self.debug_second.take() {
                self.load_source(p);
            }
        }
        match m {
            Msg::Setup(status, frac) => self.setup = Setup::Downloading { status, frac },
            #[cfg(not(windows))]
            Msg::Choose(system) => self.setup = Setup::Choose { system },
            Msg::Tools(Ok(t)) => {
                let (tx, ff) = (self.tx.clone(), t.ffmpeg.clone());
                std::thread::spawn(move || {
                    let _ = tx.unbounded_send(Msg::Caps(Capabilities::probe(&ff)));
                });
                self.setup = Setup::Ready(t);
                let paths = std::mem::take(&mut self.pending_open);
                self.open_files(paths);
            }
            Msg::Tools(Err(e)) => self.setup = Setup::Failed(e),
            Msg::Caps(Ok(c)) => {
                // A saved choice this ffmpeg or this PC cannot do (a graphics chip that is gone, say) gives way.
                let enc = &mut self.set.encode;
                if !enc.container.audio_only() && !c.has(enc.video_codec.encoder()) {
                    enc.set_video_codec(VideoCodec::X264);
                    enc.normalize();
                    self.dirty = true;
                }
                if enc.bit_depth == 10 && !c.has_ten_bit(enc.video_codec.encoder()) {
                    enc.bit_depth = 8;
                    self.dirty = true;
                }
                if enc.rate != crate::model::RateMode::Quality && !c.has_bitrate(enc.video_codec) {
                    enc.rate = crate::model::RateMode::Quality;
                    enc.normalize();
                    self.dirty = true;
                }
                // Which encoders passed their test, in 8 and 10 bit, and why the others did not.
                let logs = deps::data_dir().join("logs");
                let _ = std::fs::create_dir_all(&logs);
                let _ = std::fs::write(logs.join("encoders.txt"), c.report());
                self.caps = Some(c);
            }
            Msg::Caps(Err(_)) => {}
            Msg::Picked(paths) => self.open_files(paths),
            Msg::Batch(path, res, settings) => self.batch_arrived(path, res, *settings),
            Msg::PresetImported(res) => match res {
                Ok(p) => self.take_imported(p),
                Err(e) => self.note = Some(e),
            },
            Msg::Said(text) => self.note = Some(text),
            Msg::PickedFolder(p) => {
                self.set.dest_dir = Some(p);
                self.dirty = true;
            }
            Msg::PickedToolsDir(p) => {
                self.set.ffmpeg_dir = Some(p);
                self.dirty = true;
                self.start_setup(false);
            }
            Msg::Probed(path, res) => {
                if matches!(&self.src, Src::Scanning(p) if *p == path) {
                    self.src = match res {
                        Ok(info) => {
                            if std::mem::take(&mut self.auto_encode) {
                                self.src = Src::Ready(Source::new(info, &self.set.tracks));
                                self.encode();
                                return;
                            }
                            Src::Ready(Source::new(info, &self.set.tracks))
                        }
                        Err(e) => Src::Failed(path, e),
                    };
                }
            }
            Msg::Enc(id, ev) => self.on_encode_event(id, ev),
        }
    }

    fn on_encode_event(&mut self, id: u64, ev: Event) {
        let Some(run) = self.run.as_mut().filter(|r| r.id == id) else {
            return;
        };
        match ev {
            Event::Progress(p) => run.progress = Some(p),
            Event::Log(l) => {
                run.log.push(l);
                if run.log.len() > LOG_LINES {
                    run.log.drain(..LOG_LINES / 4);
                }
            }
            Event::Done(outcome) => {
                let run = self.run.take().expect("checked above");
                let name = run.job.out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let stopped = matches!(outcome, Outcome::Cancelled);
                let (report, state) = match outcome {
                    Outcome::Finished { out, bytes, elapsed } => {
                        self.batch.finished_one(out.clone(), run.job.src.size, bytes);
                        (
                            Report::Done { out: out.clone(), from: run.job.src.size, bytes, elapsed },
                            State::Done { out, bytes, secs: run.active().as_secs_f64() },
                        )
                    }
                    Outcome::Failed { code, tail } => {
                        self.batch.failed_one();
                        let why = tail.last().cloned().unwrap_or_else(|| format!("ffmpeg stopped with code {}", code.unwrap_or(-1)));
                        (Report::Failed { code, tail }, State::Failed(why))
                    }
                    Outcome::Cancelled => (Report::Cancelled, State::Stopped),
                };
                if let Some(item) = self.queue.get_mut(run.item) {
                    item.state = state;
                }
                self.queue_save();
                save_log(&name, &run.log);
                self.last = Some(Last { report, name, log: run.log });
                if stopped {
                    self.processing = false;
                } else {
                    self.start_next();
                }
            }
        }
    }

    /// The queue ran dry by itself: tell the user if they are elsewhere, and do what they chose for this moment.
    /// Nothing but the notification happens when every job failed, so a PC does not switch itself off over errors nobody saw.
    fn finish_batch(&mut self) {
        let b = std::mem::take(&mut self.batch);
        if b.ended() == 0 {
            return;
        }
        let power = self.when_done.grace().is_some();
        if !power && !self.focused {
            let (title, text) = b.summary();
            platform::notify(&title, &text);
        }
        if b.done == 0 {
            return;
        }
        match self.when_done {
            WhenDone::Nothing => {}
            WhenDone::OpenFolder => {
                if let Some(dir) = b.last_out.as_deref().and_then(Path::parent) {
                    open_path(dir);
                }
            }
            WhenDone::CloseApp => self.quit(),
            what @ (WhenDone::Sleep | WhenDone::Shutdown) => {
                let wait = what.grace().unwrap_or_default();
                self.power = Some(Power { what, at: Instant::now() + wait });
            }
        }
    }

    /// Carries out a sleep or shutdown whose time has come.
    pub fn tick_power(&mut self) {
        let Some(p) = &self.power else { return };
        if Instant::now() < p.at {
            return;
        }
        let what = p.what;
        self.power = None;
        let ok = match what {
            WhenDone::Sleep => platform::sleep(),
            WhenDone::Shutdown => platform::shutdown(),
            _ => true,
        };
        if !ok {
            self.toast(&format!("Could not {}", what.label().to_lowercase()), "The system did not accept it.", true, false);
        }
    }

    /// Seconds left before the sleep or shutdown, for the window that counts them.
    pub fn power_left(&self) -> Option<(WhenDone, u64)> {
        self.power.as_ref().map(|p| (p.what, p.at.saturating_duration_since(Instant::now()).as_secs() + 1))
    }

    /// Puts the progress of the run on the taskbar button.
    fn update_taskbar(&mut self, window: &Window) {
        let state = match &self.run {
            Some(run) => {
                let fraction = run.progress.and_then(|p| p.fraction(run.job.span()));
                after::taskbar_state(fraction, run.is_paused(), self.batch.ended(), self.queue.waiting())
            }
            None => TaskbarState::None,
        };
        self.taskbar.set(window, state);
    }

    // The file dialogs are asked for on the main thread, where macOS wants them, and waited for without holding the window.

    pub fn open_picker(&self, cx: &mut Context<Self>) {
        let tx = self.tx.clone();
        cx.spawn(async move |_, _| {
            let ask = rfd::AsyncFileDialog::new().add_filter("Video and audio", &MEDIA_EXTS).add_filter("All files", &["*"]);
            let files = ask.pick_files().await.unwrap_or_default();
            if !files.is_empty() {
                let _ = tx.unbounded_send(Msg::Picked(files.iter().map(|f| f.path().to_path_buf()).collect()));
            }
        })
        .detach();
    }

    pub fn pick_folder(&self, current: Option<PathBuf>, make: fn(PathBuf) -> Msg, cx: &mut Context<Self>) {
        let tx = self.tx.clone();
        cx.spawn(async move |_, _| {
            let mut ask = rfd::AsyncFileDialog::new();
            if let Some(c) = current.filter(|c| c.is_dir()) {
                ask = ask.set_directory(c);
            }
            if let Some(folder) = ask.pick_folder().await {
                let _ = tx.unbounded_send(make(folder.path().to_path_buf()));
            }
        })
        .detach();
    }

    pub fn load_source(&mut self, path: PathBuf) {
        let Some(t) = self.tools().cloned() else {
            return;
        };
        self.src = Src::Scanning(path.clone());
        self.last = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = probe::run(&t.ffprobe, &path);
            let _ = tx.unbounded_send(Msg::Probed(path, r));
        });
    }

    /// One file opens in the window to be set up; several go straight into the queue with the settings as they are.
    pub fn open_files(&mut self, paths: Vec<PathBuf>) {
        match paths.as_slice() {
            [] => {}
            [one] => {
                // Opened to be set up: shown in the editor even if the queue was on screen.
                self.load_source(one.clone());
                self.page = Page::Editor;
            }
            _ => self.add_many(paths),
        }
    }

    fn add_many(&mut self, paths: Vec<PathBuf>) {
        let Some(t) = self.tools().cloned() else {
            return;
        };
        let settings = self.set.encode.clone();
        self.refused.clear();
        self.lang_missed = 0;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            for path in paths {
                let r = probe::run(&t.ffprobe, &path);
                let _ = tx.unbounded_send(Msg::Batch(path, r, Box::new(settings.clone())));
            }
        });
    }

    fn batch_arrived(&mut self, path: PathBuf, res: Result<SourceInfo, String>, settings: EncodeSettings) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut missed = false;
        let job = res.and_then(|info| {
            let ((audio_sel, a), (sub_sel, b)) = (self.set.tracks.audio(&info.audio), self.set.tracks.subs(&info.subs));
            missed = a || b;
            self.job_for(&info, audio_sel, sub_sel, None, &settings)
        });
        match job {
            Ok(job) => {
                if missed {
                    self.lang_missed += 1;
                    let n = self.lang_missed;
                    self.toast(&crate::strings::tracks_missing(n), crate::strings::TRACKS_MISSING_DETAIL, true, false);
                }
                self.queue.add(job);
                self.queue_save();
                self.flash_queue();
                self.page = Page::Queue;
                self.qtab = QueueTab::Queued;
            }
            Err(e) => self.refused.push((name, e)),
        }
    }

    /// Why this PC or this ffmpeg cannot do what the settings ask, if it cannot.
    fn unsupported(&self, st: &EncodeSettings) -> Option<String> {
        let c = self.caps.as_ref()?;
        if !st.container.audio_only() {
            let (enc, label) = (st.video_codec.encoder(), st.video_codec.label());
            if !c.has(enc) {
                return Some(format!("{label} is not available here. Pick another video codec."));
            }
            if st.bit_depth >= 10 && !c.has_ten_bit(enc) {
                return Some(format!("10-bit does not work with {label} on this PC. Choose 8-bit or another codec."));
            }
            if st.rate != crate::model::RateMode::Quality && !c.has_bitrate(st.video_codec) {
                return Some(format!("{label} cannot aim for a bitrate or a size on this PC. Use constant quality or another codec."));
            }
        }
        match st.audio_codec.encoder() {
            Some(enc) if !c.has(enc) => Some(format!("{} is not available here. Pick another audio codec.", st.audio_codec.label())),
            _ => None,
        }
    }

    /// A job for `info` with the given choices, or the reason there can be none.
    fn job_for(
        &self,
        info: &SourceInfo,
        audio_sel: Vec<usize>,
        sub_sel: Vec<usize>,
        range: Option<(f64, f64)>,
        st: &EncodeSettings,
    ) -> Result<Job, String> {
        if let Some(why) = self.unsupported(st) {
            return Err(why);
        }
        let out = self.set.output_path_for(&info.path, st.container);
        let job = Job { src: info.clone(), audio_sel, sub_sel, settings: st.clone(), range, out };
        job.validate()?;
        Ok(job)
    }

    /// Puts the file that is open in the window into the queue, and empties the window for the next one.
    pub fn add_current(&mut self, first: bool) -> bool {
        let Src::Ready(src) = &self.src else { return false };
        let name = src.info.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let job = src
            .range()
            .map_err(str::to_string)
            .and_then(|r| self.job_for(&src.info, src.audio_selection(), src.subtitle_selection(), r, &self.set.encode));
        match job {
            Ok(job) => {
                if first {
                    self.queue.add_first(job);
                } else {
                    self.queue.add(job);
                    self.toast(crate::strings::ADDED, &name, false, true);
                    self.flash_queue();
                }
                self.queue_save();
                self.src = Src::Empty;
                true
            }
            Err(why) => {
                self.toast(crate::strings::NOT_ADDED, &format!("{name}: {why}"), true, false);
                false
            }
        }
    }

    /// The Encode button: the file in the window goes to the front of the queue, so it is the first one done.
    /// Says whether the queue is being worked through now; when the file could not join it, the window stays as it is.
    pub fn encode(&mut self) -> bool {
        if self.tools().is_none() || self.run.is_some() {
            return false;
        }
        if matches!(self.src, Src::Ready(_)) && !self.add_current(true) {
            return false;
        }
        if !self.processing {
            self.batch = Batch::default();
        }
        self.power = None;
        self.processing = true;
        self.start_next();
        true
    }

    /// Starts the job at the top of the queue, unless one is running or a question is open.
    pub fn start_next(&mut self) {
        if !self.processing || self.run.is_some() || self.ask.is_some() {
            return;
        }
        let Some(id) = self.queue.next_waiting() else {
            self.processing = false;
            self.finish_batch();
            return;
        };
        let Some(item) = self.queue.get(id) else { return };
        let job = item.job.clone();
        let refuse = |app: &mut Stiva, why: String| {
            app.batch.failed_one();
            if let Some(item) = app.queue.get_mut(id) {
                item.state = State::Failed(why.clone());
            }
            let name = job.src.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            app.last = Some(Last { report: Report::Failed { code: None, tail: vec![why] }, name, log: vec![] });
            app.queue_save();
            app.start_next();
        };
        if let Err(why) = job.validate() {
            return refuse(self, why);
        }
        if let Some(why) = self.unsupported(&job.settings) {
            return refuse(self, why);
        }
        match settings::resolve(self.set.on_exists, job.out.clone(), &job.src.path) {
            Resolution::Use(p) => {
                self.queue.get_mut(id).expect("just read").job.out = p;
                self.launch(id);
            }
            Resolution::Ask(p) => {
                self.queue.get_mut(id).expect("just read").job.out = p;
                self.ask = Some(id);
            }
            Resolution::Skip => {
                if let Some(item) = self.queue.get_mut(id) {
                    item.state = State::Skipped(job.out.clone());
                }
                let name = job.src.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.last = Some(Last { report: Report::Skipped(job.out.clone()), name, log: vec![] });
                self.queue_save();
                self.start_next();
            }
        }
    }

    pub fn launch(&mut self, item: u64) {
        let Some(tools) = self.tools().cloned() else {
            return;
        };
        let Some(entry) = self.queue.get_mut(item) else { return };
        entry.state = State::Running;
        let job = entry.job.clone();
        let id = self.next_run;
        self.next_run += 1;
        let tx = self.tx.clone();
        let handle = encode::start(job.clone(), tools.ffmpeg, move |e| {
            let _ = tx.unbounded_send(Msg::Enc(id, e));
        });
        self.last = None;
        self.queue_save();
        self.run = Some(Run {
            id,
            item,
            handle,
            job,
            progress: None,
            started: Instant::now(),
            log: vec![],
            paused_at: None,
            paused_before: Duration::ZERO,
        });
    }

    /// Ends the current job and stops working through the queue; what is still waiting stays in line.
    pub fn stop(&mut self) {
        self.processing = false;
        if let Some(r) = &self.run {
            if r.is_paused() {
                r.handle.resume(); // a suspended process cannot act on being told to end
            }
            r.handle.stop();
        }
    }

    pub fn pause(&mut self) {
        if let Some(r) = &mut self.run {
            if !r.is_paused() && r.handle.pause() {
                r.paused_at = Some(Instant::now());
            }
        }
    }

    pub fn resume(&mut self) {
        if let Some(r) = &mut self.run {
            if let Some(at) = r.paused_at.take() {
                r.paused_before += at.elapsed();
                r.handle.resume();
            }
        }
    }

    /// The program is closing: end the run and make sure no half file is left. The job waits for the next time.
    pub fn shutdown(&mut self) {
        if let Some(r) = self.run.take() {
            r.handle.shutdown(&r.job.part_path());
            if let Some(item) = self.queue.get_mut(r.item) {
                item.state = State::Waiting;
            }
        }
        self.queue_save();
    }

    // ---- presets

    pub fn preset(&self, name: &str) -> Option<&Preset> {
        self.builtin.iter().chain(self.user_presets.iter()).find(|p| p.name == name)
    }

    pub fn is_builtin(&self, name: &str) -> bool {
        self.builtin.iter().any(|p| p.name == name)
    }

    /// The name of the preset these settings are, if they are one.
    pub fn preset_name_for(&self, st: &EncodeSettings) -> Option<&str> {
        self.builtin.iter().chain(self.user_presets.iter()).find(|p| &p.settings == st).map(|p| p.name.as_str())
    }

    /// Gives every file that is still waiting the settings of a preset. A file the preset cannot be applied to stays
    /// as it was and is listed among those not changed.
    pub fn change_waiting_preset(&mut self, name: &str) {
        let Some(p) = self.preset(name).cloned() else { return };
        let ids: Vec<u64> = self.queue.items.iter().filter(|i| matches!(i.state, State::Waiting)).map(|i| i.id).collect();
        self.refused.clear();
        for id in ids {
            let Some(old) = self.queue.get(id).map(|i| i.job.clone()) else { continue };
            match self.job_for(&old.src, old.audio_sel.clone(), old.sub_sel.clone(), old.range, &p.settings) {
                Ok(job) => {
                    if let Some(item) = self.queue.get_mut(id) {
                        item.job = job;
                    }
                }
                Err(why) => {
                    let file = old.src.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    self.refused.push((file, why));
                }
            }
        }
        self.queue_save();
    }

    /// Chooses again, with the track rules, the tracks of every file still waiting.
    pub fn apply_track_rules(&mut self) {
        let ids: Vec<u64> = self.queue.items.iter().filter(|i| matches!(i.state, State::Waiting)).map(|i| i.id).collect();
        if ids.is_empty() {
            self.toast(crate::strings::TRACKS_NONE_WAITING, "", false, false);
            return;
        }
        self.refused.clear();
        let (mut done, mut missed) = (0, 0);
        for id in ids {
            let Some(old) = self.queue.get(id).map(|i| i.job.clone()) else { continue };
            let ((audio_sel, a), (sub_sel, b)) = (self.set.tracks.audio(&old.src.audio), self.set.tracks.subs(&old.src.subs));
            match self.job_for(&old.src, audio_sel, sub_sel, old.range, &old.settings) {
                Ok(mut job) => {
                    // Only the tracks change: the file keeps going where it was going.
                    job.out = old.out.clone();
                    if let Some(item) = self.queue.get_mut(id) {
                        item.job = job;
                    }
                    done += 1;
                    missed += usize::from(a || b);
                }
                Err(why) => {
                    let file = old.src.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    self.refused.push((file, why));
                }
            }
        }
        self.queue_save();
        if missed > 0 {
            self.toast(
                &crate::strings::tracks_applied(done),
                &format!("{} {}", crate::strings::tracks_missing(missed), crate::strings::TRACKS_MISSING_DETAIL),
                true,
                true,
            );
        } else {
            self.toast(&crate::strings::tracks_applied(done), "", false, true);
        }
    }

    /// The track rules changed: the file open in the window follows them, and they are saved.
    pub fn track_rules_changed(&mut self) {
        if let Src::Ready(src) = &mut self.src {
            src.pick_tracks(&self.set.tracks);
        }
        self.dirty = true;
    }

    /// The settings have moved away from the preset they started from.
    pub fn preset_modified(&self) -> bool {
        self.set.preset.as_deref().and_then(|n| self.preset(n)).is_some_and(|p| p.settings != self.set.encode)
    }

    pub fn apply_preset(&mut self, name: &str) {
        let Some(p) = self.preset(name).cloned() else { return };
        self.set.encode = p.settings;
        self.set.preset = Some(p.name);
        // A preset made on another PC may ask for an encoder this one does not have.
        self.note = self.unsupported(&self.set.encode);
        self.dirty = true;
    }

    fn reload_presets(&mut self) {
        self.user_presets = presets::load_dir(&presets::dir()).into_iter().map(|(_, p)| p).collect();
    }

    /// Why the name typed in the "Save as" box cannot be used, if it cannot.
    pub fn preset_error(&self, name: &str) -> Option<String> {
        let name = name.trim();
        if name.is_empty() {
            return Some("Give the preset a name.".into());
        }
        self.builtin
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(name))
            .then(|| "A preset that comes with Stiva has this name. Pick another.".into())
    }

    /// Keeps the settings in the window as a preset of the user's own, and selects it.
    pub fn save_preset_as(&mut self, name: &str) -> Result<(), String> {
        if let Some(why) = self.preset_error(name) {
            return Err(why);
        }
        let name = name.trim();
        // The same name in other letters is the same preset: file names on Windows do not tell the two apart.
        let name = self.user_presets.iter().find(|p| p.name.eq_ignore_ascii_case(name)).map_or(name.to_string(), |p| p.name.clone());
        presets::save_in(&presets::dir(), &Preset { name: name.clone(), settings: self.set.encode.clone() })?;
        self.reload_presets();
        self.set.preset = Some(name);
        self.dirty = true;
        Ok(())
    }

    /// The selected preset of the user's own takes the settings now in the window.
    pub fn save_preset_over(&mut self) {
        let Some(name) = self.set.preset.clone().filter(|n| !self.is_builtin(n)) else { return };
        if let Err(e) = presets::save_in(&presets::dir(), &Preset { name, settings: self.set.encode.clone() }) {
            self.note = Some(e);
        }
        self.reload_presets();
    }

    pub fn delete_preset(&mut self, name: &str) {
        if self.is_builtin(name) {
            return;
        }
        if let Err(e) = presets::delete_in(&presets::dir(), name) {
            self.note = Some(e);
        }
        self.reload_presets();
        if self.set.preset.as_deref() == Some(name) {
            self.set.preset = None;
            self.dirty = true;
        }
    }

    pub fn export_preset(&self, cx: &mut Context<Self>) {
        let name = self.set.preset.clone().unwrap_or_else(|| "My preset".into());
        let preset = Preset { name: name.clone(), settings: self.set.encode.clone() };
        let tx = self.tx.clone();
        cx.spawn(async move |_, _| {
            let ask = rfd::AsyncFileDialog::new().add_filter("Stiva preset", &["json"]).set_file_name(presets::file_name(&name));
            if let Some(file) = ask.save_file().await {
                let said = match presets::write_file(file.path(), &preset) {
                    Ok(()) => "The preset was saved to the file.".to_string(),
                    Err(e) => format!("The preset could not be saved: {e}"),
                };
                let _ = tx.unbounded_send(Msg::Said(said));
            }
        })
        .detach();
    }

    pub fn import_preset(&self, cx: &mut Context<Self>) {
        let tx = self.tx.clone();
        cx.spawn(async move |_, _| {
            if let Some(file) = rfd::AsyncFileDialog::new().add_filter("Stiva preset", &["json"]).pick_file().await {
                let _ = tx.unbounded_send(Msg::PresetImported(presets::read_file(file.path())));
            }
        })
        .detach();
    }

    /// A preset read from a file joins the user's own, under a free name, and is selected.
    fn take_imported(&mut self, mut p: Preset) {
        let name = {
            let taken: Vec<&str> = self.builtin.iter().chain(&self.user_presets).map(|q| q.name.as_str()).collect();
            presets::unique_name(&taken, &p.name)
        };
        p.name = name.clone();
        match presets::save_in(&presets::dir(), &p) {
            Ok(()) => {
                self.reload_presets();
                self.apply_preset(&name);
            }
            Err(e) => self.note = Some(e),
        }
    }

    pub fn queue_save(&self) {
        self.queue.save(&queue_file());
    }

    pub fn can_encode(&self) -> bool {
        self.tools().is_some() && self.run.is_none() && (matches!(self.src, Src::Ready(_)) || self.queue.waiting() > 0)
    }

    /// Files dropped on the window or pasted into it: one is opened to be set up, several go into the queue.
    pub fn accept_files(&mut self, files: Vec<PathBuf>) {
        if self.tools().is_none() {
            return;
        }
        self.open_files(files.into_iter().filter(|p| p.is_file()).collect());
    }

    /// Brings the window to the size it was asked for, as soon as it is drawn. The size the system hears has the shadow
    /// in it on some desktops and not on others: left alone, the window would grow or shrink by that at every run.
    fn settle_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (want, _) = opening_size(&self.set, cx);
        cx.spawn_in(window, async move |this, cx| {
            // The first drawing can take a while, and only then the desktop hears about the shadow; its answer takes a
            // moment more.
            let (mut drawn, mut tries) = (0, 0);
            while drawn < 5 && tries < 200 {
                cx.background_executor().timer(Duration::from_millis(80)).await;
                tries += 1;
                let look = |window: &mut Window, _: &mut gpui_kit::App| {
                    use gpui_kit::Decorations;
                    let decorations = window.window_decorations();
                    if window.client_inset().is_none() && !matches!(decorations, Decorations::Server) {
                        return false;
                    }
                    let tiled = matches!(decorations, Decorations::Client { tiling } if tiling.is_tiled());
                    if !tiled && !window.is_maximized() && !window.is_fullscreen() {
                        let (outer, inner) = (window.bounds().size, window.inner_window_bounds().get_bounds().size);
                        let off = [want[0] - inner.width.as_f32(), want[1] - inner.height.as_f32()];
                        if off_by_the_shadow(off) {
                            window.resize(size(outer.width + px(off[0]), outer.height + px(off[1])));
                        }
                    }
                    true
                };
                match cx.update(look) {
                    Ok(true) => drawn += 1,
                    Ok(false) => {}
                    Err(_) => return,
                }
            }
            let _ = cx.update(|window, cx| {
                this.update(cx, |app, cx| {
                    app.opened = true;
                    app.track_window(window, cx);
                    app.settle(window, cx);
                })
            });
        })
        .detach();
    }

    /// Remembers where the window is, so the next run opens it there.
    pub fn track_window(&mut self, window: &Window, cx: &gpui_kit::App) {
        if !self.opened {
            return;
        }
        let mut g = self.geom.clone().unwrap_or(WindowGeom { pos: None, size: START_SIZE, maximized: false });
        g.maximized = window.is_maximized();
        if !g.maximized {
            // The visible frame, without the room GPUI keeps around it for the shadow on Linux.
            let WindowBounds::Windowed(b) = window.inner_window_bounds() else { return };
            let (at, room) = ([b.origin.x.as_f32(), b.origin.y.as_f32()], [b.size.width.as_f32(), b.size.height.as_f32()]);
            // A minimised window is parked far outside the screen, and has no size worth keeping.
            if at[0] <= -10000.0 || at[1] <= -10000.0 || room[0] < 100.0 || room[1] < 100.0 {
                return;
            }
            g.size = room;
            // Wayland does not tell a window where it is. Where the desktop draws the frame there is no shadow, but the
            // next run opens the window as if there was: that is made up for here, or the window would wander.
            if cx.compositor_name() != "Wayland" {
                let bare = matches!(window.window_decorations(), gpui_kit::Decorations::Server);
                let corner = window.display(cx).map(|d| platform::screen_corner(&*d)).unwrap_or_default();
                let at = [at[0] + corner.x.as_f32(), at[1] + corner.y.as_f32()];
                g.pos = Some(if bare { at.map(|side| side + SHADOW / 2.0) } else { at });
            }
        }
        if self.geom.as_ref() != Some(&g) {
            self.geom = Some(g);
            self.dirty = true;
        }
    }

    /// The text size in use, 1.0 for the normal one.
    pub fn zoom(&self) -> f32 {
        zoom_of(&self.set)
    }

    /// Puts the colours and the text size on: after a choice, or when the system changes its appearance.
    pub fn dress(&self, cx: &mut Context<Self>) {
        crate::skin::apply(self.set.mode, self.set.accent, self.zoom(), cx);
        cx.notify();
    }

    /// Changes the text size, remembers it, and makes the window large enough for it: the layout needs the same room
    /// in points however large the points are, so the window grows with the text.
    pub fn set_zoom(&mut self, zoom: f32, window: &mut Window, cx: &mut Context<Self>) {
        // Steps of a tenth, as the shortcuts of other programs do.
        let zoom = ((zoom * 10.0).round() / 10.0).clamp(*ZOOM_RANGE.start(), *ZOOM_RANGE.end());
        if (zoom - self.zoom()).abs() < 0.001 {
            return;
        }
        self.set.zoom = Some(zoom);
        self.dirty = true;
        self.dress(cx);
        if !window.is_maximized() && !window.is_fullscreen() {
            let min = least_size(zoom, window.display(cx).map(|d| d.bounds().size));
            let (outer, inner) = (window.bounds().size, window.inner_window_bounds().get_bounds().size);
            let wanted = size(inner.width.max(min.width), inner.height.max(min.height));
            if wanted != inner {
                window.resize(size(wanted.width + outer.width - inner.width, wanted.height + outer.height - inner.height));
            }
        }
    }

    /// Writes the settings a moment after the last change, not on every step of a slider.
    pub fn save_if_due(&mut self, force: bool) {
        if self.dirty && (force || self.last_save.elapsed() > SAVE_AFTER) {
            self.set.window = self.geom.clone();
            self.set.save();
            self.dirty = false;
            self.last_save = Instant::now();
        }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// After the settings changed in the window: fix impossible combinations and say so.
    pub fn after_settings_edit(&mut self, before: &EncodeSettings) {
        if self.set.encode == *before {
            return;
        }
        self.dirty = true;
        let container_changed = self.set.encode.container != before.container;
        let replaced = self.set.encode.normalize();
        if container_changed {
            self.note = replaced.then(|| crate::strings::CHANGED_FOR_FORMAT.to_string());
        }
    }

    pub fn out_dir_for_display(&self) -> PathBuf {
        match (&self.src, self.set.dest_mode) {
            (Src::Ready(s), _) => self.set.output_path(&s.info.path),
            (_, _) => self.set.out_dir(),
        }
    }

    /// True when the folder the user chose is the one the system's ffmpeg is in.
    #[cfg(not(windows))]
    pub fn using_system_tools(&self) -> bool {
        let dir = self.set.ffmpeg_dir.as_deref();
        dir.is_some() && self.system_tools.as_ref().and_then(|t| t.ffmpeg.parent()) == dir
    }

    pub fn using_custom_tools(&self) -> bool {
        self.set.ffmpeg_dir.as_deref().and_then(|d| deps::locate(Some(d))).is_some_and(|t| self.tools() == Some(&t))
    }

    /// Keeps what was taken away for a few seconds.
    fn keep_for_undo(&mut self, what: Undo) {
        self.undo = Some((what, Instant::now() + UNDO_FOR));
    }

    /// Drops the undo and the toast once their time is up.
    pub fn expire_notices(&mut self) {
        let now = Instant::now();
        if self.undo.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.undo = None;
        }
        if self.toast.as_ref().is_some_and(|t| now >= t.until) {
            self.toast = None;
        }
    }

    pub fn toast(&mut self, title: &str, detail: &str, warn: bool, view_queue: bool) {
        self.toast = Some(Toast { title: title.into(), detail: detail.into(), warn, view_queue, until: Instant::now() + TOAST_FOR });
    }

    /// Makes the queue button glow, so the eye finds where the job went.
    pub fn flash_queue(&mut self) {
        self.queue_flash = Some(Instant::now());
    }

    /// How much the queue button glows now, from 1 down to 0. `still` is for a system that asks for less motion: the
    /// toast says it was added, the glow is only for those who can stand it.
    pub fn flash_level(&self, still: bool) -> f32 {
        let Some(at) = self.queue_flash else { return 0.0 };
        if still {
            return 0.0;
        }
        let t = at.elapsed().as_secs_f32() / FLASH_FOR.as_secs_f32();
        if t >= 1.0 { 0.0 } else { (1.0 - t) * (1.0 - t) }
    }

    /// What the Undo line says, if there is one.
    pub fn undo_text(&self) -> Option<String> {
        self.undo.as_ref().map(|(u, _)| match u {
            Undo::Item(..) => crate::strings::REMOVED_ONE.to_string(),
            Undo::Finished(v) => {
                format!("{} finished {} {}", v.len(), if v.len() == 1 { "job" } else { "jobs" }, crate::strings::REMOVED_MANY)
            }
            Undo::Source(_) => crate::strings::CLOSED_FILE.to_string(),
        })
    }

    pub fn remove_item(&mut self, id: u64) {
        if let Some((item, at)) = self.queue.take(id) {
            self.queue_save();
            self.keep_for_undo(Undo::Item(item, at));
        }
    }

    pub fn clear_finished(&mut self) {
        let taken = self.queue.take_finished();
        if taken.is_empty() {
            return;
        }
        self.queue_save();
        self.keep_for_undo(Undo::Finished(taken));
    }

    /// Closes the file in the window. A file that was read can be got back; a failure has nothing to keep.
    pub fn close_source(&mut self) {
        let old = std::mem::replace(&mut self.src, Src::Empty);
        self.reset_note();
        if matches!(old, Src::Ready(_)) {
            self.keep_for_undo(Undo::Source(Box::new(old)));
        }
    }

    pub fn undo(&mut self) {
        let Some((what, _)) = self.undo.take() else { return };
        match what {
            Undo::Item(item, at) => {
                self.queue.put_back(item, at);
                self.queue_save();
            }
            Undo::Finished(taken) => {
                for (item, at) in taken {
                    self.queue.put_back(item, at);
                }
                self.queue_save();
            }
            Undo::Source(src) => {
                // Only if the window is still empty: a file opened since is not thrown away.
                if matches!(self.src, Src::Empty) {
                    self.src = *src;
                }
            }
        }
    }

    pub fn reset_note(&mut self) {
        self.note = None;
    }

    pub fn dest_mode_next(&self) -> bool {
        self.set.dest_mode == DestMode::NextToSource
    }
}

fn queue_file() -> PathBuf {
    deps::data_dir().join("queue.json")
}

/// Keeps the log of each encode next to the program's other data, the newest 30.
fn save_log(name: &str, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let dir = deps::data_dir().join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    let _ = std::fs::write(dir.join(format!("{stamp}-{safe}.log")), lines.join("\n"));
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.sort();
    let extra = files.len().saturating_sub(30);
    for old in files.into_iter().take(extra) {
        let _ = std::fs::remove_file(old);
    }
}

pub fn open_path(p: &Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("/usr/bin/open").arg(p).spawn();
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

/// Opens the folder with the file selected.
pub fn reveal(p: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn();
    }
    #[cfg(not(windows))]
    crate::platform::reveal(p);
}

pub fn container_note(c: Container) -> &'static str {
    use crate::strings as s;
    match c {
        Container::Mp4 => s::FORMAT_NOTE_MP4,
        Container::Mkv => s::FORMAT_NOTE_MKV,
        Container::WebM => s::FORMAT_NOTE_WEBM,
        _ => s::FORMAT_NOTE_AUDIO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_goes_back_to_the_screen_it_was_on() {
        let area = |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
        let two = [("main", area(0.0, 0.0, 1920.0, 1080.0)), ("left", area(-1280.0, 200.0, 1280.0, 1024.0))];
        assert_eq!(screen_with([400.0, 100.0], START_SIZE, two), Some("main"));
        assert_eq!(screen_with([-1200.0, 300.0], START_SIZE, two), Some("left"));
        // Most of it is on the left, and a corner on the main one.
        assert_eq!(screen_with([-700.0, 250.0], START_SIZE, two), Some("left"));
        assert_eq!(screen_with([2500.0, 100.0], START_SIZE, two), None, "that screen was unplugged");
        // The second is twice as sharp, and its points start again from the middle of the first.
        let mixed = [("main", area(0.0, 0.0, 1920.0, 1080.0)), ("sharp", area(960.0, 0.0, 1920.0, 1080.0))];
        assert_eq!(screen_with([1200.0, 100.0], START_SIZE, mixed), Some("sharp"));
        assert_eq!(screen_with([500.0, 100.0], START_SIZE, mixed), Some("main"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn only_the_room_of_the_shadow_is_given_back() {
        assert!(off_by_the_shadow([SHADOW, SHADOW]));
        assert!(off_by_the_shadow([-SHADOW, -SHADOW]));
        // The desktop, or whoever holds the mouse, chose this size.
        for off in [[0.0, 0.0], [SHADOW, 0.0], [SHADOW, -SHADOW], [120.0, 60.0]] {
            assert!(!off_by_the_shadow(off), "{off:?}");
        }
    }

    fn src(duration: Option<f64>) -> Source {
        Source::new(SourceInfo { duration, audio: vec![Default::default(), Default::default()], ..Default::default() }, &Default::default())
    }

    #[test]
    fn the_range_boxes_make_a_range() {
        let mut s = src(Some(600.0));
        assert_eq!(s.range(), Ok(None));
        s.start = "1:30".into();
        assert_eq!(s.range(), Ok(Some((90.0, 600.0))), "an empty end means the end of the file");
        s.end = "2:00".into();
        assert_eq!(s.range(), Ok(Some((90.0, 120.0))));
        s.end = "99:00".into();
        assert_eq!(s.range(), Ok(Some((90.0, 600.0))), "an end past the file is cut at the file");
        s.start.clear();
        s.end = "30".into();
        assert_eq!(s.range(), Ok(Some((0.0, 30.0))));
    }

    #[test]
    fn bad_times_say_which_box_is_wrong() {
        let mut s = src(Some(60.0));
        s.start = "abc".into();
        assert_eq!(s.range(), Err(crate::strings::RANGE_BAD_START));
        s.start = "5".into();
        s.end = "1:xx".into();
        assert_eq!(s.range(), Err(crate::strings::RANGE_BAD_END));
    }

    #[test]
    fn all_tracks_start_selected_and_the_selection_is_by_position() {
        let mut s = src(None);
        assert_eq!(s.audio_selection(), vec![0, 1]);
        s.audio_on[0] = false;
        assert_eq!(s.audio_selection(), vec![1]);
    }
}
