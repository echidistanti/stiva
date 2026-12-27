//! The card of the file: the invitation to open one, what it is once it is read, and which part of it to encode.

use super::{Action, Folded, on};
use crate::app::{Source, Src, Stiva};
use crate::brand::ACCENT;
use crate::controls::{button, card, check, close, edge, empty_icon, fold, folded, level, muted, say, strong, whole};
use crate::model::Container;
use crate::probe::{AudioTrack, SourceInfo, SubTrack, channel_name, human_bitrate, human_duration, human_size};
use crate::skin::{DANGER, DANGER_DIM, Kind, LINE, MUTED, ON_ACCENT, T_BODY, T_CAPTION, T_HEADING, T_TITLE, col, u, whole_on_hover};
use crate::strings as s;
use gpui_kit::component::{Sizable as _, h_flex, spinner::Spinner, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, div, px};
use std::path::Path;

/// Width of the card beside the settings.
pub const WIDTH: f32 = 340.0;

pub(super) fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub(super) fn video_line(info: &SourceInfo) -> Option<String> {
    let v = info.video.as_ref()?;
    let mut t = format!("{} {}x{}", v.codec.to_uppercase(), v.width, v.height);
    if v.fps > 0.0 {
        t.push_str(&format!(" {:.2} fps", v.fps).replace(".00 fps", " fps"));
    }
    Some(t)
}

pub(super) fn sub_label(i: usize, t: &SubTrack) -> String {
    let mut parts = vec![format!("Track {}", i + 1)];
    if !t.lang.is_empty() {
        parts.push(t.lang.clone());
    }
    if !t.title.is_empty() {
        parts.push(t.title.clone());
    }
    parts.push(
        match t.codec.as_str() {
            "subrip" | "srt" => "SubRip",
            "ass" | "ssa" => "ASS",
            "mov_text" => "MP4 text",
            "webvtt" => "WebVTT",
            "hdmv_pgs_subtitle" => "Blu-ray picture",
            "dvd_subtitle" => "DVD picture",
            other => other,
        }
        .to_string(),
    );
    if t.forced {
        parts.push("forced".into());
    }
    parts.join(" · ")
}

pub(super) fn audio_label(i: usize, t: &AudioTrack) -> String {
    let mut parts = vec![format!("Track {}", i + 1)];
    if !t.lang.is_empty() {
        parts.push(t.lang.clone());
    }
    if !t.title.is_empty() {
        parts.push(t.title.clone());
    }
    parts.push(t.codec.to_uppercase());
    parts.push(channel_name(t.channels, &t.layout));
    if t.sample_rate > 0 {
        parts.push(format!("{} kHz", t.sample_rate as f32 / 1000.0));
    }
    if let Some(b) = t.bit_rate {
        parts.push(human_bitrate(b));
    }
    parts.join(" · ")
}

/// What the file is, as one line of plain text: length, size, picture, bit rate, chapters and, when there is a single
/// audio track, that track (several are listed with a checkbox each).
fn info_line(info: &SourceInfo) -> String {
    let mut parts = vec![];
    if let Some(d) = info.duration {
        parts.push(human_duration(d));
    }
    if info.size > 0 {
        parts.push(human_size(info.size));
    }
    if let Some(v) = video_line(info) {
        parts.push(v);
    }
    if let Some(b) = info.bit_rate {
        parts.push(human_bitrate(b));
    }
    if !info.chapters.is_empty() {
        parts.push(format!("{} chapters", info.chapters.len()));
    }
    match info.audio.as_slice() {
        [] => parts.push(s::NO_AUDIO_SHORT.to_string()),
        [t] => {
            let mut a = format!("{} {} {}", s::AUDIO_SHORT, t.codec.to_uppercase(), channel_name(t.channels, &t.layout));
            if t.sample_rate > 0 {
                a.push_str(&format!(" {} kHz", t.sample_rate as f32 / 1000.0));
            }
            parts.push(a);
        }
        _ => {}
    }
    // Each part keeps its words together, so a line that wraps breaks between the parts and not inside "15.6 Mb/s".
    let parts: Vec<String> = parts.iter().map(|p| p.replace(' ', "\u{a0}")).collect();
    parts.join(" \u{b7} ")
}

impl Stiva {
    /// `hovering`: files are held over the window. `wide`: beside the settings, with room for the tracks; above them
    /// they would push the settings off the screen, and fold away.
    pub(super) fn source_card(&self, hovering: bool, wide: bool, cx: &Context<Self>) -> Div {
        let edge = |c: Div| if hovering { c.border_color(col(ACCENT)).relative().child(edge(11.0, 0.5, ACCENT)) } else { c };
        match &self.src {
            Src::Empty => edge(card(LINE)).child(
                v_flex()
                    .items_center()
                    .pt(u(14.0))
                    .pb(u(20.0))
                    .child(empty_icon(hovering))
                    .child(div().pt(u(12.0)).child(strong(if hovering { s::DROP_RELEASE } else { s::DROP_TITLE }, T_HEADING).text_center()))
                    // GPUI counts the space that ends a line as part of it: with room for one more, the lines end where they did.
                    .child(div().pt(u(6.0)).mx(u(-1.2)).child(muted(s::DROP_BODY).text_center())),
            ),
            Src::Scanning(p) => edge(card(LINE)).child(
                h_flex()
                    .h(u(30.0))
                    .gap(u(if wide { 12.0 } else { 8.0 }))
                    .child(Spinner::new().with_size(px(T_HEADING * self.zoom())).color(col(MUTED)))
                    .child(muted(format!("{} {}...", s::READING, file_name(p))).min_w_0().truncate()),
            ),
            Src::Failed(p, why) => {
                let (sentence, details) = why.split_once('\n').unwrap_or((why, ""));
                let open = self.parts.details;
                card(DANGER_DIM)
                    .gap(u(6.0))
                    .child(strong(file_name(p), T_BODY))
                    .child(say(sentence.to_string(), T_CAPTION, DANGER))
                    .when(!details.is_empty(), |c| {
                        c.child(fold("details", s::DETAILS, T_CAPTION, MUTED, open).on_click(on(cx, || Action::Fold(Folded::Details))))
                    })
                    .when(open && !details.is_empty(), |c| c.child(folded(muted(details.to_string()))))
            }
            Src::Ready(src) => edge(card(LINE)).child(self.source_details(src, wide, cx)),
        }
    }

    fn source_details(&self, src: &Source, wide: bool, cx: &Context<Self>) -> Div {
        let info = &src.info;
        let gap = if wide { 12.0 } else { 8.0 };
        let (name, path) = (file_name(&info.path), info.path.display().to_string());
        let head = h_flex()
            .items_start()
            .gap(u(gap))
            // The name and the path first, then the button that closes the file, as they are read.
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(u(2.0))
                    .child(whole_on_hover(div().child(strong(name.clone(), T_TITLE).truncate()), "source-name", name, T_TITLE))
                    .child(whole_on_hover(div().child(muted(path.clone()).truncate()), "source-path", path, T_CAPTION)),
            )
            .child(close("close-source", s::CLOSE_SOURCE).on_click(on(cx, || Action::CloseSource)));
        let sound_only = info.video.is_none() && !self.set.encode.container.audio_only() && !info.audio.is_empty();
        let body =
            v_flex().child(head).child(div().pt(u(12.0)).mr(u(-3.4)).child(muted(whole(&info_line(info))))).when(sound_only, |c| {
                let ways = [(Container::Mp3, s::MAKE_MP3), (Container::M4a, s::MAKE_M4A), (Container::Opus, s::MAKE_OPUS)];
                c.child(div().pt(u(14.0)).child(crate::controls::amber(s::NO_PICTURE))).child(
                    h_flex().flex_wrap().pt(u(10.0)).gap_x(u(gap)).gap_y(u(6.0)).children(
                        ways.map(|(c, text)| button(text, text, Kind::Soft, cx).on_click(on(cx, move || Action::SetContainer(c)))),
                    ),
                )
            });
        if wide {
            return body.child(div().pt(u(14.0)).child(self.tracks_and_range(src, gap, cx)));
        }
        let open = self.parts.tracks;
        body.child(
            v_flex()
                .pt(u(14.0))
                .gap(u(6.0))
                .children(src.range().err().map(|e| say(e, T_CAPTION, DANGER)))
                .child(fold("tracks", s::SOURCE_MORE, T_BODY, ON_ACCENT, open).on_click(on(cx, || Action::Fold(Folded::Tracks))))
                .when(open, |c| c.child(folded(self.tracks_and_range(src, gap, cx)))),
        )
    }

    fn tracks_and_range(&self, src: &Source, gap: f32, cx: &Context<Self>) -> Div {
        let info = &src.info;
        let container = self.set.encode.container;
        let mut list = v_flex();
        // One track needs no choice: it is in the line above. Several are each ticked or not.
        if info.audio.len() > 1 {
            list = list.child(v_flex().pb(u(12.0)).gap(u(6.0)).child(strong(s::AUDIO_TRACKS, T_BODY)).children(
                info.audio.iter().enumerate().map(|(i, t)| {
                    let (on_now, label) = (src.audio_on[i], audio_label(i, t));
                    check(("audio", i), label.clone(), label, on_now, true).on_click(on(cx, move || Action::KeepAudio(i, !on_now)))
                }),
            ));
        }
        if !info.subs.is_empty() {
            let mut subs = v_flex().pb(u(6.0)).gap(u(6.0)).child(strong(s::SUBTITLE_TRACKS, T_BODY));
            if container.audio_only() || container == Container::WebM {
                subs = subs.child(muted(s::SUBTITLE_NONE_HERE));
            } else {
                subs = subs.children(info.subs.iter().enumerate().map(|(i, t)| {
                    let (on_now, fits) = (src.subs_on[i], t.fits(container));
                    let label = if fits { sub_label(i, t) } else { format!("{} ({})", sub_label(i, t), s::SUBTITLE_PICTURES) };
                    check(("subtitle", i), label.clone(), label, on_now, fits).on_click(on(cx, move || Action::KeepSubtitle(i, !on_now)))
                }));
                if info.subs.iter().any(|t| !t.fits(container)) {
                    subs = subs.child(muted(s::SUBTITLE_HINT_MP4));
                }
            }
            list = list.child(subs);
        }
        list.child(
            h_flex()
                .pt(u(8.0))
                .gap(u(gap))
                .child(level(strong(s::RANGE_LABEL, T_BODY)))
                .child(self.parts.field(&self.parts.start, s::RANGE_LABEL, 84.0))
                .child(muted(s::RANGE_TO))
                .child(self.parts.field(&self.parts.end, s::RANGE_TO, 84.0)),
        )
        .child(div().pt(u(6.0)).child(match src.range() {
            Err(e) => say(e, T_CAPTION, DANGER),
            Ok(_) => muted(s::RANGE_HINT),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::VideoInfo;

    #[test]
    fn the_info_line_is_flat_text_and_names_a_single_audio_track_or_none() {
        let audio = |lang: &str| AudioTrack { codec: "ac3".into(), channels: 6, lang: lang.into(), ..Default::default() };
        let mut info = SourceInfo {
            duration: Some(600.0),
            size: 37_200_000,
            video: Some(VideoInfo { codec: "h264".into(), width: 1920, height: 1080, fps: 24.0, ..Default::default() }),
            audio: vec![audio("ita"), audio("eng"), audio("jpn")],
            ..Default::default()
        };
        // Three tracks are ticked one by one under the line, so the line leaves them out.
        assert!(!info_line(&info).contains(s::AUDIO_SHORT));
        info.audio.truncate(1);
        info.audio[0].codec = "aac".into();
        info.audio[0].channels = 1;
        info.audio[0].sample_rate = 44100;
        let line = info_line(&info);
        assert!(line.starts_with("10:00 \u{b7} ") && line.contains("MB \u{b7} H264\u{a0}1920x1080"), "{line}");
        assert!(line.ends_with("audio\u{a0}AAC\u{a0}mono\u{a0}44.1\u{a0}kHz"), "{line}");
        info.audio.clear();
        assert!(info_line(&info).ends_with(&s::NO_AUDIO_SHORT.replace(' ', "\u{a0}")));
    }
}
