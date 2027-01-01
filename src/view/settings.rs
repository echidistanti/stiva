//! What to make of the file: the presets as cards, and under them every setting, one tab at a time.

use super::number::Num;
use super::{Action, on, picked};
use crate::app::{self, Src, Stiva, Tab};
use crate::controls::{
    Choice, ROW, Tabs, amber, button, card, check, choice, disclosure, level, menu_line, muted, pick, preset_card, slider, tab,
};
use crate::encode::Job;
use crate::filters::{Crop, Deinterlace, Filters, Margins, Rotate, Strength};
use crate::icons::Glyph;
use crate::model::{AUDIO_KBPS, AudioCodec, Container, Mixdown, RateMode, SIZE_STEPS, SvtTune, VideoCodec};
use crate::presets::{self, Group, Preset};
use crate::probe::human_bitrate;
use crate::queue;
use crate::skin::{Kind, LINE, col, u};
use crate::strings as s;
use gpui_kit::component::{h_flex, menu::DropdownMenu as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, AnyElement, Context, Div, Window, canvas, div};

/// The narrowest a preset card is made before the grid takes one column fewer.
const PRESET_CARD_MIN: f32 = 170.0;
/// Width of the lists in the tabs; the ones of the filters have longer names in them.
const LIST: f32 = 190.0;
const FILTER_LIST: f32 = 250.0;

/// One line of the settings: the name on the left, the control (and its hint below it) on the right.
#[track_caller]
fn row(name: &'static str, gap: f32, right: impl IntoElement) -> Div {
    let name = div().flex_shrink_0().w(u(120.0)).child(level(muted(name)));
    h_flex().items_start().gap(u(gap)).child(name).child(div().flex_1().min_w_0().child(right))
}

/// A control with what there is to say about it under it.
fn stack() -> Div {
    v_flex().items_start().gap(u(6.0))
}

impl Stiva {
    /// The presets as cards, grouped by what they are for; the audio ones first for a file that is only sound.
    fn preset_grid(&self, room: f32, cx: &Context<Self>) -> Div {
        let selected = self.set.preset.as_deref().filter(|n| self.preset(n).is_some());
        let modified = self.preset_modified();
        let sound_only = matches!(&self.src, Src::Ready(src) if src.info.video.is_none());
        let mut order = Group::ALL.to_vec();
        if sound_only {
            order.retain(|g| *g != Group::Audio);
            order.insert(0, Group::Audio);
        }
        let mut sections: Vec<(&'static str, Vec<&Preset>)> =
            order.iter().map(|g| (g.label(), self.builtin.iter().filter(|p| Group::of(&p.name) == Some(*g)).collect())).collect();
        sections.push((s::PRESET_YOURS, self.user_presets.iter().collect()));
        let gap = 8.0;
        let cols = (((room + gap) / (PRESET_CARD_MIN + gap)).floor() as u16).clamp(1, 3);
        v_flex().gap(u(gap)).children(sections.into_iter().filter(|(_, p)| !p.is_empty()).flat_map(|(label, presets)| {
            let cards = div().grid().grid_cols(cols).gap(u(gap)).children(presets.into_iter().map(|p| {
                let (is_on, name) = (selected == Some(p.name.as_str()), p.name.clone());
                preset_card(format!("preset-{name}"), &p.name, presets::detail(&p.settings), is_on, is_on && modified)
                    .on_click(on(cx, move || Action::ApplyPreset(name.clone())))
            }));
            [muted(label).id(label).into_any_element(), cards.into_any_element()]
        }))
    }

    /// `room` is the width of the card, in points; `gap` the space between things side by side in its rows.
    pub(super) fn settings_card(&self, room: f32, gap: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let open = self.set.customize;
        let known = self.set.preset.as_deref().is_some_and(|n| self.preset(n).is_some());
        let summary = queue::summary(&self.set.encode);
        let summary = if known { summary } else { format!("{} \u{b7} {summary}", s::PRESET_CUSTOM) };
        let at = self.parts.customize_at.clone();
        let head = div()
            .relative()
            .pt(u(14.0))
            .child(canvas(move |b, _, _| at.set(b.top()), |_, _, _, _| ()).absolute().left_0().top(u(14.0)).size(u(1.0)))
            .child(disclosure("customize", s::CUSTOMIZE, summary, open).on_click(on(cx, || Action::ToggleCustomize)));
        let tabs = open.then(|| {
            let page = match self.tab {
                Tab::Output => self.output_tab(gap, cx),
                Tab::Video | Tab::Filters if self.set.encode.container.audio_only() => v_flex().child(muted(s::NO_VIDEO_HERE)),
                Tab::Video => self.video_tab(gap, window, cx),
                Tab::Audio => self.audio_tab(gap, window, cx),
                Tab::Filters => self.filters_tab(gap, cx),
                Tab::Tracks => self.tracks_tab(gap, cx),
            };
            v_flex().pt(u(12.0)).child(self.settings_tabs(cx)).child(page.pt(u(16.0)))
        });
        card(LINE)
            // The edge and the margin on both sides.
            .child(self.preset_grid(room - 26.0, cx))
            .child(head)
            .children(tabs)
            .children(self.note.as_ref().map(|n| div().pt(u(12.0)).child(amber(n.clone()))))
    }

    fn settings_tabs(&self, cx: &Context<Self>) -> Div {
        let own = self.set.preset.as_deref().is_some_and(|n| self.preset(n).is_some() && !self.is_builtin(n));
        let tabs = [
            (Tab::Output, s::TAB_OUTPUT),
            (Tab::Video, s::TAB_VIDEO),
            (Tab::Audio, s::TAB_AUDIO),
            (Tab::Filters, s::TAB_FILTERS),
            (Tab::Tracks, s::TAB_TRACKS),
        ];
        let app = cx.weak_entity();
        // At the right, as they are read: Save (for your own preset, once changed), Save as, then the menu.
        let more = button("preset-more", (Glyph::Ellipsis, s::PRESET_MORE), Kind::Soft, cx).dropdown_menu_with_anchor(
            Anchor::TopRight,
            move |menu, _, _| {
                let mut lines =
                    vec![(s::PRESET_EXPORT, (|| Action::ExportPreset) as fn() -> Action), (s::PRESET_IMPORT, || Action::ImportPreset)];
                if own {
                    lines.push((s::PRESET_DELETE, || Action::AskDelete));
                }
                lines.into_iter().fold(menu, |menu, (label, make)| {
                    let app = app.clone();
                    menu.item(menu_line(label).on_click(move |_, window, cx| {
                        let _ = app.update(cx, |app, cx| app.act(make(), window, cx));
                    }))
                })
            },
        );
        h_flex()
            .items_end()
            .gap(u(4.0))
            .border_b_1()
            .border_color(col(LINE))
            .children(tabs.map(|(t, name)| {
                tab(name, name, Tabs::Part, self.tab == t, 0, 0.0, true).on_click(on(cx, move || Action::ShowSettings(t)))
            }))
            .child(div().flex_1())
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap(u(8.0))
                    // Clear of the rule, which only the tabs stand on.
                    .pb(u(6.0))
                    .when(own && self.preset_modified(), |r| {
                        r.child(
                            button("preset-save", (Glyph::Save, s::PRESET_SAVE), Kind::Soft, cx).on_click(on(cx, || Action::SavePreset)),
                        )
                    })
                    .child(
                        button("preset-save-as", (Glyph::SavePen, s::PRESET_SAVE_AS), Kind::Soft, cx)
                            .on_click(on(cx, || Action::OpenSaveAs)),
                    )
                    .child(more),
            )
    }

    fn output_tab(&self, gap: f32, cx: &Context<Self>) -> Div {
        let enc = &self.set.encode;
        let format = pick(
            "container",
            s::FORMAT,
            enc.container.label(),
            LIST,
            Container::ALL.iter().map(|c| choice(c.label(), *c == enc.container)).collect(),
            cx,
            picked(cx, |n| Action::SetContainer(Container::ALL[n])),
        );
        let list = v_flex().gap(u(6.0)).child(row(s::FORMAT, gap, stack().child(format).child(muted(app::container_note(enc.container)))));
        if enc.container.audio_only() {
            return list;
        }
        let step = SIZE_STEPS.iter().find(|(_, l, sh)| enc.max_size == Some((*l, *sh)));
        let shown = match (enc.max_size, step) {
            (None, _) => s::SIZE_SOURCE,
            (Some(_), Some((name, ..))) => name,
            (Some(_), None) => s::SIZE_CUSTOM,
        };
        let mut sizes = vec![choice(s::SIZE_SOURCE, enc.max_size.is_none())];
        sizes.extend(SIZE_STEPS.iter().map(|(name, l, sh)| choice(*name, enc.max_size == Some((*l, *sh)))));
        let size = pick(
            "size",
            s::SIZE_LABEL,
            shown,
            LIST,
            sizes,
            cx,
            self.edits(cx, |enc, n| enc.max_size = n.checked_sub(1).map(|n| (SIZE_STEPS[n].1, SIZE_STEPS[n].2))),
        );
        list.child(row(s::SIZE_LABEL, gap, stack().child(size).child(muted(s::SIZE_HINT)))).when(enc.max_size.is_some(), |list| {
            let sides = h_flex().gap(u(gap)).child(self.number(Num::Long, cx)).child(muted("x")).child(self.number(Num::Short, cx));
            list.child(row(s::SIZE_FIT, gap, stack().child(sides).child(muted(s::SIZE_FIT_HINT))))
        })
    }

    /// The bitrate a target size comes to for the file in the window, so the choice can be judged.
    fn target_kbps(&self) -> Option<Result<u32, String>> {
        let Src::Ready(src) = &self.src else { return None };
        let job = Job {
            src: src.info.clone(),
            audio_sel: src.audio_selection(),
            settings: self.set.encode.clone(),
            range: src.range().ok().flatten(),
            ..Default::default()
        };
        Some(job.target_kbps())
    }

    fn video_tab(&self, gap: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let quality = slider(&self.parts.quality, s::RATE_QUALITY, window, cx);
        let grain = slider(&self.parts.grain, s::FILM_GRAIN, window, cx);
        let cx = &*cx;
        let enc = &self.set.encode;
        let caps = self.caps.as_ref();

        // A chip that is not there is not worth a greyed-out line.
        let codecs: Vec<(VideoCodec, bool)> = enc
            .container
            .video_codecs()
            .iter()
            .map(|c| (*c, caps.is_none_or(|caps| caps.has(c.encoder()))))
            .filter(|(c, here)| *here || !c.is_hardware())
            .collect();
        let named = |label: &str, here: bool| if here { label.to_string() } else { format!("{label} ({})", s::NOT_IN_FFMPEG) };
        let codec = pick(
            "vcodec",
            s::VIDEO_CODEC,
            enc.video_codec.label(),
            LIST,
            codecs.iter().map(|(c, here)| choice(named(c.label(), *here), *c == enc.video_codec).enabled(*here)).collect(),
            cx,
            self.edits(cx, {
                let codecs = codecs.clone();
                move |enc, n| enc.set_video_codec(codecs[n].0)
            }),
        );

        let ten = caps.is_some_and(|c| c.has_ten_bit(enc.video_codec.encoder()));
        let (shown, depths, hint) = if ten {
            let deep = enc.bit_depth >= 10;
            (if deep { s::BITS_10 } else { s::BITS_8 }, vec![choice(s::BITS_8, !deep), choice(s::BITS_10, deep)], s::BITS_HINT)
        } else {
            let why = if enc.video_codec.can_ten_bit() && caps.is_some() { s::BITS_FAILED_HINT } else { s::BITS_ONLY_8_HINT };
            (s::BITS_ONLY_8, vec![], why)
        };
        let depth =
            pick("bits", s::VIDEO_BITS, shown, LIST, depths, cx, self.edits(cx, |enc, n| enc.bit_depth = if n == 1 { 10 } else { 8 }));

        let bitrate_ok = caps.is_none_or(|c| c.has_bitrate(enc.video_codec));
        let modes: Vec<Choice> =
            RateMode::ALL.iter().map(|m| choice(m.label(), *m == enc.rate).enabled(*m == RateMode::Quality || bitrate_ok)).collect();
        let mode = pick("rate", s::RATE_MODE, enc.rate.label(), LIST, modes, cx, self.edits(cx, |enc, n| enc.rate = RateMode::ALL[n]));

        let amount = match enc.rate {
            RateMode::Quality => {
                let line = h_flex()
                    .gap(u(gap))
                    .child(muted(s::BETTER))
                    .child(quality)
                    .child(self.number(Num::Quality, cx))
                    .child(muted(s::SMALLER));
                let hint = if enc.video_codec.is_hardware() { s::VIDEO_QUALITY_HINT_HW } else { s::VIDEO_QUALITY_HINT };
                row(s::RATE_QUALITY, gap, stack().child(line).child(muted(hint)))
            }
            RateMode::Bitrate => row(s::RATE_BITRATE, gap, stack().child(self.number(Num::Bitrate, cx)).child(muted(s::RATE_BITRATE_HINT))),
            RateMode::TargetSize => {
                let comes_to = match self.target_kbps() {
                    Some(Ok(k)) => muted(format!("That is about {} for the video of this file.", human_bitrate(u64::from(k) * 1000))),
                    Some(Err(e)) => amber(e),
                    None => muted(s::RATE_SIZE_NEEDS_FILE),
                };
                let lines = stack().child(self.number(Num::Megabytes, cx)).child(muted(s::RATE_SIZE_HINT)).child(comes_to);
                row(s::RATE_SIZE, gap, lines)
            }
        };

        v_flex()
            .gap(u(6.0))
            .child(row(s::VIDEO_CODEC, gap, codec))
            .child(row(s::VIDEO_BITS, gap, stack().child(depth).child(muted(hint))))
            .child(row(s::RATE_MODE, gap, stack().child(mode).when(!bitrate_ok, |c| c.child(muted(s::RATE_NEEDS_CHIP_TEST)))))
            .child(amount)
            .when(enc.rate != RateMode::Quality && enc.video_codec.can_two_pass(), |list| {
                let two = check("two-pass", s::TWO_PASS, s::TWO_PASS_HINT, enc.two_pass, true)
                    .on_click(self.flips(cx, |enc| enc.two_pass = !enc.two_pass));
                list.child(row(s::TWO_PASS, gap, stack().child(two)))
            })
            .when(enc.video_codec.has_speed(), |list| {
                let speeds = enc.video_codec.presets();
                let speed = pick(
                    "preset",
                    s::VIDEO_SPEED,
                    enc.preset.clone(),
                    LIST,
                    speeds.iter().map(|p| choice(*p, *p == enc.preset)).collect(),
                    cx,
                    self.edits(cx, move |enc, n| enc.preset = speeds[n].to_string()),
                );
                list.child(row(s::VIDEO_SPEED, gap, stack().child(speed).child(muted(s::VIDEO_SPEED_HINT))))
            })
            .when(enc.video_codec == VideoCodec::SvtAv1, |list| {
                let tune = pick(
                    "svt-tune",
                    s::SVT_TUNE,
                    enc.svt_tune.label(),
                    LIST,
                    SvtTune::ALL.iter().map(|t| choice(t.label(), *t == enc.svt_tune)).collect(),
                    cx,
                    self.edits(cx, |enc, n| enc.svt_tune = SvtTune::ALL[n]),
                );
                let line = h_flex().gap(u(gap)).child(grain).child(self.number(Num::Grain, cx));
                let lines = stack().child(line).child(muted(s::FILM_GRAIN_HINT)).when(enc.film_grain > 0, |c| {
                    c.child(
                        check("grain-denoise", s::GRAIN_DENOISE, s::GRAIN_DENOISE, enc.grain_denoise, true)
                            .on_click(self.flips(cx, |enc| enc.grain_denoise = !enc.grain_denoise)),
                    )
                });
                list.child(row(s::SVT_TUNE, gap, stack().child(tune).child(muted(s::SVT_TUNE_HINT)))).child(row(s::FILM_GRAIN, gap, lines))
            })
            .child(row(
                s::EXTRA_VIDEO,
                gap,
                stack().child(self.parts.field(&self.parts.extra, s::EXTRA_VIDEO, 300.0)).child(muted(s::EXTRA_VIDEO_HINT)),
            ))
            .when(enc.video_codec.is_hardware(), |list| {
                list.child(div().pt(u(4.0)).child(muted(s::HARDWARE_NOTE)))
                    .when(enc.video_codec.is_av1(), |list| list.child(muted(s::AV1_HW_NOTE)))
            })
    }

    fn audio_tab(&self, gap: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let gain = slider(&self.parts.gain, s::AUDIO_GAIN, window, cx);
        let cx = &*cx;
        let enc = &self.set.encode;
        let codecs = enc.container.audio_codecs();
        let codec = pick(
            "acodec",
            s::AUDIO_CODEC,
            enc.audio_codec.label(),
            LIST,
            codecs
                .iter()
                .map(|c| {
                    let here = c.encoder().is_none_or(|e| self.caps.as_ref().is_none_or(|caps| caps.has(e)));
                    let label = if here { c.label().to_string() } else { format!("{} ({})", c.label(), s::NOT_IN_FFMPEG) };
                    choice(label, *c == enc.audio_codec).enabled(here)
                })
                .collect(),
            cx,
            self.edits(cx, move |enc, n| enc.set_audio_codec(codecs[n])),
        );
        let note = match enc.audio_codec {
            AudioCodec::Copy => Some(s::AUDIO_COPY_NOTE),
            AudioCodec::None => Some(s::AUDIO_NONE_NOTE),
            _ => None,
        };
        v_flex()
            .gap(u(6.0))
            .child(row(s::AUDIO_CODEC, gap, codec))
            .when(enc.audio_codec.has_bitrate(), |list| {
                let rate = pick(
                    "kbps",
                    s::AUDIO_BITRATE,
                    format!("{} kb/s", enc.audio_kbps),
                    LIST,
                    AUDIO_KBPS.iter().map(|k| choice(format!("{k} kb/s"), *k == enc.audio_kbps)).collect(),
                    cx,
                    self.edits(cx, |enc, n| enc.audio_kbps = AUDIO_KBPS[n]),
                );
                list.child(row(s::AUDIO_BITRATE, gap, rate))
            })
            .when(!matches!(enc.audio_codec, AudioCodec::Copy | AudioCodec::None), |list| {
                let mix = pick(
                    "mixdown",
                    s::AUDIO_MIXDOWN,
                    enc.mixdown.label(),
                    LIST,
                    Mixdown::ALL.iter().map(|m| choice(m.label(), *m == enc.mixdown)).collect(),
                    cx,
                    self.edits(cx, |enc, n| enc.mixdown = Mixdown::ALL[n]),
                );
                list.child(row(s::AUDIO_MIXDOWN, gap, stack().child(mix).child(muted(s::AUDIO_MIXDOWN_HINT)))).child(row(
                    s::AUDIO_GAIN,
                    gap,
                    h_flex().gap(u(gap)).child(gain).child(self.number(Num::Gain, cx)),
                ))
            })
            .children(note.map(|n| div().pt(u(4.0)).child(muted(n))))
    }

    /// The track rules: they hold for every preset, so they are not part of what a preset saves.
    fn tracks_tab(&self, gap: f32, cx: &Context<Self>) -> Div {
        let r = &self.set.tracks;
        let lang = |field, name| self.parts.field(field, name, 200.0);
        v_flex()
            .gap(u(6.0))
            .child(row(
                s::TRACKS_AUDIO_LANGS,
                gap,
                stack().child(lang(&self.parts.audio_langs, s::TRACKS_AUDIO_LANGS)).child(
                    check("no-commentary", s::TRACKS_NO_COMMENTARY, s::TRACKS_NO_COMMENTARY, r.no_commentary, true)
                        .on_click(on(cx, || Action::FlipNoCommentary)),
                ),
            ))
            .child(row(
                s::TRACKS_SUB_LANGS,
                gap,
                stack().child(lang(&self.parts.sub_langs, s::TRACKS_SUB_LANGS)).child(
                    check("forced-only", s::TRACKS_FORCED_ONLY, s::TRACKS_FORCED_ONLY, r.forced_only, true)
                        .on_click(on(cx, || Action::FlipForcedOnly)),
                ),
            ))
            .child(div().pt(u(4.0)).child(muted(s::TRACKS_LANGS_NOTE)))
            .child(muted(s::TRACKS_WHEN))
            .child(
                h_flex()
                    .pt(u(8.0))
                    .gap(u(gap))
                    .child(
                        button("apply-tracks", (Glyph::Replace, s::TRACKS_APPLY), Kind::Soft, cx)
                            .on_click(on(cx, || Action::ApplyTrackRules)),
                    )
                    .child(muted(s::TRACKS_APPLY_HINT)),
            )
    }

    /// One of the filters with a list of ways: what is shown, the ways, and what choosing one does.
    fn filter_list<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        name: &'static str,
        (now, all, label): (T, &'static [T], fn(T) -> &'static str),
        set: fn(&mut Filters, T),
        cx: &Context<Self>,
    ) -> AnyElement {
        let ways = all.iter().map(|w| choice(label(*w), *w == now)).collect();
        pick(id, name, label(now), FILTER_LIST, ways, cx, self.edits(cx, move |enc, n| set(&mut enc.filters, all[n])))
    }

    fn filters_tab(&self, gap: f32, cx: &Context<Self>) -> Div {
        let f = &self.set.encode.filters;
        let crop_now = match f.crop {
            Crop::None => 0,
            Crop::Auto => 1,
            Crop::Manual(_) => 2,
        };
        let crops = [s::FILTER_CROP_NONE, s::FILTER_CROP_AUTO, s::FILTER_CROP_MANUAL];
        let crop = pick(
            "crop",
            s::FILTER_CROP,
            crops[crop_now],
            FILTER_LIST,
            crops.iter().enumerate().map(|(n, name)| choice(*name, n == crop_now)).collect(),
            cx,
            self.edits(cx, |enc, n| {
                enc.filters.crop = match (n, enc.filters.crop) {
                    (0, _) => Crop::None,
                    (1, _) => Crop::Auto,
                    (_, Crop::Manual(m)) => Crop::Manual(m),
                    _ => Crop::Manual(Margins::default()),
                }
            }),
        );
        let crop = stack().child(crop).when(crop_now == 1, |c| c.child(muted(s::FILTER_CROP_AUTO_HINT))).when(crop_now == 2, |c| {
            let sides =
                [(s::FILTER_LEFT, Num::Left), (s::FILTER_TOP, Num::Top), (s::FILTER_RIGHT, Num::Right), (s::FILTER_BOTTOM, Num::Bottom)];
            let line = sides
                .into_iter()
                .fold(h_flex().gap(u(gap)), |line, (name, num)| line.child(muted(name).id(name)).child(self.number(num, cx)));
            c.child(line).child(muted(s::FILTER_CROP_MANUAL_HINT))
        });
        let rotate = self.filter_list("rotate", s::FILTER_ROTATE, (f.rotate, &Rotate::ALL, Rotate::label), |f, r| f.rotate = r, cx);
        let flips = h_flex()
            .gap(u(gap))
            .child(check("flip-h", s::FILTER_FLIP_H, s::FILTER_FLIP_H, f.flip_h, true).on_click(self.flips(cx, |enc| {
                enc.filters.flip_h = !enc.filters.flip_h;
            })))
            .child(check("flip-v", s::FILTER_FLIP_V, s::FILTER_FLIP_V, f.flip_v, true).on_click(self.flips(cx, |enc| {
                enc.filters.flip_v = !enc.filters.flip_v;
            })));
        let deinterlace = self.filter_list(
            "deinterlace",
            s::FILTER_DEINTERLACE,
            (f.deinterlace, &Deinterlace::ALL, Deinterlace::label),
            |f, d| f.deinterlace = d,
            cx,
        );
        let detelecine = check("detelecine", s::FILTER_DETELECINE, s::FILTER_DETELECINE_ON, f.detelecine, true)
            .on_click(self.flips(cx, |enc| enc.filters.detelecine = !enc.filters.detelecine));
        let denoise =
            self.filter_list("denoise", s::FILTER_DENOISE, (f.denoise, &Strength::ALL, Strength::label), |f, d| f.denoise = d, cx);
        let sharpen =
            self.filter_list("sharpen", s::FILTER_SHARPEN, (f.sharpen, &Strength::ALL, Strength::label), |f, d| f.sharpen = d, cx);
        let grayscale = check("grayscale", s::FILTER_GRAYSCALE, "", f.grayscale, true)
            .on_click(self.flips(cx, |enc| enc.filters.grayscale = !enc.filters.grayscale));
        v_flex()
            .gap(u(6.0))
            .child(row(s::FILTER_CROP, gap, crop))
            .child(row(s::FILTER_ROTATE, gap, stack().child(rotate).child(flips)))
            .child(row(s::FILTER_DEINTERLACE, gap, stack().child(deinterlace).child(muted(s::FILTER_DEINTERLACE_HINT))))
            .child(row(s::FILTER_DETELECINE, gap, stack().child(detelecine).child(muted(s::FILTER_DETELECINE_HINT))))
            .child(row(s::FILTER_DENOISE, gap, stack().child(denoise).child(muted(s::FILTER_DENOISE_HINT))))
            .child(row(s::FILTER_SHARPEN, gap, sharpen))
            .child(row(s::FILTER_GRAYSCALE, gap, div().h(u(ROW)).child(grayscale)))
            .child(row(
                s::FILTER_CUSTOM,
                gap,
                stack().child(self.parts.field(&self.parts.filter, s::FILTER_CUSTOM, 330.0)).child(muted(s::FILTER_CUSTOM_HINT)),
            ))
            .child(div().pt(u(4.0)).child(muted(s::FILTER_ORDER_NOTE)))
    }
}
