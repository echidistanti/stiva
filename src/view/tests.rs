//! The window driven without a screen: what is put away when the program ends, the keyboard on the numbers and in the
//! fields, the files let go on what lies over the window.

use super::*;
use crate::app::{Run, Setup, Tab};
use crate::deps::{Tools, data_dir};
use crate::encode::{self, Job};
use crate::settings::Settings;
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    Action as KeyAction, AnyWindowHandle, EntityInputHandler as _, FileDropEvent, InputEvent as _, TestAppContext, WeakEntity, size,
};

/// The window and the one who uses it. Each gesture is an update of its own, because what follows from it happens when
/// the update ends.
struct Stage<'a> {
    cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
    /// Weak, so the state goes away with the window as it does in the program.
    app: WeakEntity<Stiva>,
}

impl<'a> Stage<'a> {
    /// With the settings in view, on the tab of the video. The ffmpeg it knows is not there.
    fn new(cx: &'a mut TestAppContext) -> Stage<'a> {
        // The thread that reads a file reports whenever it is ready.
        cx.executor().allow_parking();
        cx.update(|cx| {
            gpui_kit::init(cx);
            skin::apply(Mode::Dark, Accent::default(), 1.0, cx);
            bind_keys(cx);
        });
        let set = Settings { customize: true, ..Default::default() };
        let mut app = None;
        let window = cx.open_window(size(px(1100.0), px(1000.0)), |window, cx| {
            let view = cx.new(|cx| Stiva::new(set, vec![], window, cx));
            view.update(cx, |app, _| {
                app.setup = Setup::Ready(Tools { ffmpeg: "no-ffmpeg".into(), ffprobe: "no-ffprobe".into() });
                app.tab = Tab::Video;
            });
            app = Some(view.downgrade());
            Root::new(view, window, cx)
        });
        let mut stage = Stage { cx, window: window.into(), app: app.expect("the window was built") };
        // Focus arrives only in a window that is in front.
        stage.window(|window, _| window.activate_window());
        stage.settle();
        stage
    }

    fn window<R>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let out = self.cx.update_window(self.window, |_, window, cx| act(window, cx)).unwrap();
        self.cx.run_until_parked();
        out
    }

    /// Draws until nothing moves any more: a control that hands the focus on needs a second frame.
    fn settle(&mut self) {
        for _ in 0..3 {
            self.window(|window, cx| window.render_frame(cx));
        }
    }

    fn press(&mut self, key: &str) {
        self.window(|window, cx| window.press(key, cx));
        self.settle();
    }

    fn input(&mut self, text: &str) {
        self.window(|window, cx| window.input(text, cx));
        self.settle();
    }

    /// Reads or changes the state of the window.
    fn app<R>(&mut self, act: impl FnOnce(&mut Stiva, &mut Window, &mut Context<Stiva>) -> R) -> R {
        let app = self.app.upgrade().expect("the window is open");
        let out = self.window(|window, cx| {
            app.update(cx, |app, cx| {
                cx.notify();
                act(app, window, cx)
            })
        });
        drop(app);
        out
    }

    fn number(&mut self) -> Option<Num> {
        self.settle();
        self.app(|app, _, _| app.parts.number)
    }

    fn quality(&mut self) -> u32 {
        self.app(|app, _, _| app.set.encode.crf)
    }

    /// Lets `file` go on the window, as the file manager would.
    fn drop_file(&mut self, x: f32, y: f32, file: &std::path::Path) {
        let position = point(px(x), px(y));
        let paths = ExternalPaths([file.to_path_buf()].into_iter().collect());
        for event in [FileDropEvent::Entered { position, paths }, FileDropEvent::Submit { position }] {
            self.window(|window, cx| {
                window.dispatch_event(event.to_platform_input(), cx);
            });
            self.settle();
        }
    }
}

/// Starts an encode that goes on, with half a file on the disk, and changes a setting that is not written yet. Gives the
/// name of the half file.
fn at_work(stage: &mut Stage) -> PathBuf {
    let dir = data_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let job = Job { out: dir.join("film.mp4"), ..Default::default() };
    let half = job.part_path();
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = encode::start(job.clone(), "no-ffmpeg".into(), move |e| {
        let _ = tx.send(e);
    });
    // There is no ffmpeg, so the thread is over soon; the window still thinks it runs.
    while rx.recv().is_ok() {}
    std::fs::write(&half, b"half").unwrap();
    stage.app(|app, _, _| {
        let item = app.queue.add(job.clone());
        app.queue.get_mut(item).unwrap().state = State::Running;
        app.run = Some(Run {
            id: 1,
            item,
            handle,
            job,
            progress: None,
            started: Instant::now(),
            log: vec![],
            paused_at: None,
            paused_before: Duration::ZERO,
        });
        app.set.zoom = Some(1.3);
        app.mark_dirty();
    });
    half
}

/// Whether the half file is gone, the job waits for the next time and the settings are written.
fn all_put_away(half: &std::path::Path) {
    assert!(!half.exists(), "the half file is still there");
    let queue = std::fs::read_to_string(data_dir().join("queue.json")).expect("the queue is written");
    assert!(queue.contains("Waiting") && !queue.contains("Running"), "{queue}");
    assert_eq!(Settings::load().zoom, Some(1.3));
}

#[gpui_kit::test]
fn the_work_is_put_away_when_the_system_ends_the_program(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    let half = at_work(&mut stage);
    // The Dock of macOS, or a session that ends: the window is still there, and nobody asks it.
    stage.cx.update(|cx| cx.shutdown());
    all_put_away(&half);
}

#[gpui_kit::test]
fn the_work_is_put_away_when_the_window_is_taken_away(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    let half = at_work(&mut stage);
    stage.window(|window, _| window.remove_window());
    assert!(stage.app.upgrade().is_none(), "the state goes with the window");
    all_put_away(&half);
}

#[gpui_kit::test]
fn closing_asks_first_and_puts_the_work_away_once(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    let half = at_work(&mut stage);
    assert!(!stage.app(|app, _, cx| app.may_close(cx)));
    assert!(half.exists() && stage.app(|app, _, _| app.confirm_quit && app.run.is_some()));
    assert!(stage.app(|app, _, cx| {
        app.quit();
        app.may_close(cx)
    }));
    all_put_away(&half);
    let queue = data_dir().join("queue.json");
    std::fs::remove_file(&queue).unwrap();
    stage.window(|window, _| window.remove_window());
    stage.cx.update(|cx| cx.shutdown());
    assert!(!queue.exists(), "written a second time");
}

#[gpui_kit::test]
fn a_number_reached_with_tab_is_typed_at_once(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    let mut presses = 0;
    while stage.number() != Some(Num::Quality) {
        presses += 1;
        assert!(presses < 80, "Tab never reached the number");
        stage.press("tab");
    }
    // All of it is selected, so what is typed takes its place.
    stage.input("30");
    assert_eq!(stage.quality(), 30);
    stage.press("up");
    assert_eq!(stage.quality(), 31);
    stage.press("down");
    stage.press("down");
    assert_eq!(stage.quality(), 29);
    stage.press("tab");
    assert_ne!(stage.number(), Some(Num::Quality));
    stage.press("shift-tab");
    assert_eq!(stage.number(), Some(Num::Quality));
    stage.press("enter");
    assert_eq!((stage.number(), stage.quality()), (None, 29));
}

#[gpui_kit::test]
fn what_is_being_typed_is_not_taken_away(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    let extra = stage.app(|app, _, _| app.parts.extra.clone());
    stage.window(|window, cx| extra.update(cx, |field, cx| field.focus(window, cx)));
    stage.settle();
    stage.input("-x");
    assert_eq!(stage.app(|app, _, _| app.set.encode.extra_video.clone()), "-x");
    // A dead key: its accent stands in the field until the letter comes.
    stage.window(|window, cx| extra.update(cx, |field, cx| field.replace_and_mark_text_in_range(None, "`", None, window, cx)));
    stage.settle();
    assert_eq!(stage.window(|_, cx| extra.read(cx).value()), "-x`");
    // A preset does change the field.
    stage.app(|app, _, _| app.set.encode.extra_video = "-tune film".into());
    stage.settle();
    assert_eq!(stage.window(|_, cx| extra.read(cx).value()), "-tune film");
}

#[test]
fn a_field_gives_way_to_the_settings_only_when_they_changed() {
    assert!(stale("old", "new", "old", false));
    assert!(stale("old", "new", "old", true), "the program changed it");
    assert!(!stale("e`", "e", "e", true), "an accent on its way");
    assert!(stale("e`", "e", "e", false), "nobody is typing in it");
    assert!(!stale("crop=10 ", "crop=10", "crop=1", true), "only a space at the end");
}

#[gpui_kit::test]
fn files_are_taken_on_the_options_and_on_a_question(cx: &mut TestAppContext) {
    let dir = data_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let mut stage = Stage::new(cx);
    let opened = |stage: &mut Stage| {
        stage.app(|app, _, _| match &app.src {
            Src::Scanning(p) | Src::Failed(p, _) => Some(p.clone()),
            _ => None,
        })
    };
    let (first, second) = (dir.join("first.mp4"), dir.join("second.mp4"));
    std::fs::write(&first, b"x").unwrap();
    std::fs::write(&second, b"x").unwrap();
    stage.app(|app, _, _| app.show_options = true);
    stage.settle();
    stage.drop_file(780.0, 130.0, &first);
    assert_eq!(opened(&mut stage), Some(first));
    stage.app(|app, _, _| app.confirm_quit = true);
    stage.settle();
    stage.drop_file(550.0, 900.0, &second);
    assert_eq!(opened(&mut stage), Some(second));
}

#[test]
fn a_menu_shows_the_usual_key_for_cut_copy_and_paste() {
    // Of the keys bound to an action it shows the last.
    let bound = keys();
    let last = |action: &dyn KeyAction| {
        let key = bound.iter().rfind(|b| b.action().partial_eq(action)).unwrap().keystrokes()[0].inner();
        let main = if cfg!(target_os = "macos") { key.modifiers.platform } else { key.modifiers.control };
        main.then(|| key.key.clone()).unwrap_or_default()
    };
    assert_eq!([last(&Cut), last(&Copy), last(&Paste)], ["x", "c", "v"]);
}

fn ticks(stage: &mut Stage<'_>) -> (Vec<bool>, Vec<bool>) {
    stage.app(|app, _, _| match &app.src {
        Src::Ready(src) => (src.audio_on.clone(), src.subs_on.clone()),
        _ => panic!("the file is open"),
    })
}

#[gpui_kit::test]
fn the_track_rules_tick_the_open_file_and_choose_again_for_the_queue(cx: &mut TestAppContext) {
    use crate::app::Source;
    use crate::probe::{AudioTrack, SourceInfo, SubTrack, VideoInfo};
    let mut stage = Stage::new(cx);
    let audio = |lang: &str| AudioTrack { lang: lang.into(), ..Default::default() };
    let sub = |forced| SubTrack { lang: "ita".into(), codec: "subrip".into(), forced, ..Default::default() };
    let info = SourceInfo {
        video: Some(VideoInfo::default()),
        audio: vec![audio("eng"), audio("ita")],
        subs: vec![sub(false), sub(true)],
        ..Default::default()
    };
    let waiting = Job {
        src: info.clone(),
        audio_sel: vec![0, 1],
        sub_sel: vec![0, 1],
        settings: Default::default(),
        range: None,
        out: std::env::temp_dir().join("stiva-tracks-test.mp4"),
    };
    let id = stage.app(|app, _, _| {
        app.tab = Tab::Tracks;
        app.src = Src::Ready(Source { info, audio_on: vec![true; 2], subs_on: vec![true; 2], start: String::new(), end: String::new() });
        app.queue.add(waiting)
    });
    // Typed in the tab: the open file follows at once.
    let field = stage.app(|app, _, _| app.parts.audio_langs.clone());
    stage.window(|window, cx| field.update(cx, |field, cx| field.focus(window, cx)));
    stage.settle();
    stage.input("ita");
    assert_eq!(stage.app(|app, _, _| app.set.tracks.audio_langs.clone()), "ita");
    assert_eq!(ticks(&mut stage), (vec![false, true], vec![true, true]));
    stage.app(|app, window, cx| app.act(Action::FlipForcedOnly, window, cx));
    assert_eq!(ticks(&mut stage), (vec![false, true], vec![false, true]));
    // The file waiting keeps what it had until the rules are applied to the queue.
    let chosen = |stage: &mut Stage| stage.app(|app, _, _| app.queue.get(id).map(|i| (i.job.audio_sel.clone(), i.job.sub_sel.clone())));
    assert_eq!(chosen(&mut stage), Some((vec![0, 1], vec![0, 1])));
    stage.app(|app, window, cx| app.act(Action::ApplyTrackRules, window, cx));
    assert_eq!(chosen(&mut stage), Some((vec![1], vec![1])));
    // The rules are saved with the settings and shown again in the field.
    stage.app(|app, _, _| app.set.tracks.audio_langs = "jpn".into());
    stage.settle();
    assert_eq!(stage.window(|_, cx| field.read(cx).value()), "jpn");
}

#[gpui_kit::test]
fn the_look_is_chosen_in_the_options(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.app(|app, window, cx| app.act(Action::Look(Mode::Dark), window, cx));
    assert!(skin::is_dark());
    stage.app(|app, window, cx| {
        app.show_options = true;
        app.act(Action::Look(Mode::Light), window, cx);
        app.act(Action::Tint(Accent::Green), window, cx);
    });
    assert!(!skin::is_dark());
    stage.settle();
    assert_eq!(stage.app(|app, _, _| (app.set.mode, app.set.accent)), (Mode::Light, Accent::Green));
}
