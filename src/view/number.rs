//! The numbers of the settings, as boxes that are dragged to the side to change them, or clicked or reached with Tab to
//! type.

use super::{StepDown, StepUp};
use crate::app::Stiva;
use crate::controls::press;
use crate::filters::{Crop, MAX_MARGIN};
use crate::model::EncodeSettings;
use crate::skin::{EDGE, HOVER, MUTED, T_BODY, TEXT, WRITE, col, u};
use crate::strings as s;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, CursorStyle, DragMoveEvent, Empty, Entity, MouseButton, MouseDownEvent, Role, Window, px};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Num {
    Long,
    Short,
    Quality,
    Grain,
    Gain,
    Bitrate,
    Megabytes,
    Left,
    Top,
    Right,
    Bottom,
}

/// What is being dragged, for GPUI: it tells one drag from another by the type.
pub(super) struct Dragged;

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl Num {
    pub const ALL: [Num; 11] = [
        Num::Long,
        Num::Short,
        Num::Quality,
        Num::Grain,
        Num::Gain,
        Num::Bitrate,
        Num::Megabytes,
        Num::Left,
        Num::Top,
        Num::Right,
        Num::Bottom,
    ];

    fn name(self) -> &'static str {
        match self {
            Num::Long | Num::Short => s::SIZE_FIT,
            Num::Quality => s::RATE_QUALITY,
            Num::Grain => s::FILM_GRAIN,
            Num::Gain => s::AUDIO_GAIN,
            Num::Bitrate => s::RATE_BITRATE,
            Num::Megabytes => s::RATE_SIZE,
            Num::Left => s::FILTER_LEFT,
            Num::Top => s::FILTER_TOP,
            Num::Right => s::FILTER_RIGHT,
            Num::Bottom => s::FILTER_BOTTOM,
        }
    }

    fn unit(self) -> &'static str {
        match self {
            Num::Quality | Num::Grain => "",
            Num::Gain => " dB",
            Num::Bitrate => " kb/s",
            Num::Megabytes => " MB",
            _ => " px",
        }
    }

    fn range(self, enc: &EncodeSettings) -> (f64, f64) {
        match self {
            Num::Long | Num::Short => (64.0, 16384.0),
            Num::Quality => {
                let (low, high) = enc.video_codec.crf_range();
                (f64::from(low), f64::from(high))
            }
            Num::Grain => (0.0, 50.0),
            Num::Gain => (-20.0, 20.0),
            Num::Bitrate => (50.0, 200_000.0),
            Num::Megabytes => (1.0, 200_000.0),
            _ => (0.0, f64::from(MAX_MARGIN)),
        }
    }

    /// How much one point of a drag changes it, ten times less with Shift. The numbers with a slider go along with it.
    fn speed(self, enc: &EncodeSettings, fine: bool) -> f64 {
        let speed = match self {
            Num::Quality | Num::Grain | Num::Gain => {
                let (low, high) = self.range(enc);
                (high - low) / 82.0
            }
            Num::Bitrate => 20.0,
            Num::Megabytes => 5.0,
            _ => 0.25,
        };
        if fine { speed / 10.0 } else { speed }
    }

    /// The least it changes by, which is what an arrow key does.
    fn step(self) -> f64 {
        if self == Num::Gain { 0.1 } else { 1.0 }
    }

    pub fn read(self, enc: &EncodeSettings) -> f64 {
        let margins = if let Crop::Manual(m) = enc.filters.crop { m } else { Default::default() };
        let size = enc.max_size.unwrap_or_default();
        match self {
            Num::Long => size.0.into(),
            Num::Short => size.1.into(),
            Num::Quality => enc.crf.into(),
            Num::Grain => enc.film_grain.into(),
            Num::Gain => enc.gain_db.into(),
            Num::Bitrate => enc.video_kbps.into(),
            Num::Megabytes => enc.target_mb.into(),
            Num::Left => margins.left.into(),
            Num::Top => margins.top.into(),
            Num::Right => margins.right.into(),
            Num::Bottom => margins.bottom.into(),
        }
    }

    pub fn write(self, enc: &mut EncodeSettings, value: f64) {
        let (low, high) = self.range(enc);
        let value = (value.clamp(low, high) / self.step()).round() * self.step();
        let whole = value.max(0.0) as u32;
        match self {
            Num::Long | Num::Short => {
                if let Some((long, short)) = &mut enc.max_size {
                    *(if self == Num::Long { long } else { short }) = whole;
                }
            }
            Num::Quality => enc.crf = whole,
            Num::Grain => enc.film_grain = whole,
            Num::Gain => enc.gain_db = value as f32,
            Num::Bitrate => enc.video_kbps = whole,
            Num::Megabytes => enc.target_mb = whole,
            Num::Left | Num::Top | Num::Right | Num::Bottom => {
                if let Crop::Manual(m) = &mut enc.filters.crop {
                    *match self {
                        Num::Left => &mut m.left,
                        Num::Top => &mut m.top,
                        Num::Right => &mut m.right,
                        _ => &mut m.bottom,
                    } = whole;
                }
            }
        }
    }

    /// The number alone, as it is typed.
    fn plain(self, enc: &EncodeSettings) -> String {
        let v = self.read(enc);
        if self == Num::Gain { format!("{v:.1}") } else { format!("{v:.0}") }
    }

    /// The number as the box shows it.
    fn shown(self, enc: &EncodeSettings) -> String {
        if self == Num::Grain && enc.film_grain == 0 {
            return s::FILM_GRAIN_OFF.to_string();
        }
        format!("{}{}", self.plain(enc), self.unit())
    }

    /// What was typed: a number, with or without its unit, with a point or a comma.
    fn parse(self, text: &str) -> Option<f64> {
        let text = text.trim();
        let text = text.strip_suffix(self.unit().trim()).unwrap_or(text).trim();
        text.replace(',', ".").parse().ok().filter(|v: &f64| v.is_finite())
    }
}

impl Stiva {
    pub(super) fn set_number(&mut self, num: Num, value: f64, window: &mut Window, cx: &mut Context<Self>) {
        self.change(|enc| num.write(enc, value));
        self.settle(window, cx);
    }

    /// The box of a number, or the field it turns into while it is typed.
    pub(super) fn number(&self, num: Num, cx: &Context<Self>) -> AnyElement {
        let enc = &self.set.encode;
        let shown = num.shown(enc);
        if self.parts.number == Some(num) {
            // Room for what is there and two more figures.
            let width = (num.plain(enc).chars().count() as f32 + 2.0) * 8.5 + 22.0;
            return self
                .parts
                .field(&self.parts.typing, num.name(), width)
                .key_context("Number")
                .on_action(cx.listener(move |app, _: &StepUp, window, cx| app.step_number(num, num.step(), window, cx)))
                .on_action(cx.listener(move |app, _: &StepDown, window, cx| app.step_number(num, -num.step(), window, cx)))
                .into_any_element();
        }
        press(format!("number-{num:?}"), Role::SpinButton, num.name(), true)
            .track_focus(&self.parts.boxes[num as usize])
            .aria_value(shown.clone())
            .aria_numeric_value(num.read(enc))
            .flex_shrink_0()
            .h(u(32.0))
            .min_w(u(40.0))
            .px(u(11.0))
            .rounded(px(9.0))
            .border_1()
            .border_color(col(EDGE))
            .bg(col(WRITE))
            .text_size(u(T_BODY))
            .text_color(col(TEXT))
            .cursor(CursorStyle::ResizeLeftRight)
            .hover(|s| s.bg(col(HOVER)).border_color(col(MUTED)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, e: &MouseDownEvent, _, _| {
                    app.parts.drag = Some((num, num.read(&app.set.encode), e.position.x));
                }),
            )
            .on_drag(Dragged, |_, _, _, cx| cx.new(|_| Dragged))
            .on_click(cx.listener(move |app, _, window, cx| app.type_number(num, window, cx)))
            .child(shown)
            .into_any_element()
    }

    /// Turns the box of a number into the field where it is typed, all of it selected.
    pub(super) fn type_number(&mut self, num: Num, window: &mut Window, cx: &mut Context<Self>) {
        self.parts.number = Some(num);
        self.show_number(num, window, cx);
        self.parts.typing.clone().update(cx, |field, cx| field.focus(window, cx));
        cx.notify();
    }

    fn show_number(&mut self, num: Num, window: &mut Window, cx: &mut Context<Self>) {
        let text = num.plain(&self.set.encode);
        self.parts.typing.update(cx, |field, cx| {
            field.set_value(text, window, cx);
            field.select_all(window, cx);
        });
    }

    /// An arrow key, while the number is typed.
    fn step_number(&mut self, num: Num, by: f64, window: &mut Window, cx: &mut Context<Self>) {
        self.set_number(num, num.read(&self.set.encode) + by, window, cx);
        self.show_number(num, window, cx);
    }

    /// Step by step from where the pointer was last, so Shift can be pressed halfway.
    pub(super) fn number_dragged(&mut self, e: &DragMoveEvent<Dragged>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((num, from, x)) = self.parts.drag {
            let moved = f64::from((e.event.position.x - x).as_f32() / self.zoom());
            let value = from + moved * num.speed(&self.set.encode, e.event.modifiers.shift);
            self.parts.drag = Some((num, value, e.event.position.x));
            self.set_number(num, value, window, cx);
        }
    }

    pub(super) fn number_typed(&mut self, from: &Entity<InputState>, e: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(num) = self.parts.number else { return };
        match e {
            InputEvent::Change => {
                if let Some(v) = num.parse(&from.read(cx).value()) {
                    self.set_number(num, v, window, cx);
                }
            }
            InputEvent::PressEnter { .. } => self.parts.focus.clone().focus(window, cx),
            // Without the keyboard it goes back to a box, at the next drawing.
            InputEvent::Blur => cx.notify(),
            InputEvent::Focus => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filters::Margins;

    #[test]
    fn each_number_is_read_where_it_was_written_and_kept_in_its_range() {
        let mut enc = EncodeSettings { max_size: Some((1920, 1080)), ..Default::default() };
        enc.filters.crop = Crop::Manual(Margins::default());
        for (num, value) in [
            (Num::Long, 1600.0),
            (Num::Short, 900.0),
            (Num::Quality, 23.0),
            (Num::Grain, 8.0),
            (Num::Bitrate, 2500.0),
            (Num::Megabytes, 700.0),
            (Num::Left, 1.0),
            (Num::Top, 2.0),
            (Num::Right, 3.0),
            (Num::Bottom, 4.0),
        ] {
            num.write(&mut enc, value);
            assert_eq!(num.read(&enc), value, "{num:?}");
        }
        assert_eq!(enc.max_size, Some((1600, 900)));
        assert_eq!(enc.filters.crop, Crop::Manual(Margins { left: 1, top: 2, right: 3, bottom: 4 }));
        Num::Long.write(&mut enc, 1.0);
        assert_eq!(Num::Long.read(&enc), 64.0);
        Num::Left.write(&mut enc, -5.0);
        assert_eq!(Num::Left.read(&enc), 0.0);
        Num::Gain.write(&mut enc, 3.14);
        assert_eq!(Num::Gain.shown(&enc), "3.1 dB");
    }

    #[test]
    fn a_number_can_be_typed_with_its_unit_and_with_a_comma() {
        assert_eq!(Num::Long.parse(" 1920 px "), Some(1920.0));
        assert_eq!(Num::Gain.parse("-2,5"), Some(-2.5));
        assert_eq!(Num::Bitrate.parse("2500kb/s"), Some(2500.0));
        assert_eq!(Num::Quality.parse("abc"), None);
        assert_eq!(Num::Quality.parse(""), None);
    }

    #[test]
    fn a_drag_with_shift_is_ten_times_finer() {
        let enc = EncodeSettings::default();
        for num in Num::ALL {
            let (plain, fine) = (num.speed(&enc, false), num.speed(&enc, true));
            assert!((plain - fine * 10.0).abs() < 1e-9 && fine > 0.0, "{num:?}");
        }
    }

    #[test]
    fn each_number_has_its_place_in_the_list() {
        for (n, num) in Num::ALL.into_iter().enumerate() {
            assert_eq!(num as usize, n);
        }
    }

    #[test]
    fn no_film_grain_reads_off() {
        assert_eq!(Num::Grain.shown(&EncodeSettings::default()), s::FILM_GRAIN_OFF);
    }
}
