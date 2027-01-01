//! The queue page: the jobs that wait and the one that runs, or the ones that ended, a card for each. A card opens on
//! the tracks the job keeps.

use super::source::{audio_label, file_name, sub_label, video_line};
use super::{Action, on};
use crate::app::{QueueTab, Run, Stiva};
use crate::brand::{ACCENT, ACCENT_TEXT};
use crate::controls::{ROW, Tabs, button, card, chevron, close, empty_icon, line, menu_line, muted, press, strong, tab, tick};
use crate::encode::Job;
use crate::icons::Glyph;
use crate::model::{AudioCodec, Container};
use crate::probe::{human_change, human_duration};
use crate::queue::{self, Item, State};
use crate::skin::{
    DANGER, Ink, Kind, LINE, MUTED, STRONG, SUCCESS, T_BODY, T_CAPTION, T_HEADING, T_SMALL, TEXT, WARN, bar, col, u, whole_on_hover,
};
use crate::strings as s;
use gpui_kit::component::{h_flex, menu::DropdownMenu as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, Role, SharedString, Stateful, Window, div};

/// A text of a card. Not one to select: that would take the click the card answers.
fn text(t: impl Into<SharedString>, size: f32, color: Ink) -> Div {
    let t: SharedString = t.into();
    div().text_size(u(size)).text_color(col(color)).child(t)
}

fn grey(t: impl Into<SharedString>) -> Div {
    text(t, T_CAPTION, MUTED)
}

/// A text of a card that stops at the edge, and shows whole under the pointer when it was cut.
fn clipped(id: impl Into<ElementId>, t: impl Into<SharedString>, size: f32, color: Ink) -> Stateful<Div> {
    let t: SharedString = t.into();
    whole_on_hover(text(t.clone(), size, color).min_w_0().truncate(), id, t, size)
}

impl Stiva {
    pub(super) fn queue_page(&self, _: &mut Window, cx: &Context<Self>) -> Div {
        let want_open = self.qtab == QueueTab::Queued;
        let items: Vec<&Item> = self.queue.items.iter().filter(|i| i.state.is_open() == want_open).collect();
        let page = v_flex().child(self.queue_tabs(cx));
        if items.is_empty() {
            let center = v_flex().items_center().pt(u(40.0));
            return page.child(if want_open {
                center
                    .child(empty_icon(false))
                    .child(div().pt(u(12.0)).child(strong(s::QUEUE_EMPTY_TITLE, T_HEADING)))
                    .child(div().pt(u(6.0)).child(muted(s::QUEUE_EMPTY).text_center()))
                    .child(
                        h_flex().pt(u(20.0)).child(
                            button("open-here", (Glyph::FolderOpen, s::OPEN_FILE), Kind::Soft, cx)
                                .tooltip(s::TIP_OPEN)
                                .on_click(on(cx, || Action::OpenPicker)),
                        ),
                    )
            } else {
                center.child(muted(s::COMPLETED_EMPTY))
            });
        }
        page.child(v_flex().pt(u(16.0)).pb(u(14.0)).gap(u(14.0)).children(items.into_iter().map(|i| self.queue_card(i, cx))))
    }

    fn queue_tabs(&self, cx: &Context<Self>) -> Div {
        let (open, finished, waiting) = (self.queue.open(), self.queue.finished(), self.queue.waiting());
        let presets: Vec<String> = self.builtin.iter().chain(self.user_presets.iter()).map(|p| p.name.clone()).collect();
        let tabs = [
            ("queued", QueueTab::Queued, format!("{} ({open})", s::TAB_QUEUED)),
            ("completed", QueueTab::Completed, format!("{} ({finished})", s::TAB_COMPLETED)),
        ];
        let app = cx.weak_entity();
        h_flex()
            .items_end()
            .gap(u(4.0))
            .border_b_1()
            .border_color(col(LINE))
            .children(
                tabs.map(|(id, t, name)| {
                    tab(id, name, Tabs::Part, self.qtab == t, 0, 0.0, true).on_click(on(cx, move || Action::ShowTab(t)))
                }),
            )
            .child(div().flex_1())
            // At the right, as they are read: what the tab offers, then what to do when everything is done.
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap(u(8.0))
                    // Clear of the rule, which only the tabs stand on.
                    .pb(u(6.0))
                    // One preset for everything that has not started yet.
                    .when(self.qtab == QueueTab::Queued && waiting > 0, |r| {
                        let change = button("change-preset", (Glyph::SlidersHorizontal, s::CHANGE_PRESET), Kind::Soft, cx)
                            .tooltip(s::TIP_CHANGE_PRESET);
                        r.child(change.dropdown_menu(move |menu, _, _| {
                            presets.iter().fold(menu, |menu, name| {
                                let (app, name) = (app.clone(), name.clone());
                                menu.item(menu_line(name.clone()).on_click(move |_, window, cx| {
                                    let _ = app.update(cx, |app, cx| app.act(Action::ChangeQueuePreset(name.clone()), window, cx));
                                }))
                            })
                        }))
                    })
                    .when(self.qtab == QueueTab::Completed && finished > 0, |r| {
                        r.child(
                            button("clear", (Glyph::ListX, s::CLEAR_COMPLETED), Kind::Ghost, cx).on_click(on(cx, || Action::ClearFinished)),
                        )
                    })
                    .child(self.when_done_box("when-done-queue", cx)),
            )
    }

    /// The whole card answers a click and opens on the tracks; its buttons keep their own clicks. Reached with the
    /// keyboard it is a button that shows or hides the tracks.
    fn queue_card(&self, item: &Item, cx: &Context<Self>) -> impl IntoElement + use<> {
        let id = item.id;
        let open = self.expanded.contains(&id);
        let name = file_name(&item.job.src.path);
        let group: SharedString = format!("job-{id}").into();
        press(group.clone(), Role::Button, name.clone(), true)
            .aria_expanded(open)
            .group(group.clone())
            .flex_col()
            .items_stretch()
            .justify_start()
            .w_full()
            .rounded(gpui_kit::px(12.0))
            .on_click(on(cx, move || Action::ToggleItem(id)))
            .child(
                card(LINE)
                    .group_hover(group.clone(), |s| s.border_color(col(MUTED)))
                    .child(
                        h_flex()
                            .items_start()
                            .gap(u(8.0))
                            // The name at the left, then what can be done with the job at the right, as they are read.
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .h(u(ROW))
                                    .gap(u(6.0))
                                    .child(chevron(open, group))
                                    .child(clipped("name", name, T_BODY, STRONG)),
                            )
                            .child(self.queue_buttons(item, cx)),
                    )
                    .child(self.queue_state(item, cx).pt(u(8.0)))
                    .when(open, |c| c.child(job_tracks(&item.job))),
            )
    }

    fn queue_buttons(&self, item: &Item, cx: &Context<Self>) -> Div {
        let id = item.id;
        let row = h_flex().flex_shrink_0().min_h(u(ROW)).gap(u(8.0));
        let remove = || close(("remove", id), s::REMOVE).on_click(on(cx, move || Action::RemoveItem(id)));
        match &item.state {
            State::Waiting => row.child(grey(s::WAITING)).child(remove()),
            State::Running if self.run.as_ref().is_some_and(Run::is_paused) => row.child(text(s::PAUSED, T_CAPTION, WARN)),
            State::Running => row.child(text(s::ENCODING, T_CAPTION, ACCENT_TEXT)),
            State::Done { out, .. } => {
                let (show, play) = (out.clone(), out.clone());
                row.child(
                    button(("reveal", id), (Glyph::FolderSearch, s::SHOW_IN_FOLDER), Kind::Soft, cx)
                        .on_click(on(cx, move || Action::Reveal(show.clone()))),
                )
                .child(
                    button(("play", id), (Glyph::Play, s::PLAY), Kind::Primary, cx)
                        .on_click(on(cx, move || Action::OpenFile(play.clone()))),
                )
                .child(remove())
            }
            State::Failed(_) | State::Stopped | State::Skipped(_) => row
                .child(
                    button(("again", id), (Glyph::RotateCw, s::RUN_AGAIN), Kind::Soft, cx).on_click(on(cx, move || Action::RetryItem(id))),
                )
                .child(remove()),
        }
    }

    /// What became of the job, or what it will do.
    fn queue_state(&self, item: &Item, cx: &Context<Self>) -> Div {
        // The preset the job was set up with leads, so a queue of many files reads at a glance.
        let preset = self.preset_name_for(&item.job.settings).unwrap_or(s::PRESET_CUSTOM);
        let summary = format!("{preset} \u{b7} {}", queue::summary(&item.job.settings));
        let lines = v_flex().gap(u(6.0));
        match &item.state {
            State::Done { bytes, secs, .. } => {
                let what = format!("{} · {} · {summary}", human_change(item.job.src.size, *bytes), human_duration(*secs));
                lines.child(
                    h_flex()
                        .h(u(ROW))
                        .gap(u(8.0))
                        .child(text(s::DONE, T_CAPTION, SUCCESS).flex_shrink_0())
                        .child(clipped("done", what, T_CAPTION, MUTED)),
                )
            }
            State::Failed(why) => lines.child(text(why.clone(), T_CAPTION, DANGER)).child(grey(summary)),
            State::Stopped => lines.child(grey(format!("{} · {summary}", s::STOPPED_SHORT))),
            State::Skipped(p) => {
                lines.child(text(s::SKIPPED_EXISTS, T_CAPTION, WARN)).child(clipped("skipped", p.display().to_string(), T_CAPTION, MUTED))
            }
            State::Waiting => lines.child(grey(summary)).child(clipped("out", format!("to {}", item.job.out.display()), T_CAPTION, MUTED)),
            State::Running => {
                let Some(run) = self.run.as_ref().filter(|r| r.item == item.id) else { return lines.child(grey(summary)) };
                let frac = run.progress.and_then(|p| p.fraction(run.job.span()));
                let mut parts = vec![];
                if let Some(p) = run.progress.filter(|p| p.passes > 1) {
                    parts.push(format!("pass {} of {}", p.pass, p.passes));
                }
                if let Some(f) = frac {
                    parts.push(format!("{}%", (f * 100.0).floor() as u32));
                }
                if let Some(eta) = run.eta() {
                    parts.push(format!("{} left", human_duration(eta)));
                }
                if let Some(p) = run.progress.filter(|p| p.fps > 0.0) {
                    parts.push(format!("{:.1} fps", p.fps));
                }
                lines
                    .child(grey(summary))
                    .child(div().pt(u(4.0)).child(bar("job-progress", frac, ACCENT, cx)))
                    .child(grey(parts.join(" · ")).min_h(u(18.0)))
            }
        }
    }
}

/// One track of the file a job reads, as an opened card lists it.
#[derive(Debug, PartialEq)]
struct TrackRow {
    text: String,
    /// It goes into the new file.
    kept: bool,
}

/// The tracks of one kind, with how many of them go into the new file.
#[derive(Debug, PartialEq)]
struct TrackGroup {
    title: &'static str,
    rows: Vec<TrackRow>,
    /// Why none of them is kept, when that is up to the format or the settings and not to the user's choice.
    note: Option<&'static str>,
}

impl TrackGroup {
    fn kept(&self) -> usize {
        self.rows.iter().filter(|r| r.kept).count()
    }
}

/// What a job takes from its file: the picture, the audio tracks and the subtitles, each kept or left out.
/// It goes by what the encode will really write, so a track that was ticked but cannot go in the format shows as left out.
fn track_groups(job: &Job) -> Vec<TrackGroup> {
    let (info, c) = (&job.src, job.settings.container);
    let mut groups = vec![];
    if let Some(line) = video_line(info) {
        let kept = !c.audio_only();
        groups.push(TrackGroup {
            title: s::TRACKS_VIDEO,
            rows: vec![TrackRow { text: line, kept }],
            note: (!kept).then_some(s::TRACKS_AUDIO_ONLY),
        });
    }
    let audio = job.kept_audio();
    groups.push(TrackGroup {
        title: s::AUDIO_TRACKS,
        rows: info.audio.iter().enumerate().map(|(i, t)| TrackRow { text: audio_label(i, t), kept: audio.contains(&i) }).collect(),
        note: if info.audio.is_empty() {
            Some(s::NO_AUDIO)
        } else if job.settings.audio_codec == AudioCodec::None {
            Some(s::TRACKS_NO_AUDIO)
        } else {
            None
        },
    });
    if !info.subs.is_empty() {
        let subs = job.kept_subs();
        let holds_subs = matches!(c, Container::Mkv | Container::Mp4);
        let rows = info
            .subs
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let mut text = sub_label(i, t);
                // Ticked, but MP4 cannot take pictures of text.
                if holds_subs && job.sub_sel.contains(&i) && !t.fits(c) {
                    text = format!("{text} ({})", s::SUBTITLE_PICTURES);
                }
                TrackRow { text, kept: subs.contains(&i) }
            })
            .collect();
        groups.push(TrackGroup { title: s::SUBTITLE_TRACKS, rows, note: (!holds_subs).then_some(s::SUBTITLE_NONE_HERE) });
    }
    groups
}

/// The opened part of a card: the tracks the job keeps, and the part of the file when it is not all of it. A list to
/// read, not controls: the lines sit closer than the rows of the settings.
fn job_tracks(job: &Job) -> Div {
    let row = || h_flex().h(u(18.0)).gap(u(8.0));
    let groups = track_groups(job).into_iter().map(|g| {
        let count = (g.rows.len() > 1).then(|| format!("{} {} {} {}", g.kept(), s::TRACKS_OF, g.rows.len(), s::TRACKS_KEPT));
        v_flex()
            .gap(u(3.0))
            .child(row().child(text(g.title, T_CAPTION, STRONG)).children(count.map(grey)))
            .children(g.note.map(|n| text(n, T_SMALL, WARN)))
            .children(g.rows.into_iter().enumerate().map(|(n, r)| {
                let label = clipped((g.title, n), r.text, T_CAPTION, if r.kept { TEXT } else { MUTED });
                row().child(tick(r.kept)).child(if r.kept { label } else { label.line_through() })
            }))
    });
    v_flex().mt(u(14.0)).pt(u(9.0)).border_t_1().border_color(col(LINE)).line_height(line()).child(
        v_flex().gap(u(7.0)).children(groups).children(job.range.map(|(a, b)| {
            let part = format!("{} {} {}", human_duration(a), s::RANGE_TO, human_duration(b));
            row().child(text(s::TRACKS_PART, T_CAPTION, STRONG)).child(text(part, T_CAPTION, TEXT))
        })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EncodeSettings;
    use crate::probe::{AudioTrack, SourceInfo, SubTrack, VideoInfo};
    use std::path::PathBuf;

    fn job() -> Job {
        let audio = |lang: &str| AudioTrack { codec: "ac3".into(), channels: 6, lang: lang.into(), ..Default::default() };
        let sub = |codec: &str| SubTrack { codec: codec.into(), lang: "ita".into(), ..Default::default() };
        let src = SourceInfo {
            path: PathBuf::from("/in/film.mkv"),
            duration: Some(600.0),
            video: Some(VideoInfo { codec: "h264".into(), width: 1920, height: 1080, fps: 24.0, ..Default::default() }),
            audio: vec![audio("ita"), audio("eng"), audio("jpn")],
            subs: vec![sub("subrip"), sub("hdmv_pgs_subtitle")],
            ..Default::default()
        };
        Job {
            src,
            audio_sel: vec![0, 2],
            sub_sel: vec![0, 1],
            settings: EncodeSettings::default(),
            range: None,
            out: "/out/film.mp4".into(),
        }
    }

    fn kept(g: &TrackGroup) -> Vec<bool> {
        g.rows.iter().map(|r| r.kept).collect()
    }

    #[test]
    fn a_card_lists_every_track_and_marks_the_ones_that_go_in() {
        let g = track_groups(&job());
        assert_eq!(g.iter().map(|g| g.title).collect::<Vec<_>>(), [s::TRACKS_VIDEO, s::AUDIO_TRACKS, s::SUBTITLE_TRACKS]);
        assert_eq!(kept(&g[0]), [true]);
        assert_eq!(kept(&g[1]), [true, false, true]);
        assert_eq!(g[1].kept(), 2);
        assert!(g[1].rows[1].text.contains("eng"));
        // MP4 takes the text subtitles; the picture ones were ticked but cannot go in, and the card says so.
        assert_eq!(kept(&g[2]), [true, false]);
        assert!(g[2].rows[1].text.ends_with(&format!("({})", s::SUBTITLE_PICTURES)));
        assert!(g.iter().all(|g| g.note.is_none()));
    }

    #[test]
    fn what_the_settings_leave_out_shows_as_left_out_with_the_reason() {
        let mut j = job();
        j.settings.audio_codec = AudioCodec::None;
        j.settings.container = Container::WebM;
        let g = track_groups(&j);
        assert_eq!(kept(&g[1]), [false, false, false]);
        assert_eq!(g[1].note, Some(s::TRACKS_NO_AUDIO));
        assert_eq!(kept(&g[2]), [false, false]);
        assert_eq!(g[2].note, Some(s::SUBTITLE_NONE_HERE));
        assert!(!g[2].rows[1].text.contains(s::SUBTITLE_PICTURES), "the MP4 remark is for MP4 only");

        let mut j = job();
        j.settings.container = Container::Mp3;
        j.settings.normalize();
        let g = track_groups(&j);
        assert_eq!((kept(&g[0]), g[0].note), (vec![false], Some(s::TRACKS_AUDIO_ONLY)));
        assert_eq!(kept(&g[1]), [true, false, true]);
        assert_eq!(kept(&g[2]), [false, false]);
    }

    #[test]
    fn a_file_without_subtitles_has_no_subtitle_group_and_one_without_audio_says_so() {
        let mut j = job();
        j.src.subs.clear();
        j.src.audio.clear();
        j.audio_sel.clear();
        let g = track_groups(&j);
        assert_eq!(g.len(), 2);
        assert!(g[1].rows.is_empty());
        assert_eq!(g[1].note, Some(s::NO_AUDIO));
    }
}
